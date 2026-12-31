use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FirstStartPlanIssue {
    Missing,
    Outdated,
}

impl FirstStartPlanIssue {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Outdated => "outdated",
        }
    }
}

pub(crate) const CURRENT_DEFINITION_SQL: &str =
    "d.fingerprint IS NOT NULL AND json_type(d.documents_json)='object'";

pub fn first_start_plan_issue(change: &ChangeRecord) -> Option<FirstStartPlanIssue> {
    match (
        change.definition_documents.as_ref(),
        change.definition_fingerprint.as_deref(),
    ) {
        (None, _) => Some(FirstStartPlanIssue::Missing),
        (Some(documents), Some(fingerprint))
            if definition_documents_fingerprint(documents) == fingerprint
                && change.verify_references().is_ok() =>
        {
            None
        }
        (Some(_), _) => Some(FirstStartPlanIssue::Outdated),
    }
}

pub fn first_start_qualified(change: &ChangeRecord) -> bool {
    change.stage == Stage::Draft
        && change_has_saved_content(&change.description)
        && first_start_plan_issue(change).is_none()
}
