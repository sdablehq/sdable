use super::*;
use crate::agent_runtime::capabilities::{InteractionPayload, UrlArgs};
use crate::commands::agent_interaction;
use sdable_core::session::{AgentTrigger, AgentTurnStatus, initial_delegated_turn_id};
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt;

pub(super) fn prepare_managed_peer(state: &RegistryState) {
    let target = state.agent_connector_root.join("codex");
    fs::create_dir_all(&target).unwrap();
    let entry = "stage-peer.mjs";
    let executable = target.join("stage-codex");
    fs::write(
        &executable,
        "#!/bin/sh\ncase \"$*\" in\n  '--version') echo 'codex-cli 0.158.0';;\n  *'features list') printf 'multi_agent false\\nmulti_agent_v2 false\\n';;\n  *) exit 1;;\nesac\n",
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    let source = {
        let mut owner = state.agent_configuration.lock().unwrap();
        let mut next = owner.clone();
        let peer = next
            .custom_agents
            .iter()
            .find(|agent| agent.id == ADAPTER)
            .unwrap();
        let source = fs::read(&peer.args[0]).unwrap();
        next.runtime_selections
            .insert("codex".into(), "codex-cli".into());
        owner.commit(next).unwrap();
        source
    };
    fs::write(target.join(entry), &source).unwrap();
    fs::write(
        target.join("artifact.json"),
        json!({
            "package":"@agentclientprotocol/codex-acp",
            "version":"2.6.0",
            "entry":entry,
            "sha256":format!("{:x}", Sha256::digest(&source)),
        })
        .to_string(),
    )
    .unwrap();
    {
        let mut owner = state.agent_availability_confirmations.verified().unwrap();
        let mut next = owner.clone();
        next.entries.insert(
            "codex:codex-cli".into(),
            serde_json::from_value(json!({
                "command":executable,"version":"codex-cli 0.158.0"
            }))
            .unwrap(),
        );
        owner.commit(next).unwrap();
    }
    tauri::async_runtime::block_on(crate::commands::agent_preparation::prepare(
        state,
        "codex".into(),
    ))
    .map_err(|error| error.into_error())
    .unwrap();
    let mut metadata = state.agent_metadata.lock().unwrap();
    let models = metadata.usable_entry(ADAPTER).unwrap().models.clone();
    let generation = metadata.begin_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.finish_model_discovery("codex", generation, Ok(models)));
}

pub(super) fn open_parent(
    state: &RegistryState,
    running: &ChangeRecord,
    command: &str,
) -> AgentSession {
    let mut owner = state.sessions.lock(&running.project_id).unwrap();
    let mut next = owner.clone();
    let parent = next
        .open_change_session(
            &running.project_id,
            running.id.clone(),
            vec![],
            running.stage,
            running.attempt_id.clone(),
            "codex".into(),
            command.into(),
        )
        .unwrap();
    let parent = next.bind_intent(&parent.id, AgentTrigger::Run).unwrap();
    owner.persist(next).unwrap();
    parent
}

pub(super) fn observe(
    app: &tauri::AppHandle,
    state: &RegistryState,
    running: &ChangeRecord,
    workspace: &Path,
) {
    let parent = open_parent(state, running, "split:interaction-parent");
    let parent_guard = start_turn(state, &parent, "split:interaction-parent-turn");
    parent_guard.bind_workspace(workspace).unwrap();
    let parent_turn = parent_guard.turn_id();

    let child = state
        .sessions
        .with_family_owned(&parent.id, |owner| {
            let mut next = owner.clone();
            let child = next
                .admit_delegated_session(
                    &parent.id,
                    parent_turn,
                    "interaction-child",
                    "Request a decision",
                    "codex",
                    "isolated-model",
                    None,
                    None,
                )?
                .session;
            let child =
                next.bind_delegated_workspace(&child.id, workspace.to_string_lossy().into_owned())?;
            next.record_provider_session(
                &child.id,
                "stage-discovery".into(),
                workspace.to_string_lossy().into_owned(),
            )?;
            owner.persist(next)?;
            Ok(child)
        })
        .unwrap();
    let initial = initial_delegated_turn_id(&child.id);
    let mut guard = start_turn(state, &child, initial.as_str());
    guard.bind_workspace(workspace).unwrap();
    let id = "child-interaction-continue";
    state
        .sessions
        .submit_durable_interaction(
            child.id.as_str(),
            initial.as_str(),
            InteractionPayload::Url(UrlArgs {
                message: "Review the isolated result".into(),
                url: "https://example.com/result".into(),
            }),
            true,
            Some(id),
        )
        .unwrap();
    let family_view = tauri::async_runtime::block_on(agent_interaction::get_agent_interaction(
        app.clone(),
        parent.id.as_str().into(),
        Some(false),
    ))
    .unwrap();
    let change_view = tauri::async_runtime::block_on(agent_interaction::get_change_interactions(
        app.clone(),
        parent.project_id.as_str().into(),
        parent.change_id().unwrap().as_str().into(),
        Some(false),
    ))
    .unwrap();
    let process = |request: &agent_runtime::InteractionRequest, response| {
        assert_eq!(request.session_id, child.id.as_str());
        tauri::async_runtime::block_on(agent_interaction::process_session_interaction(
            app.clone(),
            app.state::<RegistryState>(),
            parent.project_id.as_str().into(),
            request.request_id.clone(),
            response,
            OutputLocale::EnUs,
        ))
        .unwrap()
    };
    let answer = json!({"action":"accept","content":null});
    let submitted = process(
        family_view.iter().find(|r| r.request_id == id).unwrap(),
        answer,
    );
    let repeated = process(
        change_view.iter().find(|r| r.request_id == id).unwrap(),
        Value::Null,
    );
    assert_eq!(submitted["continuation"], repeated["continuation"]);
    let receiving: TurnId = submitted["continuation"]["turnId"]
        .as_str()
        .unwrap()
        .to_owned()
        .into();
    let family = state.sessions.read_family(&parent.id).unwrap();
    assert!(family.queued_message(&child.id, &receiving).is_some());
    assert!(family.turn(&receiving).is_none());
    assert!(family.interaction(id).unwrap().result.is_some());
    drop(family);
    state
        .sessions
        .with_family_owned(&parent.id, |owner| {
            let mut next = owner.clone();
            next.finish_turn(
                &initial,
                AgentTurnStatus::Completed,
                None,
                None,
                crate::control_plane::now_ms()?,
            )?;
            owner.persist(next)
        })
        .unwrap();
    guard.mark_terminal_persisted_for_test();
    drop(guard);
    let supervisor = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    crate::commands::session_message_queue::start_maintenance(app, supervisor.clone()).unwrap();
    crate::commands::session_message_queue::kick(app.clone(), child.id.clone());
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let family = state.sessions.read_family(&parent.id).unwrap();
        if let Some(turn) = family
            .turn(&receiving)
            .filter(|turn| turn.status.is_terminal())
        {
            assert_eq!(turn.status, AgentTurnStatus::Completed, "{turn:?}");
            assert_eq!(turn.session_id, child.id);
            assert_eq!(family.turns_for_session(&child.id).len(), 2);
            print_record(
                "child_interaction_continuation",
                json!({
                    "parent":parent.id,"sourceChild":child.id,"interaction":id,
                    "familyReceipt":submitted,"changeReceipt":repeated,"receivingTurn":turn,
                    "savedAnswer":family.interaction(id).unwrap().result,
                    "limits":"Controlled child, simulated Human, production Host commands, no native window"
                }),
            );
            break;
        }
        assert!(
            Instant::now() < deadline,
            "child continuation did not settle: {:?}",
            family.queued_message(&child.id, &receiving)
        );
        drop(family);
        std::thread::sleep(Duration::from_millis(50));
    }
    supervisor.stop_maintenance();
}
