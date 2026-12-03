#![cfg(test)]
use super::*;

#[test]
fn input_edits_retain_old_documents_and_regeneration_restores_validation() {
    for field in ["description", "branch", "context"] {
        let mut store = AuthorityStore::default();
        let draft = store
            .create_change_with_description(
                &project(),
                CommandId::from("create".to_string()),
                "Plan".into(),
                "Original".into(),
                vec![],
                vec![],
                vec![],
                Some("main".into()),
            )
            .unwrap();
        let linked = store
            .create_change(
                &project(),
                CommandId::from("linked".to_string()),
                "Related".into(),
            )
            .unwrap();
        let mut docs = definition_documents();
        docs.specs.push(DefinitionSpecDocument {
            capability: "change-definition".into(),
            content: "## MODIFIED Requirements\n\n### Requirement: Preserve intent\n\nSystem SHALL preserve the Change description when its branch changes.\n\n#### Scenario: Change branch\n\n- **WHEN** the branch changes\n- **THEN** retain the description\n".into(),
        });
        let requirements = vec![RequirementDefinition {
            kind: RequirementKind::OpenSpec,
            spec: "change-definition".into(),
            operation: RequirementOperation::Modified,
            content: "System SHALL preserve the Change description when its branch changes.".into(),
            scenarios: vec!["Change branch".into()],
        }];
        let current = store
            .record_definition(
                &project(),
                &draft.id,
                CommandId::from("record".to_string()),
                draft.revision,
                "main".into(),
                "head".into(),
                definition_documents_fingerprint(&docs),
                docs.clone(),
                vec![],
                requirements.clone(),
            )
            .unwrap();
        assert_eq!(current.requirements.len(), 1);
        assert_eq!(current.requirements[0].kind, RequirementKind::OpenSpec);
        assert_eq!(
            current.requirement_keys,
            vec![current.requirements[0].id.as_str().to_string()]
        );
        let renamed = store
            .update_change_draft(
                &project(),
                &current.id,
                CommandId::from("rename".to_string()),
                current.revision,
                "Renamed".into(),
                current.description.clone(),
                vec![],
                vec![],
                vec![],
                current.destination_ref.clone(),
            )
            .unwrap();
        assert_eq!(
            renamed.definition_fingerprint,
            current.definition_fingerprint
        );
        assert_eq!(renamed.requirements, current.requirements);
        assert_eq!(renamed.requirement_keys, current.requirement_keys);
        let edited = if field == "context" {
            store
                .set_context_changes(
                    &project(),
                    &renamed.id,
                    CommandId::from("edit".to_string()),
                    renamed.revision,
                    vec![linked.id],
                )
                .unwrap()
        } else {
            store
                .update_change_draft(
                    &project(),
                    &renamed.id,
                    CommandId::from("edit".to_string()),
                    renamed.revision,
                    renamed.title.clone(),
                    if field == "description" {
                        "Revised".into()
                    } else {
                        renamed.description.clone()
                    },
                    vec![],
                    vec![],
                    vec![],
                    Some(if field == "branch" { "develop" } else { "main" }.into()),
                )
                .unwrap()
        };
        assert!(edited.definition_fingerprint.is_none(), "{field}");
        assert_eq!(edited.definition_documents.as_ref(), Some(&docs));
        assert!(edited.requirements.is_empty(), "{field}");
        assert!(edited.requirement_keys.is_empty(), "{field}");
        if field == "branch" {
            assert_eq!(edited.description, current.description);
            assert_eq!(edited.destination_ref.as_deref(), Some("develop"));
        }
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("authority.json");
        store.persist(&path).unwrap();
        let mut restored = AuthorityStore::load(&path).unwrap();
        let stored = restored.changes().find(|c| c.id == edited.id).unwrap();
        assert_eq!(stored.definition_documents.as_ref(), Some(&docs));
        assert!(stored.definition_fingerprint.is_none());
        assert!(stored.requirements.is_empty());
        assert!(stored.requirement_keys.is_empty());
        assert_eq!(stored.description, edited.description);
        assert_eq!(stored.destination_ref, edited.destination_ref);
        assert!(
            restored
                .record_definition(
                    &project(),
                    &edited.id,
                    CommandId::from("stale-record".to_string()),
                    current.revision,
                    "main".into(),
                    "head".into(),
                    "old".into(),
                    docs.clone(),
                    vec![],
                    vec![]
                )
                .is_err()
        );
        let mut replacement = docs.clone();
        replacement.proposal = "Updated proposal".into();
        let recovered = restored
            .record_definition(
                &project(),
                &edited.id,
                CommandId::from("regenerate".to_string()),
                edited.revision,
                edited.destination_ref.clone().unwrap(),
                "head".into(),
                definition_documents_fingerprint(&replacement),
                replacement.clone(),
                vec![],
                requirements,
            )
            .unwrap();
        assert_eq!(recovered.definition_documents, Some(replacement));
        assert!(recovered.definition_fingerprint.is_some());
        assert_eq!(recovered.requirements.len(), 1);
        assert_eq!(recovered.requirements[0].kind, RequirementKind::OpenSpec);
        assert_eq!(
            recovered.requirement_keys,
            vec![recovered.requirements[0].id.as_str().to_string()]
        );
    }
}
