use crate::error::{ServiceError, ServiceResult};
use std::ffi::OsStr;
use std::path::Path;

const HOOK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

const PLACEHOLDERS: [(&str, &str); 3] = [
    ("{folder}", "NOMANGA_SYNC_FOLDER"),
    ("{folder_parent}", "NOMANGA_SYNC_FOLDER_PARENT"),
    ("{folder_name}", "NOMANGA_SYNC_FOLDER_NAME"),
];

fn placeholder_at(rest: &str) -> Option<(usize, &'static str)> {
    PLACEHOLDERS
        .iter()
        .find(|(placeholder, _)| rest.starts_with(placeholder))
        .map(|(placeholder, var)| (placeholder.len(), *var))
}

#[derive(Clone, Copy, PartialEq)]
enum Quote {
    Unquoted,
    SingleQuoted,
    DoubleQuoted,
}

pub(super) fn render_sh(command: &str) -> String {
    let mut out = String::with_capacity(command.len());
    let mut quote = Quote::Unquoted;
    let mut rest = command;

    while let Some(c) = rest.chars().next() {
        if let Some((len, var)) = placeholder_at(rest) {
            match quote {
                Quote::Unquoted => out.push_str(&format!("\"${{{var}}}\"")),
                Quote::DoubleQuoted => out.push_str(&format!("${{{var}}}")),
                Quote::SingleQuoted => out.push_str(&format!("'\"${{{var}}}\"'")),
            }
            rest = &rest[len..];
            continue;
        }

        out.push(c);
        rest = &rest[c.len_utf8()..];

        match (quote, c) {
            (Quote::Unquoted | Quote::DoubleQuoted, '\\') => {
                if let Some(escaped) = rest.chars().next() {
                    out.push(escaped);
                    rest = &rest[escaped.len_utf8()..];
                }
            }
            (Quote::Unquoted, '\'') => quote = Quote::SingleQuoted,
            (Quote::Unquoted, '"') => quote = Quote::DoubleQuoted,
            (Quote::SingleQuoted, '\'') | (Quote::DoubleQuoted, '"') => quote = Quote::Unquoted,
            _ => {}
        }
    }

    out
}

pub(super) fn render_cmd(command: &str) -> String {
    let mut out = String::with_capacity(command.len());
    let mut in_double_quotes = false;
    let mut rest = command;

    while let Some(c) = rest.chars().next() {
        if let Some((len, var)) = placeholder_at(rest) {
            if in_double_quotes {
                out.push_str(&format!("%{var}%"));
            } else {
                out.push_str(&format!("\"%{var}%\""));
            }
            rest = &rest[len..];
            continue;
        }

        if c == '"' {
            in_double_quotes = !in_double_quotes;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }

    out
}

fn cmd_safe(value: &OsStr) -> bool {
    !value
        .to_string_lossy()
        .chars()
        .any(|c| matches!(c, '\r' | '\n' | '"'))
}

pub(super) async fn run_hook(kind: &str, command: &str, folder: &Path) -> ServiceResult<()> {
    let folder_parent = folder.parent().unwrap_or(folder);
    let folder_name = folder.file_name().unwrap_or_default();

    let mut cmd = if cfg!(windows) {
        if ![folder.as_os_str(), folder_parent.as_os_str(), folder_name]
            .into_iter()
            .all(cmd_safe)
        {
            return Err(ServiceError::SyncHookFailed {
                kind: kind.to_owned(),
                detail: "the sync folder path contains a quote or line break, which cmd cannot pass safely".to_owned(),
            });
        }
        let mut c = tokio::process::Command::new("cmd");
        c.arg("/C").arg(render_cmd(command));
        c
    } else {
        let mut c = tokio::process::Command::new("sh");
        c.arg("-c").arg(render_sh(command));
        c
    };

    cmd.env("NOMANGA_SYNC_FOLDER", folder)
        .env("NOMANGA_SYNC_FOLDER_PARENT", folder_parent)
        .env("NOMANGA_SYNC_FOLDER_NAME", folder_name)
        .kill_on_drop(true);

    let output = tokio::time::timeout(HOOK_TIMEOUT, cmd.output())
        .await
        .map_err(|_| ServiceError::SyncHookTimeout {
            kind: kind.to_owned(),
            seconds: HOOK_TIMEOUT.as_secs(),
        })?
        .map_err(|e| ServiceError::SyncHookFailed {
            kind: kind.to_owned(),
            detail: e.to_string(),
        })?;

    if output.status.success() {
        return Ok(());
    }

    let mut detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if detail.is_empty() {
        detail = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    }
    if detail.is_empty() {
        detail = format!("exited with {}", output.status);
    }

    Err(ServiceError::SyncHookFailed {
        kind: kind.to_owned(),
        detail,
    })
}

pub(super) fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}
