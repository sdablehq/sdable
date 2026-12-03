use super::*;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorDefinition {
    pub(super) adapter: String,
    pub(super) package: String,
    pub(super) version: String,
    #[serde(default)]
    pub(super) entry: Option<String>,
    pub(super) upstream_version: Option<String>,
    pub(super) verified_against: Option<Vec<ConnectorVerification>>,
}
