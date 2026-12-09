use nomanga_core::extension::repository::RepositoryIndex;
use nomanga_services::extension::repository::{self, Repository};
use tauri::State;

use crate::commands::source::{inspect_extension, install_inspected};
use crate::error::{CommandError, CommandResult};
use crate::AppState;
pub use nomanga_dto::extension::RepositoryCatalog;

// A repository is an arbitrary URL the user pasted, so both fetches are bounded
// rather than trusted: an index that streams forever, or a `.wasm` sized to
// fill the disk, would otherwise be a denial of service with no attacker
// sophistication at all.
const MAX_INDEX_BYTES: usize = 4 * 1024 * 1024;
const MAX_WASM_BYTES: usize = 64 * 1024 * 1024;



#[tauri::command]
pub async fn list_repositories(state: State<'_, AppState>) -> CommandResult<Vec<Repository>> {
    Ok(repository::list(&state.pool).await?)
}

#[tauri::command]
pub async fn add_repository(
    state: State<'_, AppState>,
    url: String,
) -> CommandResult<RepositoryIndex> {
    let url = normalize_url(&url)?;
    let index = fetch_index(&state.http, &url).await?;

    repository::add(&state.pool, &url, &index.name).await?;
    repository::mark_fetched(&state.pool, &url, &index.name).await?;

    Ok(index)
}

#[tauri::command]
pub async fn remove_repository(state: State<'_, AppState>, url: String) -> CommandResult<()> {
    repository::remove(&state.pool, &url).await?;
    Ok(())
}

#[tauri::command]
pub async fn browse_repositories(
    state: State<'_, AppState>,
) -> CommandResult<Vec<RepositoryCatalog>> {
    let repositories = repository::list(&state.pool).await?;
    let mut catalogs = Vec::with_capacity(repositories.len());

    for row in repositories {
        match fetch_index(&state.http, &row.url).await {
            Ok(index) => {
                repository::mark_fetched(&state.pool, &row.url, &index.name).await?;

                let unsupported = index
                    .extensions
                    .iter()
                    .filter(|e| !e.abi_supported())
                    .map(|e| e.info.id.clone())
                    .collect();

                catalogs.push(RepositoryCatalog {
                    repository: row,
                    index: Some(index),
                    error: None,
                    unsupported,
                });
            }
            Err(e) => catalogs.push(RepositoryCatalog {
                repository: row,
                index: None,
                error: Some(e.to_string()),
                unsupported: Vec::new(),
            }),
        }
    }

    Ok(catalogs)
}

#[tauri::command]
pub async fn install_from_repository(
    state: State<'_, AppState>,
    url: String,
    extension_id: String,
) -> CommandResult<String> {
    nomanga_host::registry::validate_extension_id(&extension_id)?;

    let index = fetch_index(&state.http, &url).await?;

    let entry = index
        .extensions
        .iter()
        .find(|e| e.info.id == extension_id)
        .ok_or_else(|| CommandError::Extension {
            message: format!("{extension_id} is not offered by this repository"),
        })?;

    if !entry.abi_supported() {
        return Err(CommandError::Extension {
            message: format!(
                "{} targets abi {}, which this version of nomanga cannot load",
                entry.info.name, entry.info.abi_version
            ),
        });
    }

    let download_url = resolve_url(&url, &entry.download_url)?;
    let bytes = fetch_bounded(&state.http, &download_url, MAX_WASM_BYTES).await?;

    let (bytes, snapshot) = inspect_extension(bytes).await?;

    if snapshot.extension.id != extension_id {
        return Err(CommandError::Extension {
            message: format!(
                "{download_url} identifies itself as {}, not {extension_id}",
                snapshot.extension.id
            ),
        });
    }

    install_inspected(&state, bytes, snapshot).await
}

fn normalize_url(url: &str) -> CommandResult<String> {
    let url = url.trim();

    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(CommandError::Extension {
            message: "a repository URL must start with https:// or http://".into(),
        });
    }

    Ok(url.trim_end_matches('/').to_owned())
}

fn resolve_url(index_url: &str, target: &str) -> CommandResult<String> {
    let unresolvable = |reason: String| CommandError::Extension {
        message: format!("cannot resolve {target} against {index_url}: {reason}"),
    };

    let resolved = reqwest::Url::parse(index_url)
        .and_then(|base| base.join(target))
        .map_err(|e| unresolvable(e.to_string()))?;

    if !matches!(resolved.scheme(), "http" | "https") {
        return Err(unresolvable(format!(
            "{} is not an http(s) url",
            resolved.scheme()
        )));
    }

    Ok(resolved.to_string())
}

async fn fetch_index(http: &reqwest::Client, url: &str) -> CommandResult<RepositoryIndex> {
    let bytes = fetch_bounded(http, url, MAX_INDEX_BYTES).await?;

    serde_json::from_slice(&bytes).map_err(|e| CommandError::Extension {
        message: format!("{url} did not return a nomanga repository index: {e}"),
    })
}

async fn fetch_bounded(http: &reqwest::Client, url: &str, limit: usize) -> CommandResult<Vec<u8>> {
    use futures_util::StreamExt;

    let response = http
        .get(url)
        .send()
        .await
        .map_err(|e| CommandError::Extension {
            message: format!("could not reach {url}: {e}"),
        })?;

    if !response.status().is_success() {
        return Err(CommandError::Extension {
            message: format!("{url} returned {}", response.status()),
        });
    }

    let mut body = Vec::new();
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| CommandError::Extension {
            message: format!("download from {url} failed: {e}"),
        })?;

        if body.len() + chunk.len() > limit {
            return Err(CommandError::Extension {
                message: format!("{url} is larger than the {} MB limit", limit / 1024 / 1024),
            });
        }

        body.extend_from_slice(&chunk);
    }

    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn serve_once(body: Vec<u8>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();

            // Drained, not parsed: the request is always the same GET, but
            // answering without reading it can reset the connection under the
            // client while it is still writing. A short read means the whole
            // request has arrived, and 0 means the peer gave up.
            let mut scratch = [0_u8; 1024];
            while let Ok(n) = stream.read(&mut scratch) {
                if n < scratch.len() {
                    break;
                }
            }

            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(header.as_bytes()).ok();
            stream.write_all(&body).ok();
            stream.flush().ok();
        });

        format!("http://127.0.0.1:{port}/index.min.json")
    }

    fn sample_index() -> String {
        serde_json::json!({
            "index_version": 1,
            "name": "Test pack",
            "extensions": [{
                "info": {
                    "id": "dev.test.pack",
                    "name": "Test Pack",
                    "version": "0.1.0",
                    "abi_version": nomanga_core::extension::source::ABI_VERSION,
                    "author": "test",
                    "website": null
                },
                "download_url": "extension_test.wasm",
                "sources": []
            }]
        })
        .to_string()
    }

    #[tokio::test]
    async fn fetches_and_parses_an_index_over_http() {
        let url = serve_once(sample_index().into_bytes());
        let index = fetch_index(&reqwest::Client::new(), &url).await.unwrap();

        assert_eq!(index.name, "Test pack");
        assert!(index.extensions[0].abi_supported());
        assert_eq!(
            resolve_url(&url, &index.extensions[0].download_url).unwrap(),
            url.replace("index.min.json", "extension_test.wasm")
        );
    }

    #[tokio::test]
    async fn refuses_a_body_over_the_limit() {
        let url = serve_once(vec![b'x'; 4096]);
        let err = fetch_bounded(&reqwest::Client::new(), &url, 1024)
            .await
            .unwrap_err();

        assert!(err.to_string().contains("larger than"), "{err}");
    }

    #[tokio::test]
    async fn reports_a_body_that_is_not_an_index() {
        let url = serve_once(b"<html>not json</html>".to_vec());
        let err = fetch_index(&reqwest::Client::new(), &url)
            .await
            .unwrap_err();

        assert!(err.to_string().contains("repository index"), "{err}");
    }

    #[test]
    fn rejects_a_url_that_is_not_http() {
        assert!(normalize_url("file:///etc/passwd").is_err());
        assert!(normalize_url("aidoku://add").is_err());
        assert!(normalize_url("  https://example.org/index.json/ ").is_ok());
    }

    #[test]
    fn resolves_a_download_beside_the_index() {
        let index = "https://user.github.io/pack/index.min.json";

        assert_eq!(
            resolve_url(index, "extension_mainpack.wasm").unwrap(),
            "https://user.github.io/pack/extension_mainpack.wasm"
        );
        assert_eq!(
            resolve_url(index, "./extension_mainpack.wasm").unwrap(),
            "https://user.github.io/pack/extension_mainpack.wasm"
        );
        assert_eq!(
            resolve_url(index, "https://cdn.example.org/pack.wasm").unwrap(),
            "https://cdn.example.org/pack.wasm"
        );
        assert_eq!(
            resolve_url(index, "../other/pack.wasm").unwrap(),
            "https://user.github.io/other/pack.wasm"
        );
        assert_eq!(
            resolve_url(index, "/root.wasm").unwrap(),
            "https://user.github.io/root.wasm"
        );
    }

    #[test]
    fn resolves_against_a_bare_origin() {
        assert_eq!(
            resolve_url("https://example.org", "pack.wasm").unwrap(),
            "https://example.org/pack.wasm"
        );
    }

    #[test]
    fn ignores_the_query_string_of_the_index() {
        assert_eq!(
            resolve_url("https://example.org/pack/index.json?raw=1", "pack.wasm").unwrap(),
            "https://example.org/pack/pack.wasm"
        );
        assert_eq!(
            resolve_url("https://example.org/pack/index.json#top", "./pack.wasm").unwrap(),
            "https://example.org/pack/pack.wasm"
        );
    }

    #[test]
    fn refuses_a_download_that_is_not_http() {
        let index = "https://example.org/pack/index.json";

        assert!(resolve_url(index, "file:///etc/passwd").is_err());
        assert!(resolve_url(index, "javascript:alert(1)").is_err());
        assert!(resolve_url("not a url", "pack.wasm").is_err());
    }
}
