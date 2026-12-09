use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncStatus {
    pub folder: Option<String>,
    pub device_name: String,
    pub remote_device_name: Option<String>,
    pub remote_created_at: Option<String>,
    pub remote_is_this_device: bool,
    pub local_activity_at: Option<String>,
    pub last_push_at: Option<String>,
    pub last_pull_at: Option<String>,
    pub local_changes_since_remote: bool,
    pub post_push_command: Option<String>,
    pub pre_pull_command: Option<String>,
}
