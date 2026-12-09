use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

use crate::components::settings::SettingsTabs;
use crate::components::settings::context::UISettingsContext;
use crate::services::ipc;

#[derive(Clone, Copy)]
pub struct DeepLink {
    pub pending_repository: RwSignal<Option<String>>,
}

/// `nomanga://add-repo?url=<https url>` and nothing else. Anything that does not
/// parse is ignored rather than guessed at.
fn parse_add_repo(raw: &str) -> Option<String> {
    let rest = raw.strip_prefix("nomanga://")?;
    let (action, query) = rest.split_once('?')?;

    if action.trim_end_matches('/') != "add-repo" {
        return None;
    }

    let query = query.split('#').next().unwrap_or_default();
    let target = query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == "url").then(|| decode(value))
    })?;

    let lower = target.to_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")).then_some(target)
}

fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(byte) => {
                        out.push(byte);
                        i += 3;
                    }
                    None => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn urls_from(payload: &Value) -> Vec<String> {
    payload
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

impl DeepLink {
    pub fn provide() -> Self {
        let deep_link = Self {
            pending_repository: RwSignal::new(None),
        };

        provide_context(deep_link);
        deep_link
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    /// Called once the settings context exists, since a link opens the dialog.
    pub fn start(&self) {
        let this = *self;
        // Resolved here because neither callback below has an owner to look a
        // context up from.
        let ui_settings = UISettingsContext::expect();

        // A link that started the app cold never fires the event, so the
        // launch URL has to be read back once.
        spawn_local(async move {
            if let Ok(payload) = ipc::call::<Value>("plugin:deep-link|get_current", json!({})).await
            {
                this.handle(ui_settings, urls_from(&payload));
            }
        });

        ipc::listen("deep-link://new-url", move |payload| {
            this.handle(ui_settings, urls_from(&payload));
        });
    }

    fn handle(&self, ui_settings: UISettingsContext, urls: Vec<String>) {
        let Some(repository) = urls.iter().find_map(|url| parse_add_repo(url)) else {
            return;
        };

        self.pending_repository.set(Some(repository));
        ui_settings.open_at(SettingsTabs::Extensions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_repository_url() {
        assert_eq!(
            parse_add_repo("nomanga://add-repo?url=https%3A%2F%2Fexample.com%2Findex.json")
                .as_deref(),
            Some("https://example.com/index.json")
        );
    }

    #[test]
    fn a_fragment_is_not_part_of_the_url() {
        assert_eq!(
            parse_add_repo("nomanga://add-repo/?url=https://example.com/i.json#top&x=1").as_deref(),
            Some("https://example.com/i.json")
        );
        assert_eq!(parse_add_repo("nomanga://add-repo?#url=https://a.b"), None);
        assert_eq!(
            parse_add_repo("nomanga://add-repo?url=https://example.com/a%23b").as_deref(),
            Some("https://example.com/a#b")
        );
    }

    #[test]
    fn anything_else_is_ignored() {
        assert_eq!(parse_add_repo("nomanga://remove?url=https://a.b"), None);
        assert_eq!(parse_add_repo("nomanga://add-repo?url=file:///etc"), None);
        assert_eq!(parse_add_repo("nomanga://add-repo#x?url=https://a.b"), None);
    }
}
