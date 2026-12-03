use super::*;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreparedMarker {
    pub change_id: ChangeId,
    pub marked: bool,
    pub operation_id: String,
    pub revision: u64,
}
