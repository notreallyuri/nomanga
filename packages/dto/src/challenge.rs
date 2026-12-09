
#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ChallengeOutcome {
    pub solved: bool,
    pub seen: Vec<String>,
    pub reads: u32,
    pub error: Option<String>,
    pub landed: String,
}
