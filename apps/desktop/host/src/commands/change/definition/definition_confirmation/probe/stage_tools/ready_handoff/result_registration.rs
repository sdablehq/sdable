use super::*;
use crate::commands::{
    agent_turn_submission::{AssignedTurn, send_agent_message_once_with_actor},
    work_round::worker_result::WorkerResultSource,
};
use sdable_core::session::{AgentTurn, SessionEventKind};

pub(super) fn after_ready(
    app: &tauri::AppHandle,
    state: &RegistryState,
    worker: &AgentSession,
    source: &AgentTurn,
    continuation: &TurnId,
    prepared: WorkerResultSource,
) {
    let delivery = state
        .sessions
        .read_family(&worker.id)
        .unwrap()
        .parent_delivery(continuation)
        .unwrap();
    let result = tauri::async_runtime::block_on(send_agent_message_once_with_actor(
        app.clone(),
        app.state::<RegistryState>(),
        worker.id.as_str().to_owned(),
        source.model.clone().unwrap(),
        source.reasoning_effort.clone(),
        source.service_tier.clone(),
        delivery.content.unwrap(),
        Vec::new(),
        Vec::new(),
        OutputLocale::EnUs,
        agents::AgentPermissionMode::RequestApproval,
        continuation.as_str().to_owned(),
        None,
        None,
        Some(SessionMessageSource::Delegated),
        SessionEventKind::SystemNotice,
        Some("Subagent result received".into()),
        sdable_core::action::ActionActor::Agent {
            session_id: worker.id.as_str().to_owned(),
        },
        Some(AssignedTurn::WorkerResult(prepared)),
        None,
        None,
    ))
    .unwrap();
    assert!(result.is_none());
    assert!(
        state
            .sessions
            .read_family(&worker.id)
            .unwrap()
            .turn(continuation)
            .is_none()
    );
    print_record(
        "ready_handoff_result_registration",
        json!({"sourceTurn":source.id,"continuation":continuation,"admitted":false}),
    );
}
