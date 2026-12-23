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

pub(crate) const CURRENT_DEFINITION_SQL: &str = "d.fingerprint IS NOT NULL AND (json_type(d.documents_json)='object' OR json_type(d.delivery_json)='object')";

pub fn first_start_plan_issue(change: &ChangeRecord) -> Option<FirstStartPlanIssue> {
    match (
        change.definition_documents.as_ref(),
        change.definition_fingerprint.as_deref(),
    ) {
        (None, Some(fingerprint))
            if change
                .delivery
                .as_ref()
                .is_some_and(|d| d.fingerprint() == fingerprint) =>
        {
            change
                .verify_delivery()
                .err()
                .map(|_| FirstStartPlanIssue::Outdated)
        }
        (None, _) if change.delivery.is_some() => Some(FirstStartPlanIssue::Outdated),
        (None, _) => Some(FirstStartPlanIssue::Missing),
        (Some(documents), Some(fingerprint))
            if definition_documents_fingerprint(documents) == fingerprint =>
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

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(id: &str) -> ChangeRecord {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "projectId": "project:test",
            "title": id,
            "stage": "Draft",
            "revision": 1,
            "attemptId": null,
            "description": "saved description",
            "workspace": {"id": "workspace:test", "state": "planned", "baseHead": null}
        }))
        .unwrap()
    }

    fn documents() -> DefinitionDocuments {
        DefinitionDocuments {
            files: Vec::new(),
            contexts: Vec::new(),
            proposal: "proposal".into(),
            design: "design".into(),
            specs: Vec::new(),
            tasks: "tasks".into(),
        }
    }

    fn qualified(id: &str) -> ChangeRecord {
        let documents = documents();
        let mut change = draft(id);
        change.definition_fingerprint = Some(definition_documents_fingerprint(&documents));
        change.definition_documents = Some(documents);
        change
    }

    #[test]
    fn missing_and_outdated_definitions_do_not_qualify_a_draft() {
        let change = draft("missing");
        assert_eq!(
            first_start_plan_issue(&change),
            Some(FirstStartPlanIssue::Missing)
        );
        assert!(!first_start_qualified(&change));

        let mut change = qualified("outdated");
        change.definition_fingerprint = None;
        assert_eq!(
            first_start_plan_issue(&change),
            Some(FirstStartPlanIssue::Outdated)
        );
        assert!(!first_start_qualified(&change));

        let mut change = qualified("changed");
        change.definition_documents.as_mut().unwrap().proposal = "changed proposal".into();
        assert_eq!(
            first_start_plan_issue(&change),
            Some(FirstStartPlanIssue::Outdated)
        );
        assert!(!first_start_qualified(&change));
    }

    #[test]
    fn a_current_complete_definition_qualifies_even_without_spec_deltas() {
        let change = qualified("current");
        assert_eq!(first_start_plan_issue(&change), None);
        assert!(first_start_qualified(&change));

        let mut blank_description = qualified("blank");
        blank_description.description = " \n\t".into();
        assert!(!first_start_qualified(&blank_description));

        let mut running = qualified("running");
        running.stage = Stage::Running;
        assert!(!first_start_qualified(&running));
    }
}
