use super::*;
use sdable_core::{
    action::{ActionExecutionId, ActionStatus},
    authority::{
        ChangeId, CommandId, CreateChangeInput, DefinitionDocuments, DefinitionSpecDocument,
        RequirementKind, Stage,
        cleanup::{CleanupKind, CleanupStep},
    },
    session_context::OutputLocale,
};

fn now() -> u64 {
    crate::control_plane::now_ms().unwrap()
}

fn completed_data(response: crate::response::AppResponse) -> Value {
    match response {
        crate::response::AppResponse::Completed(envelope) => {
            assert_eq!(envelope.code, crate::i18n::CODE_OK, "{}", envelope.data);
            envelope.data
        }
        other => panic!("expected a completed command response: {other:?}"),
    }
}

fn invalid_documents() -> DefinitionDocuments {
    DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: plan().documents.proposal,
        design: plan().documents.design,
        tasks: plan().documents.tasks,
        specs: vec![DefinitionSpecDocument {
            capability: "retained-probe-bad".into(),
            content: "## ADDED Requirements\n\n### Requirement: Bad marker\nThe system SHALL display a bad marker.\n".into(),
        }],
    }
}

fn create_cancelled_source(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    documents: DefinitionDocuments,
    suffix: &str,
) -> ChangeId {
    let source = state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.create_change(
                project,
                CommandId::from(format!("retained-probe:source:{suffix}")),
                CreateChangeInput {
                    title: format!("Retained plan source {suffix}"),
                    description: "The retained plan stays with its original Change.".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    let fingerprint = sdable_core::authority::definition_documents_fingerprint(&documents);
    let source = state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.record_definition(
                project,
                &source.id,
                CommandId::from(format!("retained-probe:source-definition:{suffix}")),
                source.revision,
                "main".into(),
                "source-commit".into(),
                fingerprint.clone(),
                documents,
                Vec::new(),
                Vec::new(),
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    let cleanup = state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.update_change(project, &source.id, &[], &[], |store| {
                store
                    .begin_cleanup(project, &source.id, source.revision, CleanupKind::Delete)
                    .map_err(Into::into)
            })
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
        .key();
    state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.update_change(project, &source.id, &[], &[], |store| {
                for step in CleanupStep::ORDER {
                    store.acknowledge_cleanup_step(&cleanup, step)?;
                }
                store.finish_cleanup(&cleanup).map_err(Into::into)
            })
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    let cancelled = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.change(project, &source.id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(cancelled.stage, Stage::Cancelled);
    assert_eq!(
        cancelled.definition_fingerprint.as_deref(),
        Some(fingerprint.as_str())
    );
    source.id
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, _node: &Path) {
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, root);
    let project = &fixture.project.id;

    let source = create_cancelled_source(&state, project, plan().documents, "source");
    let cancelled = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.change(project, &source)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    let command = format!("retained-probe:copy:{}", now());
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(bool, Value)>::new()));
    let returned = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let events = std::sync::Arc::clone(&events);
        let returned = std::sync::Arc::clone(&returned);
        let observed = command.clone();
        app.listen("sdable-action-execution-progress", move |event| {
            let Ok(value) = serde_json::from_str::<Value>(event.payload()) else {
                return;
            };
            if value.get("sourceCommandId").and_then(Value::as_str) != Some(observed.as_str()) {
                return;
            }
            events
                .lock()
                .unwrap()
                .push((returned.load(std::sync::atomic::Ordering::SeqCst), value));
        });
    }
    let data = completed_data(tauri::async_runtime::block_on(
        crate::commands::change_draft::create_draft_from_cancelled_plan(
            app.clone(),
            project.as_str().to_owned(),
            source.as_str().to_owned(),
            cancelled.revision,
            command.clone(),
            OutputLocale::EnUs,
        ),
    ));
    returned.store(true, std::sync::atomic::Ordering::SeqCst);
    let draft: ChangeRecord = serde_json::from_value(data).unwrap();
    let observed = events.lock().unwrap();
    let first = observed
        .first()
        .expect("the creation publishes progress before its command returns");
    assert!(
        !first.0,
        "the first creation progress arrives before the command returns"
    );
    assert_eq!(first.1["changeId"], Value::Null);
    assert_eq!(first.1["status"], "active");
    assert!(
        first.1["steps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|step| step["key"] == "createDraft" && step["status"] == "active")
    );
    assert!(observed.iter().any(|(_, event)| {
        event["changeId"].as_str() == Some(draft.id.as_str())
            && event["steps"]
                .as_array()
                .unwrap()
                .iter()
                .any(|step| step["key"] == "createDraft" && step["status"] == "completed")
    }));
    drop(observed);
    assert_eq!(draft.stage, Stage::Draft);
    assert_ne!(draft.id, source);
    let expected = sdable_core::authority::definition_documents_fingerprint(&plan().documents);
    let action_id =
        sdable_core::action::ActionExecutionId::from(format!("draft-creation:{command}"));
    let action = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.action_execution(project, &action_id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert_eq!(
        action.status,
        ActionStatus::Completed,
        "action: {action:#?}"
    );
    assert!(
        draft.definition_documents.is_some(),
        "the copied Draft retains its body"
    );
    let fresh = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.change(project, &draft.id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(
        fresh.definition_fingerprint.as_deref(),
        Some(expected.as_str()),
        "fresh: {fresh:#?}"
    );
    assert!(
        fresh
            .requirements
            .iter()
            .any(|requirement| requirement.kind == RequirementKind::OpenSpec)
    );
    assert!(!fresh.requirement_keys.is_empty());
    let receipt = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.definition_execution_receipt(action_id.as_str(), project, &draft.id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
        .expect("the retained Definition receipt is readable by its original command");
    assert_eq!(
        receipt.0.definition_fingerprint.as_deref(),
        Some(expected.as_str())
    );
    assert!(!receipt.0.requirements.is_empty());
    let readback = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.creation_outcome(project, &CommandId::from(command.clone()))
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
        .expect("the original creation command reads its own Draft");
    assert_eq!(readback.id, draft.id);
    let source_after = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.change(project, &source)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(
        source_after.definition_fingerprint.as_deref(),
        Some(expected.as_str()),
        "the source keeps its own material fingerprint"
    );

    state
        .change
        .update_action(project, &action_id, None, now(), |action| {
            action.status = ActionStatus::NeedsInput;
            action.updated_at_ms = now();
            Ok(())
        })
        .unwrap();
    let retried = completed_data(tauri::async_runtime::block_on(
        crate::commands::change_draft::create_draft_from_cancelled_plan(
            app.clone(),
            project.as_str().to_owned(),
            source.as_str().to_owned(),
            cancelled.revision,
            command.clone(),
            OutputLocale::EnUs,
        ),
    ));
    let retried: ChangeRecord = serde_json::from_value(retried).unwrap();
    assert_eq!(retried.id, draft.id, "retry reuses the same Draft");
    let settled = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.action_execution(project, &action_id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert_eq!(settled.status, ActionStatus::Completed);
    assert!(
        settled
            .steps
            .iter()
            .all(|step| step.status != sdable_core::action::ActionStepStatus::Active),
        "an interrupted Definition settlement must not leave an active step"
    );

    let form_command = format!("retained-probe:form:{}", now());
    let form = completed_data(tauri::async_runtime::block_on(
        crate::commands::change_draft::create_change(
            app.clone(),
            project.as_str().to_owned(),
            "Form probe draft".into(),
            form_command.clone(),
            Some("Form description".into()),
            None,
            None,
            Some("main".into()),
            None,
            None,
            None,
            None,
            OutputLocale::EnUs,
        ),
    ));
    let form: ChangeRecord = serde_json::from_value(form).unwrap();
    let form_action = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.action_execution(
                project,
                &ActionExecutionId::from(format!("draft-creation:{form_command}")),
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert_eq!(form_action.status, ActionStatus::Completed);
    assert_eq!(form_action.change_id.as_ref(), Some(&form.id));
    let replayed = completed_data(tauri::async_runtime::block_on(
        crate::commands::change_draft::create_change(
            app.clone(),
            project.as_str().to_owned(),
            "Form probe draft".into(),
            form_command.clone(),
            Some("Form description".into()),
            None,
            None,
            Some("main".into()),
            None,
            None,
            None,
            None,
            OutputLocale::EnUs,
        ),
    ));
    let replayed: ChangeRecord = serde_json::from_value(replayed).unwrap();
    assert_eq!(
        replayed.id, form.id,
        "the same form command replays its Draft"
    );
    let selection = tauri::async_runtime::block_on(
        crate::commands::service_configuration::set_change_runtime_selection(
            app.clone(),
            project.as_str().to_owned(),
            form.id.as_str().to_owned(),
            Some(Vec::new()),
            0,
        ),
    )
    .expect("the form entry can save its service selection after creation");
    assert_eq!(selection.change_id, form.id);
    assert_eq!(selection.revision, 1);

    let stale_command = format!("retained-probe:stale:{}", now());
    let stale = tauri::async_runtime::block_on(
        crate::commands::change_draft::create_draft_from_cancelled_plan(
            app.clone(),
            project.as_str().to_owned(),
            source.as_str().to_owned(),
            cancelled.revision + 1,
            stale_command.clone(),
            OutputLocale::EnUs,
        ),
    );
    match stale {
        crate::response::AppResponse::Completed(envelope) => {
            assert_ne!(envelope.code, crate::i18n::CODE_OK);
        }
        other => panic!("stale source must reject through the command response: {other:?}"),
    }
    let stale_action = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.action_execution(
                project,
                &ActionExecutionId::from(format!("draft-creation:{stale_command}")),
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
        .expect("a pre-Draft failure is readable by its original command");
    assert_eq!(stale_action.status, ActionStatus::Failed);
    assert!(stale_action.change_id.is_none());
    assert!(stale_action.result_summary.is_some());

    let retry_command = format!("retained-probe:retry:{}", now());
    let first = tauri::async_runtime::block_on(
        crate::commands::change_draft::create_draft_from_cancelled_plan(
            app.clone(),
            project.as_str().to_owned(),
            source.as_str().to_owned(),
            cancelled.revision + 1,
            retry_command.clone(),
            OutputLocale::EnUs,
        ),
    );
    match first {
        crate::response::AppResponse::Completed(envelope) => {
            assert_ne!(envelope.code, crate::i18n::CODE_OK);
        }
        other => panic!("the first attempt must fail before Draft creation: {other:?}"),
    }
    let retried = completed_data(tauri::async_runtime::block_on(
        crate::commands::change_draft::create_draft_from_cancelled_plan(
            app.clone(),
            project.as_str().to_owned(),
            source.as_str().to_owned(),
            cancelled.revision,
            retry_command.clone(),
            OutputLocale::EnUs,
        ),
    ));
    let retried: ChangeRecord = serde_json::from_value(retried).unwrap();
    assert_ne!(retried.id, source);
    let retried_action = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.action_execution(
                project,
                &ActionExecutionId::from(format!("draft-creation:{retry_command}")),
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
        .expect("the retried command admits a durable execution");
    assert_eq!(
        retried_action.status,
        ActionStatus::Completed,
        "{retried_action:#?}"
    );
    assert_eq!(retried_action.change_id.as_ref(), Some(&retried.id));
    assert!(
        state
            .change
            .authority
            .read_owned(project, |repo| {
                repo.definition_execution_receipt(
                    format!("draft-creation:{retry_command}").as_str(),
                    project,
                    &retried.id,
                )
                .map_err(sdable_core::error::ErrorInput::from)
            })
            .unwrap()
            .is_some(),
        "the retried retained save is readable by the original command"
    );

    let bad_documents = invalid_documents();
    let bad_fingerprint = sdable_core::authority::definition_documents_fingerprint(&bad_documents);
    let bad_source = create_cancelled_source(&state, project, bad_documents, "bad");
    let bad_cancelled = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.change(project, &bad_source)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    let bad_command = format!("retained-probe:bad:{}", now());
    let bad_draft = completed_data(tauri::async_runtime::block_on(
        crate::commands::change_draft::create_draft_from_cancelled_plan(
            app.clone(),
            project.as_str().to_owned(),
            bad_source.as_str().to_owned(),
            bad_cancelled.revision,
            bad_command.clone(),
            OutputLocale::EnUs,
        ),
    ));
    let bad_draft: ChangeRecord = serde_json::from_value(bad_draft).unwrap();
    assert!(bad_draft.definition_documents.is_some());
    assert!(
        bad_draft.definition_fingerprint.is_none(),
        "a rejected body must not become a recorded Definition"
    );
    let bad_action = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.action_execution(
                project,
                &ActionExecutionId::from(format!("draft-creation:{bad_command}")),
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
        .expect("the rejection execution is readable");
    assert_eq!(
        bad_action.status,
        ActionStatus::NeedsInput,
        "{bad_action:#?}"
    );
    assert!(bad_action.steps.iter().any(|step| step.key == "validate"
        && step.status == sdable_core::action::ActionStepStatus::Failed
        && step.diagnostic.is_some()));
    let bad_source_after = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.change(project, &bad_source)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(
        bad_source_after.definition_fingerprint.as_deref(),
        Some(bad_fingerprint.as_str())
    );

    print_record(
        "retained_draft_creation",
        json!({
            "retainedDefinitionRecorded": true,
            "sourcePreserved": true,
            "interruptedRetrySettled": true,
            "formDraftReplayed": true,
            "serviceSelectionSaved": true,
            "preDraftRetrySettled": true,
            "strictRejectionRetained": true
        }),
    );
}
