use chrono::{DateTime, Utc};

mod atomic;
pub mod backup;
pub mod cache;
pub mod db;
pub mod debug;
pub mod downloads;
pub mod error;
pub mod extension;
pub mod history;
pub mod library;
pub mod settings;
pub mod source;
pub mod sync;

pub(crate) fn now() -> DateTime<Utc> {
    Utc::now()
}

pub use nomanga_dto::startup::{StartupWarning, WarningKind};
