#![cfg(test)]
use super::*;
use crate::control_plane::action_dispatch_tests::Fixture;
use sdable_core::{
    agent_context::AgentContextAssembly,
    authority::{
        AuthorityStore, ChangeRecord, CommandId, DefinitionDocuments, DefinitionSpecDocument,
        review::{ReviewComments, ReviewDraft},
    },
    rework_context::{ReworkContext, ReworkExecution, ReworkReadySource},
    session_context::{
        ContextDocument, InternalPromptConfiguration, SessionContextEnvelope, assemble_agent_input,
    },
    work_round::{SubmissionStatus, WorkRoundSubmission},
};
use serde_json::{Value, json};

fn envelope(change: &ChangeRecord, receipt: &ActionExecution) -> SessionContextEnvelope {
    let execution = ReworkExecution::from(receipt);
    let rework = ReworkContext {
        submitted_review: ReviewDraft {
            candidate_basis: "projection-basis".into(),
            revision: change.revision,
            draft_version: 0,
            comments: ReviewComments {
                observations: Vec::new(),
                overall: "检查启动结果的默认投影，复用已有成果。".into(),
                requirements: Default::default(),
            },
        },
        original_ready: Some(ReworkReadySource {
            receipt: WorkRoundSubmission {
                request_id: "projection-only-ready".into(),
                round_id: None,
                execution_id: receipt.id.clone(),
                requester_session_id: None,
                requester_turn_id: None,
                commit_message: None,
                work_report: None,
                request_key: "projection-only".into(),
                status: SubmissionStatus::Completed,
                created_at_ms: receipt.started_at_ms,
                updated_at_ms: receipt.updated_at_ms,
                result: None,
                error: None,
            },
            change_revision: change.revision,
            execution: execution.clone(),
        }),
        original_candidate: None,
        original_review: None,
        executions: vec![execution],
        limitations: vec!["仅验证真实启动回执到输入投影的边界。".into()],
    };
    let mut facts: SessionContextEnvelope = serde_json::from_value(json!({
        "schemaVersion": sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION,
        "lifecycle": [], "currentStage": "Running", "currentTask": "局部核实启动成果",
        "sessionSpace": "changes", "subject": null,
        "projectId": receipt.project_id, "workspace": "/managed",
        "change": change, "attempt": null,
        "semanticDocuments": [], "evidence": [], "evidenceBindings": [], "candidates": []
    }))
    .unwrap();
    facts.rework_context = Some(rework);
    facts.semantic_documents.push(ContextDocument {
        kind: "executionResult".into(),
        key: receipt.id.as_str().into(),
        path: String::new(),
        content: serde_json::to_string(receipt).unwrap(),
    });
    facts
}

fn encoded_context(
    facts: &SessionContextEnvelope,
    prompts: &InternalPromptConfiguration,
    turn: &str,
    long_definition: &str,
    nested_marker: &str,
) -> Value {
    let input = assemble_agent_input(
        facts,
        sdable_core::session::AgentIntent::Execute,
        prompts,
        &[],
        "",
        "继续局部核实",
    )
    .unwrap();
    let prepared = crate::agent_runtime::PreparedAgentInput::new(
        input,
        crate::agent_runtime::AgentInputBinding {
            session_id: "session:projection".into(),
            turn_id: turn.into(),
            user_event_id: format!("user:{turn}"),
        },
        crate::agent_runtime::AgentInputDisplay {
            image_offsets: Vec::new(),
            kind: sdable_core::session::SessionEventKind::HumanCommand,
            source: sdable_core::session::SessionMessageSource::Sdable,
            display_text: Some("继续局部核实".into()),
            human_input: None,
            image_count: 0,
        },
    )
    .unwrap();
    let supplement = prepared.supplement_meta();
    let encoded = supplement.to_string();
    assert!(!encoded.contains(long_definition));
    assert!(!encoded.contains(nested_marker));
    supplement["sdable.com/turn-supplement"]["context"].clone()
}

fn projections(context: &Value) -> [&Value; 2] {
    [
        &context["rework"]["originalReady"]["executionResult"],
        &context["rework"]["executionResults"]["items"][0],
    ]
}

fn read_original(assembly: &AgentContextAssembly, original: &Value) -> Value {
    let mut content = String::new();
    let mut offset = 0;
    loop {
        let page = assembly
            .read(
                original["ref"].as_str().unwrap(),
                Some(original["version"].as_str().unwrap()),
                offset,
            )
            .unwrap();
        content.push_str(page["content"].as_str().unwrap());
        let Some(next) = page["nextOffset"].as_u64() else {
            break;
        };
        assert!(next as usize > offset);
        offset = next as usize;
    }
    serde_json::from_str(&content).unwrap()
}

#[test]
fn startup_receipts_stay_complete_while_rework_inputs_remain_compact_after_refresh() {
    let prompts = InternalPromptConfiguration::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../resources/prompts/manifest.json"),
    )
    .unwrap();
    let long_definition = "HOST_STARTUP_DEFINITION_ORIGINAL_ONLY_返工🙂".repeat(600);
    let nested_marker = "HOST_STARTUP_NESTED_SPEC_ORIGINAL_ONLY";
    for kind in [ActionKey::ApproveAndRun, ActionKey::ResumeChange] {
        let fixture = Fixture::new(vec![]);
        let mut owner = ManagedExecution {
            receipt: fixture.begin_key(kind).unwrap(),
        };
        let id = owner.id().clone();
        let admitted = fixture.current(&id);
        let mut change = AuthorityStore::default()
            .create_change_with_description(
                &admitted.project_id,
                CommandId::from("projection-change".to_string()),
                "启动回执投影".into(),
                "保留准确目标，并按需读取历史启动原件。".into(),
                vec![],
                vec![],
                vec![],
                None,
            )
            .unwrap();
        change.definition_documents = Some(DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
            contexts: Vec::new(),
            proposal: long_definition.clone(),
            design: "完整启动方案原件".into(),
            tasks: "已有施工记录".into(),
            specs: vec![DefinitionSpecDocument {
                capability: "startup-projection".into(),
                content: nested_marker.into(),
            }],
        });
        let session = SessionId::from("session:startup-original".to_string());
        let startup = match kind {
            ActionKey::ApproveAndRun => serde_json::to_value(crate::ApproveAndRunResult {
                change: change.clone(),
                services: vec![],
                session_id: session,
            }),
            ActionKey::ResumeChange => serde_json::to_value(crate::ResumeChangeExecutionResult {
                change: change.clone(),
                services: vec![],
                session_id: session,
            }),
            _ => unreachable!(),
        }
        .unwrap();
        for step in &admitted.steps {
            owner
                .receipt
                .dependency_step(
                    &step.key,
                    ActionStepStatus::Skipped,
                    Some("Projection fixture does not execute startup dependencies".into()),
                )
                .unwrap();
        }
        tauri::async_runtime::block_on(
            owner.settle_startup_off_worker(startup.clone(), change.revision),
        )
        .unwrap();
        drop(owner);
        let committed = fixture.current(&id);
        assert_eq!(committed.kind, kind);
        assert_eq!(committed.status, ActionStatus::Completed);
        assert_eq!(
            committed.result_summary.as_ref().unwrap()["startupResult"],
            startup
        );
        let mut facts = envelope(&change, &committed);
        let initial = encoded_context(
            &facts,
            &prompts,
            "turn:initial",
            &long_definition,
            nested_marker,
        );
        let original = projections(&initial)[0]["original"].clone();
        assert!(
            original["sources"]
                .as_array()
                .unwrap()
                .iter()
                .any(|source| {
                    source["kind"] == "executionResult" && source["key"] == id.as_str()
                })
        );

        for turn in ["turn:initial", "turn:later"] {
            if turn == "turn:later" {
                let reread = fixture.current(&id);
                assert_eq!(reread, committed);
                facts = envelope(&change, &reread);
                facts.change.as_mut().unwrap().description = "后续事实：只核实当前差异。".into();
                facts.current_task = "核实后续事实".into();
            }
            let context = encoded_context(&facts, &prompts, turn, &long_definition, nested_marker);
            assert_eq!(context["task"]["objective"], facts.current_task);
            assert_eq!(
                context["change"]["description"],
                facts.change.as_ref().unwrap().description
            );
            let assembly = AgentContextAssembly::new(&facts).unwrap();
            for projection in projections(&context) {
                assert_eq!(projection["executionId"], id.as_str());
                assert_eq!(projection["kind"], json!(kind));
                assert_eq!(projection["status"], "completed");
                assert_eq!(projection["resultSummaryStatus"], "recorded");
                assert!(projection.get("resultSummary").is_none());
                assert_eq!(projection["original"], original);
                let readback = read_original(&assembly, &projection["original"]);
                assert_eq!(readback, serde_json::to_value(&committed).unwrap());
                assert_eq!(readback["resultSummary"]["startupResult"], startup);
            }
        }

        facts.semantic_documents.clear();
        let missing = encoded_context(
            &facts,
            &prompts,
            "turn:missing-source",
            &long_definition,
            nested_marker,
        );
        for projection in projections(&missing) {
            assert_eq!(projection["executionId"], id.as_str());
            assert_eq!(projection["status"], "completed");
            assert_eq!(projection["resultSummaryStatus"], "recorded");
            assert!(projection["original"].is_null());
            assert!(projection.get("resultSummary").is_none());
        }
        assert_eq!(fixture.current(&id), committed);
    }
}
