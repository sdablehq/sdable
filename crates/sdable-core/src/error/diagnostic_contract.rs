use super::{DiagnosticLoss, DiagnosticSourceSnapshot};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DiagnosticEnvelope {
    pub code: u32,
    pub data: Value,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeErrorDiagnostic {
    pub name: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String ")]
    pub error_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "DiagnosticCode")]
    pub code: Option<DiagnosticCode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "DiagnosticValue")]
    pub data: Option<DiagnosticValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String ")]
    pub stack: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<RuntimeErrorDiagnostic> ")]
    pub causes: Option<Vec<RuntimeErrorDiagnostic>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<RuntimeErrorDiagnostic> ")]
    pub handling_errors: Option<Vec<RuntimeErrorDiagnostic>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<DiagnosticLoss> ")]
    pub diagnostic_losses: Option<Vec<DiagnosticLoss>>,
}

#[derive(JsonSchema)]
pub struct DiagnosticContract {
    pub envelope: DiagnosticEnvelope,
    pub runtime: RuntimeErrorDiagnostic,
    pub source: DiagnosticSourceSnapshot,
    pub loss: DiagnosticLoss,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum DiagnosticCode {
    Number(f64),
    Text(String),
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum DiagnosticValue {
    Text(String),
    Number(f64),
    Boolean(bool),
    Null(()),
    Array(Vec<DiagnosticValue>),
    Object(std::collections::BTreeMap<String, DiagnosticValue>),
}

#[cfg(test)]
mod tests {
    #[test]
    fn generated_schema_matches_the_owned_rust_contract() {
        let current = schemars::r#gen::SchemaSettings::draft07()
            .into_generator()
            .into_root_schema_for::<super::DiagnosticContract>();
        let checked: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../packages/node-operations/diagnostic.schema.json"
        ))
        .unwrap();
        assert_eq!(serde_json::to_value(current).unwrap(), checked);
    }
}
