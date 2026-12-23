#![cfg(test)]
use super::*;
use crate::session::{AgentTurnStatus, SessionReadScope, SessionSpace, SessionStore, TurnId};

#[test]
fn project_versions_and_confirmation_survive_session_handoff() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("project.sqlite3");
    let project = ProjectId::from("project:direct-plan-tests".to_owned());
    let mut sessions = SessionStore::default();
    let a = sessions
        .open_global_session(&project, SessionSpace::Changes, "codex".into(), "a".into())
        .unwrap();
    let b = sessions
        .open_global_session(&project, SessionSpace::Changes, "codex".into(), "b".into())
        .unwrap();
    let chat_turn = TurnId::from("turn:unregistered-chat".to_owned());
    sessions
        .begin_turn(
            chat_turn.clone(),
            &a.id,
            "test-model".into(),
            None,
            None,
            None,
            "chat input".into(),
            "chat event".into(),
            1,
        )
        .unwrap();
    sessions.mark_turn_running(&chat_turn).unwrap();
    sessions.mark_turn_dispatched(&chat_turn).unwrap();
    sessions
        .finish_turn(&chat_turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    SessionStore::create_project_database(&database, &project, &sessions).unwrap();
    let repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    assert!(repo.linked_project_plans(a.id.as_str()).unwrap().is_empty());
    let has_plan = |session: &crate::session::AgentSession| {
        let snapshot = SessionStore::read_project_scope(
            &database,
            &project,
            &SessionReadScope::Family(session.id.clone()),
        )
        .unwrap();
        let available = repo.has_linked_project_plan(session.id.as_str()).unwrap();
        assert_eq!(
            available,
            snapshot.navigation_facts(session).has_definition_history
        );
        available
    };
    let review = |title: &str| {
        serde_json::from_value::<DefinitionReviewBundle>(serde_json::json!({
            "version":1,"locale":"en-US","description":"Exact intent","title":title,
            "documents":{"proposal":"Proposal","design":"Design","tasks":"Task","specs":[]}
        }))
        .unwrap()
    };
    let title_a = review("A");
    let title_b = review("B");
    let revised = review("A later");
    let notifications = std::cell::RefCell::new(Vec::new());
    let write = |request, target, review, material, source_session| {
        repo.publish_project_submission(
            ProjectPlanSubmission {
                request_id: request,
                target,
                review,
                material_commit: material,
                source_ref: "HEAD",
                source_session,
                source_turn: None,
            },
            || Ok(()),
            |_, linked| notifications.borrow_mut().push(linked.to_owned()),
        )
    };
    assert_eq!(
        repo.reserve_project_submission("a", None, &title_a, None, None, "original")
            .unwrap(),
        "original"
    );
    assert_eq!(
        repo.reserve_project_submission("a", None, &title_a, None, None, "advanced")
            .unwrap(),
        "original"
    );
    assert!(
        repo.reserve_project_submission("a", None, &title_b, None, None, "advanced")
            .is_err()
    );
    assert!(repo.linked_project_plans(a.id.as_str()).unwrap().is_empty());
    assert!(!has_plan(&a));
    assert!(
        repo.publish_project_submission(
            ProjectPlanSubmission {
                request_id: "a",
                target: None,
                review: &title_a,
                material_commit: "original",
                source_ref: "HEAD",
                source_session: Some(a.id.as_str()),
                source_turn: None,
            },
            || Err("MCP request cancelled".into()),
            |_, _| panic!("Rolled-back plan must not publish"),
        )
        .is_err()
    );
    assert!(repo.linked_project_plans(a.id.as_str()).unwrap().is_empty());
    assert!(!has_plan(&a));
    assert!(
        repo.replay_project_submission("a", None, &title_a, None)
            .unwrap()
            .is_none()
    );
    let plan_a = write("a", None, &title_a, "original", Some(a.id.as_str())).unwrap();
    let plan_b = write("b", None, &title_b, "advanced", Some(a.id.as_str())).unwrap();
    assert_ne!(plan_a.plan_id, plan_b.plan_id);
    let session_entries = repo.linked_project_plans(a.id.as_str()).unwrap();
    assert_eq!(session_entries.len(), 2);
    for (entry, published) in session_entries.iter().zip([&plan_a, &plan_b]) {
        let by_id = repo.project_plan_versions(&published.plan_id).unwrap().1;
        assert_eq!(by_id.len(), 1);
        assert_eq!(entry.version.version_id, published.version_id);
        assert_eq!(
            serde_json::json!(entry.version),
            serde_json::json!(by_id[0])
        );
    }
    assert!(repo.linked_project_plans(b.id.as_str()).unwrap().is_empty());
    assert!(has_plan(&a));
    assert!(!has_plan(&b));
    assert_eq!(notifications.take(), [a.id.as_str(), a.id.as_str()]);
    let edit = write(
        "edit",
        Some(plan_a.plan_id.as_str()),
        &revised,
        "advanced",
        Some(b.id.as_str()),
    )
    .unwrap();
    assert!(has_plan(&b));
    let mut recipients = notifications.take();
    recipients.sort();
    let mut linked = [a.id.as_str(), b.id.as_str()];
    linked.sort();
    assert_eq!(recipients, linked);
    assert_eq!(
        repo.linked_project_plans(b.id.as_str()).unwrap()[0]
            .version
            .version_id,
        edit.version_id
    );
    assert_eq!(
        write(
            "edit",
            Some(plan_a.plan_id.as_str()),
            &revised,
            "advanced",
            None
        )
        .unwrap()
        .version_id,
        edit.version_id
    );
    assert!(notifications.take().is_empty());
    use crate::session::ProjectPlanConfirmationRoute;
    let admit = |plan, version, fingerprint, command| {
        repo.admit_project_plan_confirmation(plan, version, fingerprint, command)
            .map(|route| match route {
                ProjectPlanConfirmationRoute::Individual(save) => Some(save),
                ProjectPlanConfirmationRoute::Unavailable => None,
                ProjectPlanConfirmationRoute::Initiative(link) => {
                    panic!("unexpected initiative: {link:?}")
                }
            })
    };
    assert!(
        admit(
            &plan_a.plan_id,
            &plan_a.version_id,
            &plan_a.fingerprint,
            "old"
        )
        .unwrap()
        .is_none()
    );
    for (version, fingerprint) in [
        ("unknown", edit.fingerprint.as_str()),
        (edit.version_id.as_str(), "wrong"),
        (plan_b.version_id.as_str(), plan_b.fingerprint.as_str()),
    ] {
        assert!(admit(&plan_a.plan_id, version, fingerprint, "invalid").is_err());
    }
    assert!(repo.project_plan_confirmation("invalid").unwrap().is_none());
    let save = admit(
        &plan_a.plan_id,
        &edit.version_id,
        &edit.fingerprint,
        "confirm-first",
    )
    .unwrap()
    .unwrap();
    let first_change = crate::authority::ChangeId::from("change:first".to_owned());
    repo.bind_project_plan_confirmation_target("confirm-first", &first_change)
        .unwrap();
    assert!(repo.linked_project_plans(b.id.as_str()).unwrap()[0].version_confirmed);
    assert!(
        admit(
            &plan_a.plan_id,
            &edit.version_id,
            &edit.fingerprint,
            "different-command-for-edit",
        )
        .unwrap()
        .is_none()
    );
    let next_review = review("A next");
    let next = write(
        "another-edit",
        Some(plan_a.plan_id.as_str()),
        &next_review,
        "next-material",
        None,
    )
    .unwrap();
    assert!(!repo.linked_project_plans(b.id.as_str()).unwrap()[0].version_confirmed);
    let second = admit(
        &plan_a.plan_id,
        &next.version_id,
        &next.fingerprint,
        "confirm-second",
    )
    .unwrap()
    .unwrap();
    let second_change = crate::authority::ChangeId::from("change:second".to_owned());
    repo.bind_project_plan_confirmation_target("confirm-second", &second_change)
        .unwrap();
    assert_ne!(second.action_id(), save.action_id());
    assert!(
        admit(
            &plan_a.plan_id,
            &next.version_id,
            &next.fingerprint,
            "confirm-first",
        )
        .is_err()
    );
    let replay = admit(
        &plan_a.plan_id,
        &edit.version_id,
        &edit.fingerprint,
        "confirm-first",
    )
    .unwrap()
    .unwrap();
    assert_eq!(replay.action_id(), save.action_id());
    assert_eq!(replay.change_id, Some(first_change.clone()));
    drop(repo);
    let repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    let confirmations = repo
        .confirmations_for_project_plan(&plan_a.plan_id)
        .unwrap();
    let targets = confirmations
        .iter()
        .map(|confirmation| confirmation.change_id.clone())
        .collect::<Vec<_>>();
    assert_eq!(targets, vec![Some(first_change), Some(second_change)]);
    assert_eq!(
        repo.project_plan_confirmation("confirm-first")
            .unwrap()
            .unwrap()
            .version
            .version_id,
        edit.version_id
    );
}

#[test]
fn project_plan_registers_context_declarations_and_appends_versions() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("context-plans.sqlite3");
    let project = ProjectId::from("project:context-plan-tests".to_owned());
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "source".into(),
        )
        .unwrap();
    SessionStore::create_project_database(&database, &project, &sessions).unwrap();
    let repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    let review = |content: &str| {
        serde_json::from_value::<DefinitionReviewBundle>(serde_json::json!({
            "version":1,"locale":"en-US","description":"Declare a Context","title":"Context plan",
            "documents":{
                "proposal":"Proposal","design":"Design","tasks":"Task","specs":[],
                "contexts":[{"context":"initiative-plan","content":content}]
            }
        }))
        .unwrap()
    };
    let first = review("name: Initiative plan\nowns: reviews\nboundary: first\n");
    let publish = |request: &str, target: Option<&str>, review: &DefinitionReviewBundle| {
        repo.publish_project_submission(
            ProjectPlanSubmission {
                request_id: request,
                target,
                review,
                material_commit: "fixed",
                source_ref: "HEAD",
                source_session: Some(session.id.as_str()),
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap()
    };
    let version = publish("context-plan:first", None, &first);
    let linked = repo.linked_project_plans(session.id.as_str()).unwrap();
    assert_eq!(linked.len(), 1);
    assert_eq!(
        linked[0].version.review.documents.contexts[0].context,
        "initiative-plan"
    );
    assert_eq!(
        linked[0].version.review.documents.contexts[0].content,
        "name: Initiative plan\nowns: reviews\nboundary: first\n"
    );
    assert!(
        linked[0]
            .version
            .fingerprint
            .starts_with("definition-review:")
    );
    assert_eq!(
        repo.replay_project_submission("context-plan:first", None, &first, None)
            .unwrap()
            .unwrap()
            .version
            .version_id,
        version.version_id
    );

    let edited = review("name: Initiative plan\nowns: reviews\nboundary: second\n");
    let second = publish(
        "context-plan:second",
        Some(version.plan_id.as_str()),
        &edited,
    );
    assert_eq!(second.plan_id, version.plan_id);
    assert_eq!(second.sequence, 2);
    assert_ne!(second.fingerprint, version.fingerprint);
    let versions = repo.project_plan_versions(&version.plan_id).unwrap().1;
    assert_eq!(versions.len(), 2);
    assert_eq!(
        versions[1].review.documents.contexts[0].content,
        "name: Initiative plan\nowns: reviews\nboundary: second\n"
    );
    assert_eq!(
        repo.replay_project_submission(
            "context-plan:second",
            Some(version.plan_id.as_str()),
            &edited,
            None,
        )
        .unwrap()
        .unwrap()
        .version
        .version_id,
        second.version_id
    );
}

#[test]
fn plan_version_binds_schema_identity_while_request_replay_ignores_derived_binding() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("project.sqlite3");
    let project = ProjectId::from("project:schema-binding-tests".to_owned());
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "binding".into(),
        )
        .unwrap();
    SessionStore::create_project_database(&database, &project, &sessions).unwrap();
    let repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    let binding = |schema: &str, digest: &str| {
        serde_json::json!({
            "schema": schema,
            "identity": {"source":"package","version":1,"digest":digest}
        })
    };
    let review = |binding: serde_json::Value| {
        serde_json::from_value::<DefinitionReviewBundle>(serde_json::json!({
            "version":1,"locale":"en-US","description":"Exact intent","title":"Bound plan",
            "schemaBinding": binding,
            "documents":{"proposal":"Proposal","design":"Design","tasks":"Task","specs":[]}
        }))
        .unwrap()
    };
    let first = review(binding("sdable-schema-v1", "sha256:first"));
    let version = repo
        .publish_project_submission(
            ProjectPlanSubmission {
                request_id: "schema-binding:first",
                target: None,
                review: &first,
                material_commit: "commit:first",
                source_ref: "HEAD",
                source_session: Some(session.id.as_str()),
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(version.schema_binding, first.schema_binding);
    let latest = repo
        .latest_project_plan_version(&version.plan_id)
        .unwrap()
        .unwrap();
    assert_eq!(latest.schema_binding, first.schema_binding);

    let replay = review(binding("sdable-schema-v1", "sha256:later"));
    let replayed = repo
        .replay_project_submission("schema-binding:first", None, &replay, None)
        .unwrap()
        .unwrap();
    assert_eq!(replayed.version.version_id, version.version_id);
    assert_eq!(replayed.version.schema_binding, first.schema_binding);

    assert_eq!(
        repo.project_plan_linked_sessions().unwrap(),
        vec![session.id.as_str().to_owned()]
    );
}

#[test]
fn workflow_document_format_rejects_contexts_outside_the_sdable_workflow() {
    let documents = |contexts: bool| {
        let mut documents = serde_json::json!({
            "proposal":"Proposal","design":"Design","tasks":"Task","specs":[]
        });
        if contexts {
            documents["contexts"] = serde_json::json!([
                {"context":"initiative-plan","content":"name: Plan\n"}
            ]);
        }
        serde_json::from_value::<crate::authority::DefinitionDocuments>(documents).unwrap()
    };
    crate::session::validate_documents_for_workflow(&documents(false), "spec-driven", false)
        .unwrap();
    let error =
        crate::session::validate_documents_for_workflow(&documents(true), "spec-driven", false)
            .unwrap_err();
    assert!(error.contains("documents.contexts"), "{error}");
    crate::session::validate_documents_for_workflow(&documents(true), "sdable-schema-v1", true)
        .unwrap();
}

#[test]
fn an_initiative_member_admits_one_exact_version_under_its_stable_command() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("project.sqlite3");
    let project = ProjectId::from("project:initiative-member-admission".to_owned());
    SessionStore::create_project_database(&database, &project, &SessionStore::default()).unwrap();
    let repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
        "version":1,"locale":"en-US","description":"Exact intent","title":"Member",
        "documents":{"proposal":"Proposal","design":"Design","tasks":"Task","specs":[]}
    }))
    .unwrap();
    let version = repo
        .publish_project_submission(
            ProjectPlanSubmission {
                request_id: "member",
                target: None,
                review: &review,
                material_commit: "commit:member",
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    let command = ProjectPlanConfirmation::member_command("group", &version.plan_id);
    let admitted = repo
        .admit_initiative_member_confirmation(
            &version.plan_id,
            &version.version_id,
            &version.fingerprint,
            &command,
        )
        .unwrap();
    assert_eq!(admitted.command_id, command);
    assert!(admitted.change_id.is_none());
    let replayed = repo
        .admit_initiative_member_confirmation(
            &version.plan_id,
            &version.version_id,
            &version.fingerprint,
            &command,
        )
        .unwrap();
    assert_eq!(replayed.command_id, admitted.command_id);
    assert_eq!(replayed.version.version_id, admitted.version.version_id);
    assert_eq!(replayed.change_id, admitted.change_id);
    assert!(
        repo.admit_initiative_member_confirmation(
            &version.plan_id,
            &version.version_id,
            "sha256:not-the-version",
            &command,
        )
        .is_err()
    );
    assert!(
        repo.admit_initiative_member_confirmation(
            &version.plan_id,
            &version.version_id,
            &version.fingerprint,
            &ProjectPlanConfirmation::member_command("other-group", &version.plan_id),
        )
        .is_err()
    );
    let crate::session::ProjectPlanConfirmationRoute::Unavailable = repo
        .project_plan_confirmation_route(
            &version.plan_id,
            &version.version_id,
            &version.fingerprint,
        )
        .unwrap()
    else {
        panic!("an admitted member is not offered to the individual route");
    };
}
