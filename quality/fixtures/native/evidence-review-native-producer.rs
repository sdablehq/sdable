use sdable_core::{
    Project,
    action::{
        ActionActor, ActionDefinition, ActionExecution, ActionExecutionId, ActionKey, ActionStatus,
        ActionStep, ActionStepStatus, ready_request::ReadyRequestStatus,
    },
    authority::{
        AttemptId, CommandId, CreateChangeInput, RequirementDefinition, RequirementKind,
        RequirementOperation, Stage,
    },
    authority_storage::AuthorityRepository,
    error::ErrorScope,
    evidence::{
        EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
        resources,
        review::{CodebaseVerdict, RequirementVerdict, ReviewResult},
    },
    git_material,
    project_storage::ProjectDataPaths,
    session::{
        AgentTrigger, AgentTurnStatus, SessionAnchorKind, SessionMessageSource, SessionStore,
        TurnId,
    },
    work_storage::FixtureSelection,
};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input: Value = serde_json::from_slice(&fs::read(&args[1]).unwrap()).unwrap();
    let project: Project = serde_json::from_value(input["project"].clone()).unwrap();
    let temporary = fs::canonicalize(input["temporary"].as_str().unwrap()).unwrap();
    let app_data = fs::canonicalize(input["appData"].as_str().unwrap()).unwrap();
    let identifier = app_data.file_name().unwrap().to_str().unwrap();
    let suffix = identifier
        .strip_prefix("com.sdable.desktop.reviewtest.")
        .unwrap();
    assert!(suffix.len() == 32 && suffix.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(
        fs::canonicalize(&project.source_path)
            .unwrap()
            .starts_with(&temporary)
    );
    assert!(
        fs::canonicalize(&project.management_path)
            .unwrap()
            .starts_with(&app_data)
    );
    assert_eq!(
        input["applicationStopped"], true,
        "offline fixture requires the scoped App stop receipt"
    );
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    paths.validate_for_maintenance().unwrap();
    assert!(paths.database.is_file());
    let mut repository = AuthorityRepository::open_project(&paths.database, &project.id).unwrap();
    let change = repository.create_change(&project.id, CommandId::from("native-fixture-create".to_string()), CreateChangeInput {
        title: "Native proof review fixture".into(),
        description: "Explicit current-owner fixture; not Human approval, Provider execution, Ready or Accept.".into(),
        spec_keys: vec![], requirement_keys: vec![], principle_keys: vec![],
        destination_ref: Some("main".into()), context_change_ids: vec![],
    }).unwrap();
    let change = repository
        .add_draft_requirement(
            &project.id,
            &change.id,
            CommandId::from("native-fixture-requirement".to_string()),
            change.revision,
            RequirementDefinition {
                kind: RequirementKind::VisualResult,
                spec: "native-review-fixture".into(),
                operation: RequirementOperation::Added,
                content: "Read the same persisted proof review from every domain entry.".into(),
                scenarios: vec![
                    "Requirement, worker and reviewer entries preserve the frozen result.".into(),
                ],
            },
        )
        .unwrap();
    let workspace = change
        .workspace
        .id
        .clone()
        .expect("creation owns the workspace identity");
    let head = input["head"].as_str().unwrap();
    git_material::ensure_workspace_at_commit(&project.source_path, workspace.as_str(), head, None)
        .unwrap();
    let attempt = AttemptId::from("native-review-fixture-attempt".to_string());
    let change = repository
        .begin_running_with_basis(
            &project.id,
            &change.id,
            CommandId::from("native-fixture-running".to_string()),
            change.revision,
            attempt.clone(),
            workspace,
            "main".into(),
            head.into(),
            "native-review-fixture-definition".into(),
            vec![],
        )
        .unwrap();
    let requirement_key = change.requirements[0].id.as_str().to_string();
    let before = SessionStore::read_project_snapshot(&paths.database, &project.id).unwrap();
    let mut sessions = before.clone();
    let mut identities = Vec::new();
    let model = input["selection"]["model"].as_str().unwrap();
    let effort = input["selection"]["reasoningEffort"]
        .as_str()
        .map(str::to_owned);
    let now = input["nowMs"].as_u64().unwrap();
    for (index, (role, title, trigger)) in [
        ("worker", "Native Review worker", AgentTrigger::Run),
        (
            "reviewer",
            "Native Proof reviewer",
            AgentTrigger::EvidenceReview,
        ),
        (
            "failed",
            "Native Failed reviewer",
            AgentTrigger::EvidenceReview,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let session = sessions
            .open_change_session(
                &project.id,
                change.id.clone(),
                vec![],
                Stage::Running,
                Some(attempt.clone()),
                "codex".into(),
                format!("native-fixture-{role}"),
            )
            .unwrap();
        let session = sessions.bind_intent(&session.id, trigger).unwrap();
        sessions
            .record_model_selection(
                &session.id,
                format!("native-model-{role}"),
                session.revision,
                model.into(),
                effort.clone(),
                None,
            )
            .unwrap();
        let turn = TurnId::from(format!("native-fixture-turn-{role}"));
        let event = format!("native-fixture-anchor-{role}");
        sessions
            .begin_turn(
                turn.clone(),
                &session.id,
                model.into(),
                effort.clone(),
                None,
                Some("requestApproval".into()),
                format!("native-fixture-input-{role}"),
                event.clone(),
                now + index as u64,
            )
            .unwrap();
        sessions
            .admit_human_anchor(
                &session.id,
                &turn,
                &event,
                SessionAnchorKind::HumanCommand,
                SessionMessageSource::Sdable,
                title,
            )
            .unwrap();
        sessions
            .finish_turn(
                &turn,
                AgentTurnStatus::Completed,
                None,
                None,
                now + 10 + index as u64,
            )
            .unwrap();
        identities.push((role, session.id, turn, title));
    }
    let original = input["imageDataUri"].as_str().unwrap();
    let image_reference = resources::retain(&paths.resources, original).unwrap();
    let resource = Path::new(image_reference.splitn(3, ':').nth(2).unwrap());
    assert_eq!(
        fs::canonicalize(resource.parent().unwrap()).unwrap(),
        fs::canonicalize(&paths.resources).unwrap()
    );
    let basis = "native-review-fixture-historical-material";
    repository.seed_domains_for_test(&project.id, &FixtureSelection::Change(change.id.clone()), |work| {
        let definition = ActionDefinition::registered(ActionKey::ImplementChange);
        let execution_id = ActionExecutionId::from("native-fixture-implementation".to_string());
        work.actions.put(ActionExecution {
            id: execution_id.clone(),
            project_id: project.id.clone(),
            change_id: Some(change.id.clone()),
            attempt_id: Some(attempt.clone()),
            session_id: Some(identities[0].1.clone()),
            domain: definition.domain,
            actor: ActionActor::Agent { session_id: identities[0].1.as_str().to_string() },
            kind: ActionKey::ImplementChange,
            title: "Offline native review fixture".into(),
            presentation: definition.presentation,
            status: ActionStatus::Active,
            started_at_ms: now,
            updated_at_ms: now,
            deadline_at_ms: now.saturating_add(86_400_000),
            objective: Some("Offline review UI fixture; no Provider or Ready execution.".into()),
            trigger: Some("offline-native-review-fixture".into()),
            supersedes_execution_id: None,
            material_basis: None,
            configuration_basis: None,
            result_reason: None,
            result_source_turn_id: None,
            source_command_id: None,
                confirmation_basis: None,
            steps: definition.steps.iter().map(|key| ActionStep {
                key: (*key).into(),
                status: ActionStepStatus::Active,
                ..Default::default()
            }).collect(),
            outputs: vec![],
            blocker: None,
            next_action: None,
            error_code: None,
            recoverable: false,
            result_summary: None,
            projection_revision: None,
            revision: 0,
        }).unwrap();
        for (kind, content, suffix) in [
            (EvidenceKind::Text, "# Frozen observation\n\nThe complete reason and its limitations remain visible.".to_string(), "text"),
            (EvidenceKind::Image, image_reference.clone(), "image"),
        ] {
            work.evidence.submit_evidence(&project.id, &change.id, &attempt, Some(identities[0].1.clone()), EvidenceInput { kind, summary: format!("Frozen {suffix} fixture; this is not a real Provider observation."), content }, vec![EvidenceBindingInput {
                requirement_key: requirement_key.clone(), applicability_rationale: "Retained by the current evidence owner for native UI acceptance.".into(),
                limitations: vec!["Controlled fixture; this is not a real Provider proof review.".into()],
            }], basis.into(), EvidenceProvenance { source: EvidenceSource::AgentReport, source_action_execution: None }, format!("native-evidence-{suffix}")).unwrap();
        }
        let mut review = work.evidence.review_input(&project.id, &change.id, &attempt, basis, change.requirements.clone());
        review.preview_context = Some(serde_json::from_value(json!({
            "availability":"available", "reason":"Only the first Preview service was available.", "diagnostic":null,
            "projectServices":null, "selection":null,
            "services":[
                {"serviceId":"native-available","name":"Available Preview","presentation":null,"state":"running","availability":"available","error":null,"diagnostic":null},
                {"serviceId":"native-unavailable","name":"Unavailable Preview","presentation":null,"state":"running","availability":"unavailable","error":"Controlled service unavailability","diagnostic":null},
                {"serviceId":"native-unknown","name":"Unknown Preview","presentation":null,"state":"running","availability":"unknown","error":null,"diagnostic":null}
            ]
        })).unwrap());
        let rejected_key = "native-fixture-rejected";
        let (rejected_request, _) = work.actions.submit_ready_request(
            &execution_id, rejected_key, &identities[0].1, &TurnId::from("native-fixture-turn-worker".to_string()), "test: fixture", now + 20,
        ).unwrap();
        work.evidence.begin_review(identities[1].1.clone(), execution_id.clone(), rejected_request.request_id, review.clone()).unwrap();
        let rejected = work.evidence.finish_review_result(&identities[1].1, &review, ReviewResult {
            codebase: CodebaseVerdict {
                approved: false,
                summary: Some("Synthetic code review requests an implementation change.".into()),
                reason: "Offline native fixture: scoped code review requests an implementation change; this is synthetic UI data, not a Provider assessment.".into(),
            },
            verdicts: vec![RequirementVerdict {
                requirement_key: requirement_key.clone(), approved: false,
                summary: Some("Frozen material is readable; independent native execution proof is missing.".into()),
                reason: "## More proof is needed\n\n**Observed:** the frozen material is readable.\n\n**Missing:** independent native execution evidence.\n\n- Keep this full explanation.\n- Do not infer availability from a running service.".into(),
                evidence_feedback: vec![],
            }],
        }).unwrap();
        work.actions.finish_submission(&execution_id, rejected_key, Ok(json!({
            "status":"continue", "reason":"codebaseReview", "reviewSessionId":rejected.session_id,
        })), now + 21).unwrap();
        let failed_key = "native-fixture-failed";
        let (failed_request, _) = work.actions.submit_ready_request(
            &execution_id, failed_key, &identities[0].1, &TurnId::from("native-fixture-turn-worker".to_string()), "test: fixture", now + 22,
        ).unwrap();
        work.evidence.begin_review(identities[2].1.clone(), execution_id.clone(), failed_request.request_id, review).unwrap();
        let failure = ErrorScope::named("agentTurnFailed").message("Native fixture reviewer transport failure");
        work.evidence.fail_review_error(&identities[2].1, &failure);
        work.actions.finish_submission(&execution_id, failed_key, Err(failure.into()), now + 23).unwrap();
        Ok(())
    }).unwrap();
    drop(repository);
    sessions
        .persist_project_delta(&paths.database, &project.id, &before)
        .unwrap();
    let repository = AuthorityRepository::open_project(&paths.database, &project.id).unwrap();
    for (index, expected_status) in [
        (1, ReadyRequestStatus::Completed),
        (2, ReadyRequestStatus::Failed),
    ] {
        let review = repository
            .review_for_session(&project.id, &change.id, &identities[index].1)
            .unwrap()
            .unwrap();
        let request = repository
            .ready_request_for_change(
                &project.id,
                &change.id,
                review.ready_request_id.as_deref().unwrap(),
            )
            .unwrap()
            .unwrap();
        assert_eq!(request.status, expected_status);
        assert_eq!(
            request.requester_session_id.as_ref(),
            Some(&identities[0].1)
        );
        assert_eq!(request.execution_id, review.execution_id);
        let execution = work.actions.execution(&request.execution_id).unwrap();
        assert_eq!(execution.kind, ActionKey::ImplementChange);
        assert_eq!(execution.session_id.as_ref(), Some(&identities[0].1));
    }
    let result = json!({
        "boundary":"offline current-owner fixture; no Provider dispatch, Ready execution or Human acceptance",
        "previewConfiguration":"unknown",
        "projectId":project.id,"changeId":change.id,"changeTitle":change.title,"requirementKey":requirement_key,
        "resourcePath":resource,"resourceDirectory":paths.resources,"stage":change.stage,"revision":change.revision,
        "sessions":identities.iter().map(|(role,id,turn,title)|json!({"role":role,"id":id,"turnId":turn,"title":title})).collect::<Vec<_>>()
    });
    fs::write(&args[2], serde_json::to_vec_pretty(&result).unwrap()).unwrap();
}
