use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::{SessionSpace, SessionSubject};

#[path = "split_tools/child_interaction.rs"]
mod child_interaction;
#[path = "split_tools/continuation.rs"]
mod continuation;

const MIXED_TOOL_NAMES: &[&str] = &[
    "sdable_manage_agents",
    "sdable_manage_principles",
    "sdable_manage_guide",
    "sdable_preview_runtime",
    "sdable_preview_session",
    "sdable_request_ready",
];

fn tool<'a>(tools: &'a [agents::DynamicTool], name: &str) -> &'a agents::DynamicTool {
    tools
        .iter()
        .find(|tool| tool.name.as_str() == name)
        .unwrap_or_else(|| panic!("missing split tool {name}"))
}

fn invoke(
    tools: &[agents::DynamicTool],
    session: &AgentSession,
    name: &str,
    arguments: Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let tool = tool(tools, name);
    agents::with_tool_invocation(
        Some(probe_invocation(session, &format!("split:{name}"))),
        || (tool.handler)(arguments),
    )
}

fn assert_present(tools: &[agents::DynamicTool], expected: &[&str]) {
    let names: std::collections::BTreeSet<_> = tools
        .iter()
        .map(|tool| tool.name.as_str().to_owned())
        .collect();
    for name in expected {
        assert!(names.contains(*name), "missing split tool {name}");
    }
    for old in MIXED_TOOL_NAMES {
        assert!(
            !names.contains(*old),
            "mixed entry {old} is still published"
        );
    }
}

fn assert_read_only(tools: &[agents::DynamicTool], names: &[&str]) {
    for name in names {
        let annotations = tool(tools, name).effects.annotations();
        assert_eq!(
            annotations["readOnlyHint"], true,
            "{name} must publish readOnlyHint=true"
        );
        assert_eq!(
            annotations["destructiveHint"], false,
            "{name} must publish destructiveHint=false"
        );
    }
}

fn rejected(result: Result<agents::ToolOutcome, ErrorInput>) -> String {
    match result {
        Err(error) => {
            assert!(
                error.is_rejection(),
                "expected a tool rejection, got {error:?}"
            );
            format!("{error:?}")
        }
        Ok(outcome) => {
            assert!(
                outcome.is_error,
                "expected a tool rejection, got success: {outcome:?}"
            );
            outcome.message
        }
    }
}

fn principles(app: &tauri::AppHandle, fixture: &Fixture, state: &RegistryState) {
    let session = open_global(
        state,
        &fixture.project.id,
        SessionSpace::Principles,
        "split:principles",
    );
    let mut turn = start_turn(state, &session, "split:principles-turn");
    let (_, assembled) = assemble(app, &session, &mut turn);
    assert_catalog(&session, &assembled);
    let tools = &assembled.tools;
    assert_present(
        tools,
        &[
            "sdable_create_principle",
            "sdable_read_principles",
            "sdable_update_principle",
            "sdable_delete_principle",
        ],
    );
    assert_read_only(tools, &["sdable_read_principles"]);

    let read = tool(tools, "sdable_read_principles");
    assert_eq!(
        read.input_schema["properties"],
        json!({}),
        "Principle read accepts no action parameters"
    );
    rejected(invoke(
        tools,
        &session,
        "sdable_read_principles",
        json!({"action":"update"}),
    ));

    let created = invoke(
        tools,
        &session,
        "sdable_create_principle",
        json!({"title":"Split probe principle","content":"Observe the split read and write paths."}),
    )
    .unwrap();
    let created = created.data.expect("created Principle");
    let key = created["key"].as_str().expect("Principle key").to_owned();
    let revision = created["revision"].as_u64().expect("Principle revision");
    let read = invoke(tools, &session, "sdable_read_principles", json!({})).unwrap();
    let records = read.data.expect("Principle read");
    let record = records
        .as_array()
        .and_then(|records| records.iter().find(|record| record["key"] == key.as_str()))
        .expect("created Principle is readable");
    assert_eq!(record["revision"], revision);

    let stale = rejected(invoke(
        tools,
        &session,
        "sdable_update_principle",
        json!({
            "key": key,
            "expectedRevision": revision + 1,
            "title": "Split probe principle",
            "content": "Stale revision must conflict."
        }),
    ));
    let _ = stale;
    let refreshed = invoke(tools, &session, "sdable_read_principles", json!({})).unwrap();
    let current = refreshed.data.expect("Principle re-read");
    let current = current
        .as_array()
        .and_then(|records| records.iter().find(|record| record["key"] == key.as_str()))
        .and_then(|record| record["revision"].as_u64())
        .expect("current Principle revision");
    invoke(
        tools,
        &session,
        "sdable_update_principle",
        json!({
            "key": key,
            "expectedRevision": current,
            "title": "Split probe principle",
            "content": "Updated after re-reading the current revision."
        }),
    )
    .unwrap();

    let subject = {
        let mut current = state.sessions.lock(&fixture.project.id).unwrap();
        let mut next = current.clone();
        let subject = next
            .open_subject_session(
                &fixture.project.id,
                SessionSpace::Principles,
                SessionSubject::Principle { key: key.clone() },
                ADAPTER.into(),
                "split:principles-subject".into(),
            )
            .unwrap();
        current.persist(next).unwrap();
        subject
    };
    let mut subject_turn = start_turn(state, &subject, "split:principles-subject-turn");
    let (_, subject_assembled) = assemble(app, &subject, &mut subject_turn);
    let subject_tools = &subject_assembled.tools;
    let scope = rejected(invoke(
        subject_tools,
        &subject,
        "sdable_update_principle",
        json!({
            "key":"another-principle",
            "expectedRevision":1,
            "title":"Another",
            "content":"A subject session cannot change another Principle."
        }),
    ));
    let _ = scope;

    print_record(
        "split_principles",
        json!({
            "session":session.id,
            "key":key,
            "readOnly":true,
            "schemaRejected":true,
            "staleRevisionRejected":true,
            "subjectScopeRejected":true,
        }),
    );
    drop(subject_assembled);
    subject_turn.mark_terminal_persisted_for_test();
    drop(subject_turn);
    drop(assembled);
    turn.mark_terminal_persisted_for_test();
    drop(turn);
}

fn guides(app: &tauri::AppHandle, fixture: &Fixture, state: &RegistryState) {
    let session = open_global(
        state,
        &fixture.project.id,
        SessionSpace::Guide,
        "split:guides",
    );
    let mut turn = start_turn(state, &session, "split:guides-turn");
    let (_, assembled) = assemble(app, &session, &mut turn);
    assert_catalog(&session, &assembled);
    let tools = &assembled.tools;
    assert_present(
        tools,
        &[
            "sdable_read_guides",
            "sdable_create_guide",
            "sdable_update_guide",
            "sdable_delete_guide",
        ],
    );
    assert_read_only(tools, &["sdable_read_guides"]);
    rejected(invoke(
        tools,
        &session,
        "sdable_read_guides",
        json!({"mode":"create"}),
    ));

    let created = invoke(
        tools,
        &session,
        "sdable_create_guide",
        json!({"title":"Split probe Guide","body":"Open the settings page and confirm the marker."}),
    )
    .unwrap();
    let created = created.data.expect("created Guide");
    let id = created["id"].as_str().expect("Guide id").to_owned();
    let revision = created["revision"].as_u64().expect("Guide revision");
    let stale = rejected(invoke(
        tools,
        &session,
        "sdable_update_guide",
        json!({
            "id": id,
            "expectedRevision": revision + 1,
            "title":"Split probe Guide",
            "body":"Stale revision must conflict."
        }),
    ));
    let _ = stale;
    let refreshed = invoke(tools, &session, "sdable_read_guides", json!({})).unwrap();
    let current = refreshed
        .data
        .as_ref()
        .and_then(|records| records.as_array())
        .and_then(|records| {
            records
                .iter()
                .filter(|record| record["id"] == id.as_str())
                .max_by_key(|record| record["revision"].as_u64())
        })
        .and_then(|record| record["revision"].as_u64())
        .expect("current Guide revision");
    invoke(
        tools,
        &session,
        "sdable_update_guide",
        json!({
            "id": id,
            "expectedRevision": current,
            "title":"Split probe Guide",
            "body":"Updated after re-reading the current revision."
        }),
    )
    .unwrap();

    print_record(
        "split_guides",
        json!({
            "session":session.id,
            "id":id,
            "readOnly":true,
            "readRejectedParameters":true,
            "staleRevisionRejected":true,
        }),
    );
    drop(assembled);
    turn.mark_terminal_persisted_for_test();
    drop(turn);
}

fn preview(
    state: &RegistryState,
    running_session: &AgentSession,
    running_tools: &agent_turn_tools::TurnTools,
) {
    let tools = &running_tools.tools;
    assert_present(
        tools,
        &[
            "sdable_read_preview_runtime",
            "sdable_start_preview_runtime",
            "sdable_stop_preview_runtime",
            "sdable_read_preview_services",
            "sdable_connect_preview",
            "sdable_disconnect_preview",
        ],
    );
    assert_read_only(
        tools,
        &[
            "sdable_read_preview_runtime",
            "sdable_read_preview_services",
        ],
    );
    let runtime_read = tool(tools, "sdable_read_preview_runtime");
    assert_eq!(
        runtime_read.input_schema["properties"]
            .as_object()
            .unwrap()
            .len(),
        1,
        "Preview runtime read only accepts executionId"
    );
    rejected(invoke(
        tools,
        running_session,
        "sdable_read_preview_runtime",
        json!({"action":"start"}),
    ));

    let project = &running_session.project_id;
    let before = state.runtime.snapshot(project).unwrap();
    let status = invoke(
        tools,
        running_session,
        "sdable_read_preview_runtime",
        json!({}),
    )
    .unwrap();
    let services = invoke(
        tools,
        running_session,
        "sdable_read_preview_services",
        json!({}),
    )
    .unwrap();
    let after = state.runtime.snapshot(project).unwrap();
    assert_eq!(
        serde_json::to_value(&before).unwrap(),
        serde_json::to_value(&after).unwrap(),
        "reading Preview status or services must not change runtime state"
    );
    assert!(
        status
            .data
            .as_ref()
            .and_then(|data| data["execution"].as_object())
            .is_none(),
        "reading Preview status must not start an execution"
    );
    let previews = services
        .data
        .as_ref()
        .and_then(|data| data["previews"].as_array())
        .cloned()
        .unwrap_or_default();
    assert!(
        previews.iter().all(|preview| preview["selected"] == false),
        "reading Preview services must not occupy a control connection"
    );
    print_record(
        "split_preview_reads",
        json!({
            "session":running_session.id,
            "runtimeReadOnly":true,
            "servicesReadOnly":true,
            "previews":previews.len(),
            "runtimeStateUnchanged":true,
            "executionStarted":false,
            "connectionSelected":false,
        }),
    );
}

fn ready(
    fixture: &Fixture,
    running_session: &AgentSession,
    running_tools: &agent_turn_tools::TurnTools,
    change: &ChangeId,
) {
    let tools = &running_tools.tools;
    let submit = tool(tools, "sdable_submit_ready_request");
    let read = tool(tools, "sdable_read_ready_receipt");
    assert_eq!(submit.input_schema["additionalProperties"], false);
    assert!(submit.input_schema["properties"].get("operation").is_none());
    assert!(
        submit.input_schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("requestKey"))
    );
    assert!(!submit.description.contains("operation"));
    assert!(!submit.description.contains("Submit or query"));
    assert!(submit.description.contains("sdable_read_ready_receipt"));
    assert_eq!(read.input_schema["additionalProperties"], false);
    assert!(read.input_schema["properties"].get("operation").is_none());
    assert!(
        read.input_schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("requestKey"))
    );
    assert!(
        read.input_schema["properties"]
            .get("objectiveExecutionId")
            .is_some()
    );
    assert_read_only(tools, &["sdable_read_ready_receipt"]);

    let before = readback(fixture, change, running_session);
    let submit_rejected = rejected(invoke(
        tools,
        running_session,
        "sdable_submit_ready_request",
        json!({
            "requestKey":"split:unexpected-operation",
            "operation":"status",
            "commitMessage":"test: reject an unsplit Ready call",
            "workReport":{
                "authorSummary":"Reject a stale mixed Ready input.",
                "verification":"Production tool schema and handler.",
                "unresolvedGaps":"None."
            }
        }),
    ));
    let _ = submit_rejected;
    let read_rejected = rejected(invoke(
        tools,
        running_session,
        "sdable_read_ready_receipt",
        json!({
            "requestKey":"split:read",
            "commitMessage":"test: this is not a read input"
        }),
    ));
    let _ = read_rejected;
    assert_eq!(before, readback(fixture, change, running_session));
    print_record(
        "split_ready_tools",
        json!({
            "submitHasOperation":false,
            "readHasObjectiveExecutionId":true,
            "submitRejectedExtraOperation":true,
            "readRejectedSubmitFields":true,
            "readOnly":true,
            "materialUnchanged":true,
        }),
    );
}

fn subagent_reads(
    state: &RegistryState,
    parent: &AgentSession,
    parent_tools: &agent_turn_tools::TurnTools,
    child: &AgentSession,
) {
    let before = state
        .sessions
        .read_family(&parent.id)
        .unwrap()
        .turns_for_session(&child.id);
    let listed = invoke(
        &parent_tools.tools,
        parent,
        "sdable_list_subagents",
        json!({}),
    )
    .unwrap();
    assert!(!listed.is_error);
    let detail = invoke(
        &parent_tools.tools,
        parent,
        "sdable_list_subagents",
        json!({"sessionId": child.id}),
    )
    .unwrap();
    assert!(!detail.is_error);
    let after = state
        .sessions
        .read_family(&parent.id)
        .unwrap()
        .turns_for_session(&child.id);
    assert_eq!(
        before, after,
        "listing or reading a subagent must not create a Turn or consume input"
    );
    print_record(
        "split_subagent_reads",
        json!({
            "parentSession":parent.id,
            "childSession":child.id,
            "listRead":true,
            "detailRead":true,
            "turnCreated":false,
        }),
    );
}

fn context_read(
    state: &RegistryState,
    parent: &AgentSession,
    parent_turn: &TurnId,
    parent_tools: &agent_turn_tools::TurnTools,
    child: &AgentSession,
    child_turn: &TurnId,
) {
    state
        .sessions
        .with_family_owned(&parent.id, |store| {
            let mut next = store.clone();
            next.record_delegated_message(
                &child.id,
                child_turn,
                &parent.id,
                "split:context-message",
                "Delivered only when the parent Turn input is admitted.",
            )
            .map_err(ErrorInput::source)?;
            store.persist(next)
        })
        .unwrap();
    let index = invoke(
        parent_tools.tools.as_slice(),
        parent,
        "sdable_read_context",
        json!({"ref":"index"}),
    )
    .unwrap();
    assert!(!index.is_error);
    let index = index.data.expect("context index");
    let reread = invoke(
        parent_tools.tools.as_slice(),
        parent,
        "sdable_read_context",
        json!({"ref":"index"}),
    )
    .unwrap();
    assert!(!reread.is_error);
    assert_eq!(
        reread.data.as_ref().unwrap()["version"],
        index["version"],
        "a repeated read must return the same catalog version"
    );
    {
        let store = state.sessions.read_family(&parent.id).unwrap();
        let pending = store
            .pending_delegated_messages_for_turn(&parent.id, parent_turn)
            .into_iter()
            .find(|message| message.fact_id.contains("split:context-message"))
            .expect("context read keeps the pending message");
        assert!(pending.claimed_by_turn_id.is_none());
        assert!(pending.content.is_some());
    }
    let mut requests = Vec::new();
    if let Some(item) = index["items"].as_array().and_then(|items| items.first()) {
        requests.push(json!({
            "ref":item["ref"],
            "version":item["version"],
        }));
    }
    requests.push(json!({"ref":"material:missing","version":"missing"}));
    let batch = invoke(
        &parent_tools.tools,
        parent,
        "sdable_read_context_batch",
        json!({"operation":"materials","requests":requests}),
    )
    .unwrap_or_else(|error| panic!("batch context tool failed: {error:?}"));
    let items = batch
        .data
        .as_ref()
        .and_then(|data| data["items"].as_array())
        .cloned()
        .unwrap_or_else(|| panic!("batch items missing: {batch:?}; index: {index:?}"));
    assert!(
        items.iter().any(|item| item["status"] == "error"),
        "an unavailable batch item must be reported"
    );
    if items.len() > 1 {
        assert!(
            items.iter().any(|item| item["status"] == "ok"),
            "other batch items must still succeed"
        );
    }
    {
        let store = state.sessions.read_family(&parent.id).unwrap();
        let pending = store
            .pending_delegated_messages_for_turn(&parent.id, parent_turn)
            .into_iter()
            .find(|message| message.fact_id.contains("split:context-message"))
            .expect("batch read keeps the pending message");
        assert!(pending.claimed_by_turn_id.is_none());
        assert!(pending.content.is_some());
    }
    let cross_session =
        agents::with_tool_invocation(Some(probe_invocation(child, "split:cross-session")), || {
            (tool(&parent_tools.tools, "sdable_read_context").handler)(json!({"ref":"index"}))
        });
    rejected(cross_session);
    print_record(
        "split_context_reads",
        json!({
            "session":parent.id,
            "indexRead":true,
            "reRead":true,
            "batchPartialFailure":true,
            "deliveryClaimed":false,
            "contentRetained":true,
            "crossSessionRejected":true,
        }),
    );
}

pub(super) fn run(
    app: &tauri::AppHandle,
    fixture: &Fixture,
    state: &RegistryState,
    running: &ChangeRecord,
    workspace: &Path,
    running_session: &AgentSession,
    running_tools: &agent_turn_tools::TurnTools,
    parent: &AgentSession,
    parent_turn: &TurnId,
    parent_tools: &agent_turn_tools::TurnTools,
    child: &AgentSession,
    child_turn: &TurnId,
) {
    principles(app, fixture, state);
    guides(app, fixture, state);
    preview(state, running_session, running_tools);
    ready(fixture, running_session, running_tools, &running.id);
    subagent_reads(state, parent, parent_tools, child);
    context_read(state, parent, parent_turn, parent_tools, child, child_turn);
    child_interaction::prepare_managed_peer(state);
    continuation::run(app, state, running, workspace);
    child_interaction::observe(app, state, running, workspace);
}
