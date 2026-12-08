use super::*;
use crate::commands::{agent_turn_tools, session_context_materials};
use sdable_core::{
    authority::{AttemptId, ChangeRecord},
    authority_storage::AuthorityRepository,
};
use std::time::Instant;

const ADAPTER: &str = "stage-probe";

#[path = "stage_tools/live.rs"]
mod live;
#[path = "stage_tools/plan_schema.rs"]
mod plan_schema;
#[path = "stage_tools/ready_dirty.rs"]
mod ready_dirty;
#[path = "stage_tools/ready_handoff.rs"]
pub(super) mod ready_handoff;
#[path = "stage_tools/ready_retry.rs"]
mod ready_retry;
#[path = "stage_tools/revision_metadata.rs"]
mod revision_metadata;
#[path = "stage_tools/revision_schema.rs"]
mod revision_schema;
#[path = "stage_tools/split_tools.rs"]
mod split_tools;
#[path = "stage_tools/startup_admission.rs"]
mod startup_admission;

pub(super) fn run_revision_metadata(app: &tauri::AppHandle, root: &Path, node: &Path) {
    prepare_peer(app, root, node, None);
    revision_metadata::run(app, root);
}

pub(super) fn run_ready_retry(app: &tauri::AppHandle, root: &Path, node: &Path) {
    prepare_peer(app, root, node, None);
    ready_retry::run(app, root);
}

#[expect(
    clippy::disallowed_methods,
    reason = "The synchronous probe root awaits production preparation and settlement"
)]
fn prepare_peer(app: &tauri::AppHandle, root: &Path, node: &Path, prompts: Option<&Path>) {
    let script = root.join("stage-peer.mjs");
    fs::write(
        &script,
        r#"import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const nativeContextOnly=process.argv[2]==='--native-context';
const reviewPrompts=nativeContextOnly ? undefined : process.argv[2];
const managedPeer=Boolean(process.env.SDABLE_ACP_ENDPOINT);
const configOptions=[{id:'model',category:'model',type:'select',currentValue:'isolated-model',options:[{value:'isolated-model',name:'Isolated model'}]}];
if(managedPeer)
  configOptions.push({id:'mode',category:'mode',type:'select',currentValue:'read-only',options:[{value:'read-only',name:'Read only'}]});
createInterface({input:process.stdin}).on('line', async line => {
 const request=JSON.parse(line);
 if(request.id===undefined) return;
 let result={};
 if(request.method==='session/prompt') {
   if(reviewPrompts) {
     const supplement=request.params._meta?.['sdable.com/turn-supplement'];
     if (supplement?.version !== 1) throw new Error('Review prompt missing its Turn supplement');
     appendFileSync(reviewPrompts, JSON.stringify({sessionId:request.params.sessionId, supplementVersion:supplement.version})+'\n');
     return; // Hold the Review in flight until the isolated Host exits.
   }
   if(managedPeer) {
     const {sessionId,prompt}=request.params;
     const response=await fetch(process.env.SDABLE_ACP_ENDPOINT+'/turn-instructions',{
       method:'POST',
       headers:{authorization:'Bearer '+process.env.SDABLE_ACP_TOKEN},
       body:JSON.stringify({hook_event_name:'UserPromptSubmit',session_id:sessionId,
         prompt:prompt.filter(block=>block.type==='text').map(block=>block.text).join('')})
     });
     const instructions=await response.json();
     if(!response.ok || !instructions.hookSpecificOutput?.additionalContext)
       throw new Error('Child continuation did not receive its native Turn context');
   }
   result={stopReason:'end_turn'};
 }
 if(request.method==='initialize') result={protocolVersion:1,
  agentInfo:managedPeer ? {name:'@agentclientprotocol/codex-acp',version:'2.6.0'} : {name:'Stage probe',version:'fixture'},
  agentCapabilities:{loadSession:true}};
 if(request.method==='_codex/hooks/list') {
   const submit=JSON.parse(process.env.CODEX_CONFIG).hooks.UserPromptSubmit.at(-1).hooks[0];
   result={hooks:[{command:submit.command,enabled:true,trustStatus:'trusted'}]};
 }
 if(request.method==='session/new'||request.method==='session/load'||request.method==='session/resume')
   result={sessionId:'stage-discovery',configOptions};
 if(request.method==='session/set_config_option') {
   const choice=configOptions.find(option=>option.id===request.params.configId);
   if(!choice?.options.some(option=>option.value===request.params.value))
     throw new Error('Unexpected configuration selection in the controlled ACP peer');
   choice.currentValue=request.params.value;
   result={configOptions};
 }
 process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:request.id,result})+'\n');
});
"#,
    )
    .unwrap();
    let state = app.state::<RegistryState>();
    {
        let mut current = state.agent_configuration.lock().unwrap();
        let mut next = current.clone();
        next.custom_agents.push(agents::CustomAgentDefinition {
            id: ADAPTER.into(),
            name: "Stage probe".into(),
            program: node.to_owned(),
            args: std::iter::once(script.as_path())
                .chain(prompts)
                .chain(
                    (std::env::args_os().nth(1).as_deref()
                        == Some(std::ffi::OsStr::new("--split-tools")))
                    .then(|| Path::new("--native-context")),
                )
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
            env: Default::default(),
        });
        current.commit(next).unwrap();
    }
    let failures = Arc::new(Mutex::new(Vec::new()));
    let reports = Arc::clone(&failures);
    let owner = Arc::new(crate::control_plane::task_supervisor::TaskSupervisor::new(
        tauri::async_runtime::handle().inner().clone(),
        || {},
        move |error| reports.lock().unwrap().push(error),
    ));
    assert!(app.manage(Arc::clone(&owner)));
    tauri::async_runtime::block_on(async {
        crate::commands::agent_preparation::prepare(&state, ADAPTER.into())
            .await
            .map_err(|error| error.into_error())
            .unwrap();
        crate::commands::agent_model_discovery::refresh_agent_models(
            app.clone(),
            state.clone(),
            ADAPTER.into(),
        )
        .await
        .unwrap();
        assert!(
            owner
                .wait_settled(Instant::now() + Duration::from_secs(10), false)
                .await
                .unwrap()
        );
    });
    assert!(failures.lock().unwrap().is_empty());
}

fn open_session(state: &RegistryState, change: &ChangeRecord, command: &str) -> AgentSession {
    let mut current = state.sessions.lock(&change.project_id).unwrap();
    let mut next = current.clone();
    let session = next
        .open_change_session(
            &change.project_id,
            change.id.clone(),
            vec![],
            change.stage,
            change.attempt_id.clone(),
            ADAPTER.into(),
            command.into(),
        )
        .unwrap();
    current.persist(next).unwrap();
    session
}

fn start_turn(
    state: &RegistryState,
    session: &AgentSession,
    id: &str,
) -> agent_runtime::SessionTurnGuard {
    let (cancel, _) = mpsc::channel();
    let model = if session.adapter == "codex"
        && std::env::var("SDABLE_SESSION_FEATURES_LIVE").as_deref() == Ok("1")
    {
        std::env::var("SDABLE_SESSION_FEATURES_LIVE_MODEL")
            .expect("SDABLE_SESSION_FEATURES_LIVE_MODEL is required")
    } else {
        "isolated-model".into()
    };
    let turn = state
        .sessions
        .register_turn(
            id.into(),
            session.project_id.clone(),
            session.id.clone(),
            model,
            None,
            None,
            Some("requestApproval".into()),
            TurnId::from(id.to_owned()),
            format!("input:{id}"),
            format!("assistant:{id}"),
            cancel,
        )
        .unwrap();
    turn.mark_running().unwrap();
    turn
}

fn assemble(
    app: &tauri::AppHandle,
    session: &AgentSession,
    turn: &mut agent_runtime::SessionTurnGuard,
) -> (Option<Stage>, agent_turn_tools::TurnTools) {
    let state = app.state::<RegistryState>();
    let (_, context) =
        session_context_materials::agent_runtime_context(&state, session, OutputLocale::EnUs)
            .unwrap();
    let role = agent_runtime::capabilities::for_session(session);
    let turn_id = turn.turn_id().clone();
    let mut tools = agent_turn_tools::assemble(
        app,
        &state,
        session,
        &context,
        OutputLocale::EnUs,
        &turn_id,
        &role,
    )
    .unwrap();
    agent_turn_tools::bind_execution_admission(
        &mut tools.tools,
        &state.sessions,
        session,
        turn.turn_id(),
    );
    (context.current_stage, tools)
}

fn probe_invocation(session: &AgentSession, id: &str) -> agents::ToolInvocation {
    agents::ToolInvocation::from_bridge(session.id.as_str(), &json!({"invocationId": id}))
        .unwrap()
        .unwrap()
}

fn assert_catalog(session: &AgentSession, tools: &agent_turn_tools::TurnTools) {
    let catalog = tools
        .tools
        .iter()
        .find(|tool| tool.name.as_str() == agents::SdableTool::ListCapabilities.as_str())
        .unwrap();
    let result =
        agents::with_tool_invocation(Some(probe_invocation(session, "stage-catalog")), || {
            (catalog.handler)(json!({}))
        })
        .unwrap();
    assert!(!result.is_error);
    let entries = result.data.unwrap()["capabilities"]
        .as_array()
        .unwrap()
        .clone();
    let expected: std::collections::BTreeSet<_> = tools
        .tools
        .iter()
        .filter(|tool| tool.name.as_str() != agents::SdableTool::ListCapabilities.as_str())
        .map(|tool| tool.name.to_string())
        .collect();
    let actual: std::collections::BTreeSet<_> = entries
        .iter()
        .map(|entry| entry["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(entries.len(), actual.len());
    assert_eq!(actual, expected);
    for entry in &entries {
        let tool = tools
            .tools
            .iter()
            .find(|tool| tool.name.as_str() == entry["id"].as_str().unwrap())
            .unwrap();
        assert!(entry.get("inputSchema").is_none());
        assert_eq!(entry["annotations"], tool.effects.annotations());
    }
    let names: Vec<_> = tools
        .tools
        .iter()
        .filter(|tool| tool.name.as_str() != agents::SdableTool::ListCapabilities.as_str())
        .map(|tool| tool.name.to_string())
        .collect();
    for batch in names.chunks(16) {
        let detail = agents::with_tool_invocation(
            Some(probe_invocation(session, "stage-catalog-names")),
            || (catalog.handler)(json!({ "names": batch })),
        )
        .unwrap();
        assert!(!detail.is_error);
        let details = detail.data.unwrap()["capabilities"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(details.len(), batch.len());
        for entry in details {
            let tool = tools
                .tools
                .iter()
                .find(|tool| tool.name.as_str() == entry["id"].as_str().unwrap())
                .unwrap();
            assert_eq!(entry["inputSchema"], tool.input_schema);
            assert_eq!(entry["annotations"], tool.effects.annotations());
            if tool.name.as_str() == agents::SdableTool::ReportBlocker.as_str() {
                let description = entry["description"].as_str().unwrap();
                let (_, example) = description.split_once("Example report (JSON):\n").unwrap();
                let report: Value = serde_json::from_str(example).unwrap();
                let blockers: Vec<sdable_core::work_round::HumanBlockerInput> =
                    serde_json::from_value(report["blockers"].clone()).unwrap();
                sdable_core::work_round::HumanBlockerInput::validate_submission(&blockers).unwrap();

                let fields = &entry["inputSchema"]["properties"]["blockers"]["items"]["properties"];
                let action_guidance = fields["humanAction"]["description"].as_str().unwrap();
                assert!(action_guidance.contains("own Markdown bullet line"));
                assert!(action_guidance.contains("what happens"));
                assert!(action_guidance.contains("own words"));
                let [blocker] = blockers.as_slice() else {
                    panic!("Expected one example blocker");
                };
                assert!(blocker.explanation.contains("\n\n"));
                let choices: Vec<_> = blocker
                    .human_action
                    .lines()
                    .filter(|line| line.starts_with("- "))
                    .collect();
                assert_eq!(choices.len(), 2);
                assert!(choices[0].contains("wait for your confirmation"));
                assert!(choices[1].contains("stays in place"));
                assert!(blocker.human_action.contains("reply in your own words"));
            }
        }
    }
}

fn open_global(
    state: &RegistryState,
    project: &ProjectId,
    space: sdable_core::session::SessionSpace,
    command: &str,
) -> AgentSession {
    let mut current = state.sessions.lock(project).unwrap();
    let mut next = current.clone();
    let session = next
        .open_global_session(project, space, ADAPTER.into(), command.into())
        .unwrap();
    current.persist(next).unwrap();
    session
}

fn submit_bound_plan(
    fixture: &Fixture,
    session: &AgentSession,
    tools: &agent_turn_tools::TurnTools,
    invocation: &str,
) -> Value {
    let tool = tools
        .tools
        .iter()
        .find(|tool| tool.name.as_str() == agents::SdableTool::CreateDefinitionPlan.as_str())
        .expect("managed chat session publishes independent plan submission");
    let review = plan();
    sdable_core::session::DefinitionPlanRepository::open(&fixture.database, &fixture.project.id)
        .unwrap()
        .publish_project_submission(
            sdable_core::session::ProjectPlanSubmission {
                request_id: invocation,
                target: None,
                review: &review,
                material_commit: "commit:bound-plan",
                source_ref: "refs/heads/main",
                source_session: Some(session.id.as_str()),
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    let review = serde_json::to_value(review).unwrap();
    let outcome = agents::with_tool_invocation(Some(probe_invocation(session, invocation)), || {
        (tool.handler)(json!({"review": review}))
    })
    .unwrap();
    assert!(!outcome.is_error, "{}", outcome.message);
    outcome.data.unwrap_or(Value::Null)
}

fn assert_plan_receipt(receipt: &Value) {
    for field in ["planId", "versionId", "fingerprint"] {
        assert!(
            receipt[field]
                .as_str()
                .is_some_and(|value| !value.is_empty()),
            "missing {field}: {receipt}"
        );
    }
    assert!(
        receipt["sequence"].as_i64().is_some_and(|value| value >= 1),
        "missing sequence: {receipt}"
    );
}

fn readback(fixture: &Fixture, change: &ChangeId, session: &AgentSession) -> Value {
    let project = &fixture.project.id;
    let authority = AuthorityRepository::open_project(&fixture.database, project).unwrap();
    let change = authority.change(project, change).unwrap();
    let sessions = SessionStore::read_project_snapshot(&fixture.database, project).unwrap();
    let database = rusqlite::Connection::open(&fixture.database).unwrap();
    let receipts: i64 = database
        .query_row(
            "SELECT count(*) FROM authority_command_receipts",
            [],
            |row| row.get(0),
        )
        .unwrap();
    json!({
        "change": change,
        "authorityReceiptCount": receipts,
        "plans": sdable_core::session::DefinitionPlanRepository::open(&fixture.database, project).unwrap().linked_project_plans(session.id.as_str()).unwrap().iter().map(|entry| &entry.version.plan_id).collect::<Vec<_>>(),
        "sessions": sessions,
    })
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    let state = app.state::<RegistryState>();
    if std::env::args_os().any(|arg| arg == "--revision-fixed-schema") {
        revision_schema::run(app, &state, root, node);
        return;
    }
    if std::env::args_os().any(|arg| arg == "--plan-schema") {
        let fixture = Fixture::new(&state, root);
        plan_schema::run(app, &state, &fixture, node);
        return;
    }
    prepare_peer(app, root, node, None);
    let fixture = Fixture::new(&state, root);
    let blocker_guidance_only =
        std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--blocker-guidance"));
    let split_tools_only =
        std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--split-tools"));
    let bound_plan_only = std::env::args_os().any(|arg| arg == "--bound-plan-only");
    if !blocker_guidance_only && !split_tools_only && !bound_plan_only {
        startup_admission::run(app, &fixture);
    }
    for (space, tag, present, absent) in [
        (
            sdable_core::session::SessionSpace::Changes,
            "changes",
            agents::SdableTool::CreateDefinitionPlan,
            agents::SdableTool::ReadAgentSettings,
        ),
        (
            sdable_core::session::SessionSpace::Settings,
            "settings",
            agents::SdableTool::ReadAgentSettings,
            agents::SdableTool::CreateChange,
        ),
    ] {
        let session = open_global(&state, &fixture.project.id, space, tag);
        let mut turn = start_turn(&state, &session, &format!("stage:{tag}-turn"));
        let (stage, tools) = assemble(app, &session, &mut turn);
        assert_eq!(stage, None);
        assert!(
            tools
                .tools
                .iter()
                .any(|tool| tool.name.as_str() == present.as_str())
        );
        assert!(
            !tools
                .tools
                .iter()
                .any(|tool| tool.name.as_str() == absent.as_str())
        );
        if tag == "settings" {
            assert!(
                tools
                    .tools
                    .iter()
                    .any(|tool| tool.name.as_str()
                        == agents::SdableTool::CreateDefinitionPlan.as_str()),
                "managed chat Settings sessions may submit independent plans"
            );
        }
        assert_catalog(&session, &tools);
        drop(tools);
        drop(turn);
    }
    let draft = state
        .change
        .authority
        .write_owned(&fixture.project.id, |authority| {
            authority
                .create_change(
                    &fixture.project.id,
                    CommandId::from("stage:create".to_owned()),
                    CreateChangeInput {
                        title: "Stage tool admission".into(),
                        description: plan().description,
                        destination_ref: Some("main".into()),
                        ..Default::default()
                    },
                )
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(draft.stage, Stage::Draft);
    let old_session = open_session(&state, &draft, "stage:draft-session");
    let mut old_turn = start_turn(&state, &old_session, "stage:draft-turn");
    let (draft_stage, draft_tools) = assemble(app, &old_session, &mut old_turn);
    assert_eq!(draft_stage, Some(Stage::Draft));
    assert_catalog(&old_session, &draft_tools);
    assert!(
        draft_tools.tools.iter().any(
            |tool| tool.name.as_str() == agents::SdableTool::ProposeDefinitionRevision.as_str()
        )
    );
    let draft_names: Vec<_> = draft_tools
        .tools
        .iter()
        .map(|tool| tool.name.to_string())
        .collect();
    assert!(
        draft_names
            .iter()
            .any(|name| name == agents::SdableTool::ListCapabilities.as_str())
    );
    assert!(
        draft_names
            .iter()
            .any(|name| name == agents::SdableTool::ReadContext.as_str())
    );

    let running = state
        .change
        .authority
        .write_owned(&fixture.project.id, |authority| {
            let confirmed = authority
                .change(&fixture.project.id, &draft.id)
                .map_err(sdable_core::error::ErrorInput::from)?;
            assert_eq!(confirmed.stage, Stage::Draft);
            authority
                .begin_running_with_basis(
                    &fixture.project.id,
                    &confirmed.id,
                    CommandId::from("stage:confirmed-run".to_owned()),
                    confirmed.revision,
                    AttemptId::from("attempt:stage-admission".to_owned()),
                    confirmed.workspace.id.clone().unwrap(),
                    "main".into(),
                    fixture.commit.clone(),
                    "contract-only".into(),
                    vec![],
                )
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(running.stage, Stage::Running);
    assert!(running.frozen_definition.is_some());
    let workspace = state
        .git
        .execute_sync(|git| {
            git.ensure_workspace_at_commit(
                &fixture.project.source_path,
                running.workspace.id.as_ref().unwrap().as_str(),
                &fixture.commit,
                None,
            )
            .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap()
        .path
        .canonicalize()
        .unwrap();
    let new_session = open_session(&state, &running, "stage:running-session");
    let mut new_turn = start_turn(&state, &new_session, "stage:running-turn");
    let (running_stage, running_tools) = assemble(app, &new_session, &mut new_turn);
    assert_eq!(running_stage, Some(Stage::Running));
    assert_catalog(&new_session, &running_tools);
    assert!(running_tools.tools.iter().any(|tool| {
        tool.name.as_str() == agents::SdableTool::ProposeDefinitionRevision.as_str()
    }));
    let running_names: Vec<_> = running_tools
        .tools
        .iter()
        .map(|tool| tool.name.to_string())
        .collect();
    assert!(
        running_names
            .iter()
            .any(|name| name == agents::SdableTool::ListCapabilities.as_str())
    );
    assert!(
        running_names
            .iter()
            .any(|name| name == agents::SdableTool::ReadReadyReceipt.as_str())
    );
    assert!(
        running_names
            .iter()
            .any(|name| name == agents::SdableTool::SubmitReadyRequest.as_str())
    );
    assert!(
        running_names
            .iter()
            .any(|name| name == agents::SdableTool::ReportBlocker.as_str())
    );
    if blocker_guidance_only {
        print_record("blocker_guidance", json!({ "exampleValidated": true }));
        return;
    }
    let parent = {
        let mut current = state.sessions.lock(&running.project_id).unwrap();
        let mut next = current.clone();
        let parent = next
            .open_change_session(
                &running.project_id,
                running.id.clone(),
                vec![],
                Stage::Running,
                running.attempt_id.clone(),
                "codex".into(),
                "stage:managed-parent".into(),
            )
            .unwrap();
        current.persist(next).unwrap();
        parent
    };
    let mut parent_turn = start_turn(&state, &parent, "stage:managed-parent-turn");
    parent_turn.bind_workspace(&workspace).unwrap();
    let (parent_stage, parent_tools) = assemble(app, &parent, &mut parent_turn);
    assert_eq!(parent_stage, Some(Stage::Running));
    assert_catalog(&parent, &parent_tools);
    assert!(
        parent_tools
            .tools
            .iter()
            .any(|tool| tool.name.as_str() == agents::SdableTool::CreateSubagent.as_str())
    );
    let child = {
        let mut current = state.sessions.lock_session(&parent.id).unwrap();
        let mut next = current.clone();
        let model = if std::env::var("SDABLE_SESSION_FEATURES_LIVE").as_deref() == Ok("1") {
            std::env::var("SDABLE_SESSION_FEATURES_LIVE_MODEL")
                .expect("SDABLE_SESSION_FEATURES_LIVE_MODEL is required")
        } else {
            "isolated-model".into()
        };
        let child = next
            .admit_delegated_session(
                &parent.id,
                parent_turn.turn_id(),
                "stage-child",
                "Observe tool admission",
                "codex",
                &model,
                None,
                None,
            )
            .unwrap()
            .session;
        let child = next
            .bind_delegated_workspace(&child.id, workspace.to_string_lossy().into_owned())
            .unwrap();
        current.persist(next).unwrap();
        child
    };
    let child_turn_id = sdable_core::session::initial_delegated_turn_id(&child.id);
    let mut child_turn = start_turn(&state, &child, child_turn_id.as_str());
    child_turn.bind_workspace(&workspace).unwrap();
    let (child_stage, child_tools) = assemble(app, &child, &mut child_turn);
    assert_eq!(child_stage, Some(Stage::Running));
    assert_catalog(&child, &child_tools);
    assert!(
        child_tools
            .tools
            .iter()
            .any(|tool| tool.name.as_str() == agents::SdableTool::MessageParent.as_str())
    );
    assert!(
        !child_tools
            .tools
            .iter()
            .any(|tool| tool.name.as_str() == agents::SdableTool::CreateSubagent.as_str())
    );
    assert!(
        !child_tools
            .tools
            .iter()
            .any(|tool| tool.name.as_str() == agents::SdableTool::SubmitReadyRequest.as_str()),
        "a delegated worker must not receive the Ready submission entry"
    );
    let before_change = readback(&fixture, &running.id, &parent);
    let parent_plan = submit_bound_plan(&fixture, &parent, &parent_tools, "stage-parent-plan");
    assert_plan_receipt(&parent_plan);
    let parent_plan_id = parent_plan["planId"].as_str().unwrap().to_owned();
    let after_parent = readback(&fixture, &running.id, &parent);
    assert_eq!(
        before_change["change"], after_parent["change"],
        "an independent plan submission must not change Change A"
    );
    assert!(
        after_parent["plans"]
            .as_array()
            .unwrap()
            .iter()
            .any(|plan| plan.as_str() == Some(parent_plan_id.as_str())),
        "the root plan must be registered against its source Session"
    );
    let child_plan = submit_bound_plan(&fixture, &child, &child_tools, "stage-child-plan");
    assert_plan_receipt(&child_plan);
    let child_plan_id = child_plan["planId"].as_str().unwrap().to_owned();
    assert_ne!(child_plan_id, parent_plan_id);
    let after_child = readback(&fixture, &running.id, &child);
    assert_eq!(
        before_change["change"], after_child["change"],
        "a delegated plan submission must not change Change A"
    );
    assert!(
        after_child["plans"]
            .as_array()
            .unwrap()
            .iter()
            .any(|plan| plan.as_str() == Some(child_plan_id.as_str())),
        "the delegated plan must be registered against its source Session"
    );
    print_record(
        "bound-session-plans",
        json!({
            "parentPlan": parent_plan_id,
            "parentVersion": parent_plan["versionId"],
            "parentFingerprint": parent_plan["fingerprint"],
            "childPlan": child_plan_id,
            "childVersion": child_plan["versionId"],
            "changeUnchanged": true,
            "sourceSessionLinked": true,
            "delegated": true
        }),
    );
    if bound_plan_only {
        return;
    }
    let ready = child_tools
        .tools
        .iter()
        .find(|tool| tool.name.as_str() == agents::SdableTool::ReadReadyReceipt.as_str())
        .unwrap();
    assert_eq!(ready.input_schema["required"], json!(["requestKey"]));
    assert!(ready.input_schema["properties"].get("operation").is_none());
    let before_child = readback(&fixture, &draft.id, &child);
    let rejected =
        agents::with_tool_invocation(Some(probe_invocation(&child, "stage-child-ready")), || {
            (ready.handler)(
                json!({"requestKey":"stage-child-forbidden","commitMessage":"fix: forbidden"}),
            )
        })
        .unwrap();
    assert!(rejected.is_error);
    assert!(
        rejected
            .message
            .contains("Ready status does not accept commitMessage")
    );
    assert_eq!(before_child, readback(&fixture, &draft.id, &child));
    if std::env::var("SDABLE_SESSION_FEATURES_LIVE").as_deref() == Ok("1") {
        live::run(
            &state,
            node,
            &workspace,
            &parent,
            &parent_tools,
            &child,
            &child_tools,
        );
    }
    print_record(
        "delegated_tool_surface",
        json!({"session":child.id,"tools":child_tools.tools.iter().map(|tool| tool.name.to_string()).collect::<Vec<_>>(),"submitRejected":rejected.is_error,"limits":"Controlled ACP; no live Provider or MCP wire"}),
    );
    print_record(
        "core_stage_tool_surfaces",
        json!({"draftStage":draft_stage,"runningStage":running_stage,
            "draftSession":old_session.id,"runningSession":new_session.id,
            "draftTools":draft_names,"runningTools":running_names}),
    );

    if split_tools_only {
        split_tools::run(
            app,
            &fixture,
            &state,
            &running,
            &workspace,
            &new_session,
            &running_tools,
            &parent,
            parent_turn.turn_id(),
            &parent_tools,
            &child,
            child_turn.turn_id(),
        );
        drop(running_tools);
        drop(child_tools);
        drop(parent_tools);
        drop(draft_tools);
        old_turn.mark_terminal_persisted_for_test();
        new_turn.mark_terminal_persisted_for_test();
        parent_turn.mark_terminal_persisted_for_test();
        child_turn.mark_terminal_persisted_for_test();
        drop(old_turn);
        drop(new_turn);
        drop(parent_turn);
        drop(child_turn);
        return;
    }
    drop(running_tools);
    drop(child_tools);
    drop(child_turn);
    drop(parent_tools);
    drop(parent_turn);
    drop(draft_tools);
    drop(new_turn);
    ready_dirty::run(app, root);
    drop(old_turn);
    state
        .sessions
        .close_agent_connections(Duration::from_secs(5))
        .unwrap();
    drop(crate::project_data::retire_fixture_data(&state, &fixture.project.id).unwrap());
}
