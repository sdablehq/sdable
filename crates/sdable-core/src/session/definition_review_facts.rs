use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
pub enum DefinitionCandidateOutcome {
    Pending,
    Validated,
    Rejected {
        message: String,
        data: Option<serde_json::Value>,
    },
    Failed {
        code: u32,
        message: String,
        data: serde_json::Value,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionReviewFact {
    #[serde(deserialize_with = "required_option")]
    pub source_anchor: Option<SessionSourceAnchor>,
    pub event_id: String,
    pub session_id: SessionId,
    pub output_id: Option<String>,
    pub offset: Option<usize>,
    pub diagnostics: Vec<serde_json::Value>,
    pub modifies_proposal_event_id: Option<String>,
    pub settlement_fingerprint: Option<String>,
    #[serde(deserialize_with = "required_candidate_outcome")]
    pub candidate_outcome: Option<DefinitionCandidateOutcome>,
    pub candidate_feedback_delivered: bool,
}

fn required_candidate_outcome<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<DefinitionCandidateOutcome>, D::Error> {
    Option::<DefinitionCandidateOutcome>::deserialize(deserializer)
}
