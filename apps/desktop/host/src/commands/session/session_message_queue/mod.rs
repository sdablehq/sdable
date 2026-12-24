use super::*;
use crate::control_plane::task_supervisor::TaskOutcome;
use sdable_core::error::ErrorInput;
use sdable_core::session::{QueuedMessageInput, SessionId, SessionStore, TurnId};

#[derive(Default)]
struct DispatchEntry {
    retry_turn: Option<TurnId>,
    wake: std::sync::Arc<tokio::sync::Notify>,
}
#[derive(Default)]
pub(crate) struct QueueDispatcher {
    active: std::sync::Mutex<std::collections::BTreeMap<SessionId, DispatchEntry>>,
    pending: std::sync::Mutex<std::collections::BTreeMap<SessionId, u64>>,
    failures: std::sync::Mutex<
        std::collections::BTreeMap<SessionId, (u8, std::time::Instant, Option<TurnId>)>,
    >,
    wake: std::sync::Arc<tokio::sync::Notify>,
}
impl QueueDispatcher {
    fn request(&self, id: SessionId) {
        if let Ok(mut pending) = self.pending.lock() {
            *pending.entry(id.clone()).or_default() += 1;
        }
        if let Ok(mut failures) = self.failures.lock() {
            if failures.get(&id).is_some_and(|entry| entry.0 == 0) {
                failures.remove(&id);
            }
        }
        if let Ok(active) = self.active.lock() {
            if let Some(entry) = active.get(&id) {
                entry.wake.notify_one();
            }
        }
        self.wake.notify_one();
    }
    fn retry_due(&self, id: &SessionId, now: std::time::Instant) -> bool {
        self.failures
            .lock()
            .map(|failures| failures.get(id).is_none_or(|entry| now >= entry.1))
            .unwrap_or(false)
    }
    fn next_retry(&self, now: std::time::Instant) -> Option<std::time::Instant> {
        let pending = self.pending.lock().ok()?;
        let failures = self.failures.lock().ok()?;
        failures
            .iter()
            .filter(|(id, (_, due, _))| pending.contains_key(*id) && *due > now)
            .map(|(_, (_, due, _))| *due)
            .min()
    }
    fn record_failure(&self, id: &SessionId, head: &TurnId, now: std::time::Instant) -> Option<u8> {
        let mut failures = self.failures.lock().ok()?;
        let count = failures
            .get(id)
            .filter(|entry| entry.2.as_ref() == Some(head))
            .map_or(1, |entry| entry.0.saturating_add(1));
        failures.insert(
            id.clone(),
            (
                count,
                now + std::time::Duration::from_secs(10),
                Some(head.clone()),
            ),
        );
        Some(count)
    }
    fn defer_read_failure(&self, id: &SessionId, now: std::time::Instant) {
        if let Ok(mut failures) = self.failures.lock() {
            let entry = failures.entry(id.clone()).or_insert((0, now, None));
            entry.1 = now + std::time::Duration::from_secs(10);
        }
    }
    fn retire(&self, id: &SessionId, generation: Option<u64>) -> bool {
        if let Ok(mut pending) = self.pending.lock() {
            if pending.get(id).copied() == generation {
                return pending.remove(id).is_some();
            }
        }
        false
    }
}

mod admission;
mod bound_workspace;
mod view;
pub(crate) use view::QueueView;
mod failure;
mod owner;
mod receipt;
use failure::record_start_failure;
use receipt::{DispatchReceipt, dispatch_receipt, release_failed_dispatch};

pub(super) fn mutate<T>(
    state: &RegistryState,
    id: &SessionId,
    change: impl FnOnce(&mut SessionStore) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    state.sessions.with_session_owned(id, |store| {
        let mut next = store.clone();
        let result = change(&mut next)?;
        store.persist(next)?;
        Ok(result)
    })
}
fn mutate_admitted<T>(
    state: &RegistryState,
    id: &SessionId,
    change: impl FnOnce(&mut SessionStore) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    let project = state.sessions.session_owner(id)?;
    let _start = begin_project_execution_start(state, &project)?;
    mutate(state, id, change)
}
pub(super) fn notify(_app: &tauri::AppHandle, state: &RegistryState, id: &SessionId) {
    let observation = crate::agent_runtime::SteeringAvailability::begin_observation();
    if let Ok(store) = state.sessions.read_queue_projection(id) {
        if let Some(session) = store.session(id) {
            crate::control_plane::projection_events::emit_session_subject_projection_invalidation(
                &state.app_handle,
                &state.projection_invalidation_revision,
                &session,
            );
            let result = project_queue(state, id, &store, observation).and_then(|projection| {
                emit_queue(
                    state,
                    &session.project_id,
                    id,
                    session.change_id(),
                    projection,
                )
            });
            report_queue_error(state, result);
        }
    }
}

pub(super) fn schedule_notification(app: &tauri::AppHandle, id: SessionId) {
    use crate::control_plane::task_supervisor::{TaskLifetime, report_retained, supervisor};
    let work_app = app.clone();
    let result = supervisor(app).and_then(|owner| {
        owner.submit_reported("sessionQueuePresentation", TaskLifetime::Work, async move {
            owner::notify_blocking(&work_app, id).await
        })
    });
    if let Err(error) = result {
        let _ = report_retained(app, error);
    }
}

pub(super) fn publish_queue_state(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
) {
    report_queue_error(
        state,
        publish_queue_for_session(state, &session.project_id, &session.id, session.change_id()),
    );
}

fn report_queue_error(state: &RegistryState, result: Result<(), ErrorInput>) {
    if let Err(error) = result {
        crate::control_plane::task_supervisor::report(
            &state.app_handle,
            sdable_core::error::ErrorScope::named("list_session_messages").capture(error),
        );
    }
}

pub(crate) fn publish_queue_for_session(
    state: &RegistryState,
    project: &ProjectId,
    id: &SessionId,
    change: Option<&sdable_core::authority::ChangeId>,
) -> Result<(), ErrorInput> {
    emit_queue(state, project, id, change, queue_projection(state, id)?)
}

fn emit_queue(
    state: &RegistryState,
    project: &ProjectId,
    id: &SessionId,
    change: Option<&sdable_core::authority::ChangeId>,
    projection: SessionQueueProjection,
) -> Result<(), ErrorInput> {
    let payload = serde_json::to_value(projection).map_err(ErrorInput::from)?;
    let _ = crate::control_plane::session_realtime::emit(
        &state.app_handle,
        &state.session_realtime,
        crate::control_plane::session_realtime::SessionRealtimeKind::Queue,
        project,
        Some(id),
        change,
        Some(id.as_str().to_owned()),
        payload,
    );
    Ok(())
}

pub(crate) fn queue_projection(
    state: &RegistryState,
    id: &SessionId,
) -> Result<SessionQueueProjection, ErrorInput> {
    let observation = crate::agent_runtime::SteeringAvailability::begin_observation();
    let store = state.sessions.read_queue_projection(id)?;
    project_queue(state, id, &store, observation)
}

fn project_queue(
    state: &RegistryState,
    id: &SessionId,
    store: &SessionStore,
    observation: u64,
) -> Result<SessionQueueProjection, ErrorInput> {
    let queue = store.message_queue(id).map_err(ErrorInput::message)?;
    let steering = state
        .sessions
        .steering_availability(store, id, observation)?;
    let retry_turn_id = state
        .app_handle
        .try_state::<QueueDispatcher>()
        .and_then(|owner| {
            owner
                .active
                .lock()
                .ok()
                .and_then(|active| active.get(id).and_then(|entry| entry.retry_turn.clone()))
        })
        .or_else(|| {
            state
                .app_handle
                .try_state::<QueueDispatcher>()
                .and_then(|owner| {
                    owner
                        .failures
                        .lock()
                        .ok()
                        .and_then(|failures| failures.get(id).and_then(|entry| entry.2.clone()))
                })
        });
    Ok(SessionQueueProjection {
        queue: queue.into(),
        steering,
        retry_turn_id,
    })
}

fn prepare_input(
    state: &RegistryState,
    store: &SessionStore,
    id: &SessionId,
    turn_id: &TurnId,
    mut input: QueuedMessageInput,
) -> Result<QueuedMessageInput, ErrorInput> {
    serde_json::from_value::<agents::AgentPermissionMode>(serde_json::json!(input.permission_mode))
        .map_err(ErrorInput::from)?;
    serde_json::from_value::<sdable_core::session_context::OutputLocale>(serde_json::json!(
        input.output_locale
    ))
    .map_err(ErrorInput::from)?;
    let session = store.session(id).ok_or("agent session not found")?;
    require_human_message_target(&session)?;
    {
        let metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        crate::agent_runtime::connection_capabilities::admit_image_input(
            &state.sessions,
            &metadata,
            &session.adapter,
            &input.model,
            &input.images,
        )?;
    }
    input.intent_snapshot = match store.queued_message(id, turn_id) {
        Some(message) => message.input.intent_snapshot.clone(),
        None => Some(super::agent_intents::snapshot(state, &session)?),
    };
    Ok(input)
}

pub(super) fn require_human_message_target(
    session: &sdable_core::session::AgentSession,
) -> Result<(), ErrorInput> {
    if session.parent_session_id.is_some() {
        return Err("Only the parent Agent coordination entry may write to a child Session".into());
    }
    Ok(())
}

pub(super) fn require_human_message_session(
    state: &RegistryState,
    id: &SessionId,
) -> Result<(), ErrorInput> {
    let session = ensure_registered_session(state, id)?;
    require_human_message_target(&session)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionQueueProjection {
    #[serde(flatten)]
    pub(crate) queue: QueueView,
    pub(crate) steering: crate::agent_runtime::SteeringAvailability,
    pub(super) retry_turn_id: Option<TurnId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageAdmission {
    Queued,
    Steered,
    PromptRequired,
    Uncertain,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMessageAdmission {
    outcome: MessageAdmission,
    #[serde(skip_serializing_if = "Option::is_none")]
    diagnostic: Option<String>,
}

impl SessionMessageAdmission {
    fn queued() -> Self {
        Self {
            outcome: MessageAdmission::Queued,
            diagnostic: None,
        }
    }
}

async fn deliver_claimed_steering(
    app: tauri::AppHandle,
    id: &SessionId,
    (message, active_turn_id, connection): admission::SteeringClaim,
) -> Result<SessionMessageAdmission, ErrorInput> {
    let delivery = super::session_message_steering::deliver_steering(
        app,
        id.clone(),
        message,
        active_turn_id,
        connection,
    )
    .await?;
    Ok(SessionMessageAdmission {
        outcome: match delivery.outcome {
            super::session_message_steering::SteeringOutcome::Queued => MessageAdmission::Queued,
            super::session_message_steering::SteeringOutcome::Steered => MessageAdmission::Steered,
            super::session_message_steering::SteeringOutcome::PromptRequired => {
                MessageAdmission::PromptRequired
            }
            super::session_message_steering::SteeringOutcome::Uncertain => {
                MessageAdmission::Uncertain
            }
        },
        diagnostic: delivery.diagnostic,
    })
}

pub(super) async fn send_pending(
    app: tauri::AppHandle,
    id: SessionId,
    message: TurnId,
) -> Result<(), ErrorInput> {
    let claim_app = app.clone();
    let claim_id = id.clone();
    let claim = crate::control_plane::blocking::run("Interaction message admission", move || {
        admission::claim_pending(&claim_app.state::<RegistryState>(), &claim_id, &message)
    })
    .await?;
    if let Some(claim) = claim {
        deliver_claimed_steering(app, &id, claim).await?;
    } else {
        schedule_notification(&app, id.clone());
        kick(app, id);
    }
    Ok(())
}

#[tauri::command(root = "crate")]
pub fn list_session_messages(
    state: State<'_, RegistryState>,
    session_id: String,
) -> Result<SessionQueueProjection, crate::response::CommandError> {
    crate::command_error_scope!("list_session_messages", {
        Ok(queue_projection(&state, &SessionId::from(session_id))?)
    })
}

#[tauri::command(root = "crate")]
pub async fn enqueue_session_message(
    app: tauri::AppHandle,
    session_id: String,
    turn_id: String,
    structured: Option<sdable_core::session::StructuredInput>,
    input: QueuedMessageInput,
) -> Result<SessionMessageAdmission, crate::response::CommandError> {
    crate::command_error_scope!("enqueue_session_message", async {
        let id = SessionId::from(session_id);
        let turn_id = super::agent_turn_submission::canonical_turn_id(turn_id)?;
        let observed_turn_id = turn_id.clone();
        let enqueue_app = app.clone();
        let enqueue_id = id.clone();
        let enqueue_turn = turn_id.clone();
        let claim = crate::control_plane::blocking::run("Session queue admission", move || {
            let state = enqueue_app.state::<RegistryState>();
            let claim = admission::enqueue(&state, &enqueue_id, enqueue_turn, input, structured)?;
            crate::runtime_log::agent_timing::phase(
                "enqueued",
                enqueue_id.as_str(),
                Some(observed_turn_id.as_str()),
                serde_json::json!({}),
            );
            Ok::<_, ErrorInput>(claim)
        })
        .await?;
        match claim {
            Ok(Some(claim)) => deliver_claimed_steering(app, &id, claim).await,
            fallback => {
                schedule_notification(&app, id.clone());
                kick(app, id);
                fallback.map(|_| SessionMessageAdmission::queued())
            }
        }
    })
}

#[tauri::command(root = "crate")]
pub fn revise_session_message(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    session_id: String,
    turn_id: String,
    revision: u64,
    content: Option<String>,
    image_offsets: Option<Vec<usize>>,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("revise_session_message", {
        let id = SessionId::from(session_id);
        require_human_message_session(&state, &id)?;
        mutate_admitted(&state, &id, |store| {
            (store.revise_queued_message_with_image_offsets(
                &id,
                &TurnId::from(turn_id),
                revision,
                content,
                image_offsets,
            ))
            .map_err(ErrorInput::message)
        })?;
        notify(&app, &state, &id);
        kick(app, id);
        Ok(())
    })
}

#[tauri::command(root = "crate")]
pub fn resume_session_messages(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    session_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("resume_session_messages", {
        let id = SessionId::from(session_id);
        require_human_message_session(&state, &id)?;
        mutate_admitted(&state, &id, |store| {
            (store.resume_message_queue(&id)).map_err(ErrorInput::from)
        })?;
        if let Some(owner) = app.try_state::<QueueDispatcher>() {
            if let Ok(mut failures) = owner.failures.lock() {
                failures.remove(&id);
            }
        }
        notify(&app, &state, &id);
        kick(app, id);
        Ok(())
    })
}

#[tauri::command(root = "crate")]
pub async fn resend_session_message(
    app: tauri::AppHandle,
    session_id: String,
    turn_id: String,
    revision: u64,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("resend_session_message", async {
        let id = SessionId::from(session_id);
        let message = TurnId::from(turn_id);
        require_human_message_session(&app.state::<RegistryState>(), &id)?;
        let resend_app = app.clone();
        let resend_id = id.clone();
        let resend_turn = message.clone();
        crate::control_plane::blocking::run("Session message resend", move || {
            let state = resend_app.state::<RegistryState>();
            mutate_admitted(&state, &resend_id, |store| {
                store
                    .resend_uncertain_steering_message(&resend_id, &resend_turn, revision)
                    .map_err(ErrorInput::from)
            })?;
            Ok::<_, ErrorInput>(())
        })
        .await?;
        send_pending(app, id, message).await
    })
}

pub(crate) fn kick(app: tauri::AppHandle, id: SessionId) {
    if let Some(owner) = app.try_state::<QueueDispatcher>() {
        owner.request(id);
    }
}

pub(crate) fn start_maintenance(
    app: &tauri::AppHandle,
    owner: std::sync::Arc<crate::control_plane::task_supervisor::TaskSupervisor>,
) -> Result<(), ErrorInput> {
    let work_app = app.clone();
    let stopping = owner.clone();
    owner
        .submit_reported(
            "sessionQueueReconciliation",
            crate::control_plane::task_supervisor::TaskLifetime::Maintenance,
            async move {
                while !stopping.maintenance_stopping() {
                    let dispatcher = work_app.state::<QueueDispatcher>();
                    let scan_started = std::time::Instant::now();
                    let ids = dispatcher
                        .pending
                        .lock()
                        .map(|pending| pending.keys().cloned().collect::<Vec<_>>())
                        .unwrap_or_default();
                    for id in ids {
                        start_dispatch(work_app.clone(), id);
                    }
                    let retry = dispatcher.next_retry(scan_started);
                    tokio::select! {
                        _ = dispatcher.wake.notified() => {},
                        _ = stopping.wait_for_maintenance_stop() => break,
                        _ = async {
                            match retry {
                                Some(due) => tokio::time::sleep_until(due.into()).await,
                                None => std::future::pending::<()>().await,
                            }
                        } => {},
                    }
                }
                Ok(())
            },
        )
        .map_err(ErrorInput::from)
}

fn start_dispatch(app: tauri::AppHandle, id: SessionId) {
    use crate::control_plane::task_supervisor::{TaskLifetime, supervisor};
    {
        let Some(owner) = app.try_state::<QueueDispatcher>() else {
            return;
        };
        if !owner.retry_due(&id, std::time::Instant::now()) {
            return;
        }
        let Ok(mut active) = owner.active.lock() else {
            return;
        };
        if active.contains_key(&id) {
            return;
        }
        active.insert(id.clone(), DispatchEntry::default());
    }
    let work_app = app.clone();
    let work_id = id.clone();
    let finish_app = app.clone();
    let finish_id = id.clone();
    let submitted = supervisor(&app).and_then(|owner| {
        owner.submit(
            "session_message_queue",
            TaskLifetime::Work,
            async move {
                let state = work_app.state::<RegistryState>();
                TaskOutcome::from_scoped_result(drain(work_app.clone(), state, work_id).await)
            },
            |outcome| async move {
                let result = outcome.and_then(|result| result);
                if result.is_ok() {
                    let generation = finish_app.try_state::<QueueDispatcher>().and_then(|owner| {
                        owner
                            .pending
                            .lock()
                            .ok()
                            .and_then(|pending| pending.get(&finish_id).copied())
                    });
                    let queue = owner::settlement_queue(&finish_app, &finish_id).await;
                    if let Some(owner) = finish_app.try_state::<QueueDispatcher>() {
                        match queue {
                            Ok(queue) => {
                                use sdable_core::session::QueueMessageState::*;
                                let pending = queue.messages.iter().any(|m| m.state == Pending);
                                let blocker = queue
                                    .messages
                                    .iter()
                                    .any(|m| matches!(m.state, Dispatching | Steering | Uncertain));
                                if pending && !blocker {
                                    kick(finish_app.clone(), finish_id.clone());
                                } else if owner.retire(&finish_id, generation) {
                                    if let Ok(mut failures) = owner.failures.lock() {
                                        failures.remove(&finish_id);
                                    }
                                }
                            }
                            Err(error) => {
                                owner.defer_read_failure(&finish_id, std::time::Instant::now());
                                crate::control_plane::task_supervisor::report(
                                    &finish_app,
                                    sdable_core::error::ErrorScope::named(
                                        "enqueue_session_message",
                                    )
                                    .capture(error),
                                );
                            }
                        }
                    }
                } else if let Err(error) = &result {
                    record_start_failure(&finish_app, &finish_id, error);
                }
                if let Some(owner) = finish_app.try_state::<QueueDispatcher>() {
                    if let Ok(mut active) = owner.active.lock() {
                        active.remove(&finish_id);
                    }
                    owner.wake.notify_one();
                }
                result
            },
        )
    });
    if let Err(primary) = submitted {
        if let Some(owner) = app.try_state::<QueueDispatcher>() {
            if let Ok(mut active) = owner.active.lock() {
                active.remove(&id);
            }
        }
        record_start_failure(&app, &id, &primary);
        crate::control_plane::task_supervisor::report(&app, primary);
    }
}

async fn drain(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    id: SessionId,
) -> Result<(), sdable_core::error::ScopedError> {
    let wake = app
        .state::<QueueDispatcher>()
        .active
        .lock()
        .ok()
        .and_then(|active| active.get(&id).map(|entry| entry.wake.clone()))
        .ok_or_else(|| {
            sdable_core::error::ErrorScope::named("enqueue_session_message")
                .message("Queue dispatcher is unavailable")
        })?;
    loop {
        if state.sessions.has_active_turn(id.as_str()) {
            wake.notified().await;
            continue;
        }
        let message = match owner::claim(&app, &id).await? {
            Some(message) => {
                if let Some(owner) = app.try_state::<QueueDispatcher>() {
                    if let Ok(mut active) = owner.active.lock() {
                        if let Some(entry) = active.get_mut(&id) {
                            entry.retry_turn = None;
                        }
                    }
                }
                crate::runtime_log::agent_timing::phase(
                    "claimed",
                    id.as_str(),
                    Some(message.turn_id.as_str()),
                    serde_json::json!({}),
                );
                message
            }
            None => return Ok(()),
        };
        let turn_id = message.turn_id;
        let input = message.input;
        let dispatch_app = app.clone();
        let dispatch_id = id.clone();
        let dispatch_turn = turn_id.clone();
        let (send_result, mut receive_result) = tokio::sync::oneshot::channel();
        let submitted =
            crate::control_plane::task_supervisor::supervisor(&app).and_then(|owner| {
                owner.submit(
                    "session_message_dispatch",
                    crate::control_plane::task_supervisor::TaskLifetime::Work,
                    async move {
                        let state = dispatch_app.state::<RegistryState>();
                        let app = dispatch_app.clone();
                        let id = dispatch_id;
                        let turn_id = dispatch_turn;
                        let result = crate::response::unwind::future(
            "session_message_queue:dispatch",
            std::panic::AssertUnwindSafe(async {
                schedule_notification(&app, id.clone());
                let locale = serde_json::from_value(serde_json::json!(input.output_locale))
                    .map_err(ErrorInput::from)?;
                let permission = serde_json::from_value(serde_json::json!(input.permission_mode))
                    .map_err(ErrorInput::from)?;
                let (source, interaction, queue_snapshot) =
                    owner::dispatch_facts(&app, &id, &turn_id).await?;
                let message_source = (source == sdable_core::session::SessionMessageSource::Sdable)
                    .then_some(source);
                let display = crate::agent_runtime::AgentInputDisplay::for_queued_interaction(
                    &input,
                    source,
                    interaction.as_ref(),
                )?;

                let kind = display.kind;
                super::agent_turn_submission::send_agent_message_once_with_actor(
                    app.clone(),
                    state.clone(),
                    id.as_str().to_string(),
                    input.model,
                    input.reasoning_effort,
                    input.service_tier,
                    input.content,
                    input.images,
                    input.image_offsets,
                    locale,
                    permission,
                    turn_id.as_str().to_string(),
                    None,
                    None,
                    message_source,
                    kind,
                    display.display_text,
                    sdable_core::action::ActionActor::Human,
                    None,
                    Some(queue_snapshot),
                    None,
                )
                .await
                .map_err(ErrorInput::from)?;
                Ok::<_, ErrorInput>(())
            }),
        )
        .await
        .and_then(|result| {
            result.map_err(|error| {
                sdable_core::error::ErrorScope::named("enqueue_session_message").capture(error)
            })
        });
                        if let Err(Err(error)) = send_result.send(result) {
                            crate::control_plane::task_supervisor::report(&app, error);
                        }
                        TaskOutcome::infallible(())
                    },
                    |result| async move { result },
                )
            });
        let receipt = if let Err(error) = submitted {
            DispatchReceipt::Known(Err(error))
        } else {
            loop {
                tokio::select! {
                    result = &mut receive_result => break dispatch_receipt(result, |summary| {
                        mutate(&state, &id, |store| Ok(store.mark_queue_dispatch_uncertain(&id, &turn_id, summary)))
                    })?,
                _ = wake.notified() => {
                    let terminal = owner::terminal_turn(&app, &id, &turn_id).await?;
                    if terminal { break DispatchReceipt::Known(Ok(())); }
                }
                }
            }
        };
        let result = match receipt {
            DispatchReceipt::Known(result) => result,
            DispatchReceipt::Lost {
                uncertain,
                diagnostic,
            } => {
                crate::control_plane::task_supervisor::report(&app, diagnostic);
                owner::notify_blocking(&app, id.clone()).await?;
                if uncertain {
                    return Ok(());
                }
                continue;
            }
        };
        if let Err(error) = result {
            let envelope = serde_json::to_value(crate::response::AppResponse::failure(
                sdable_core::session_context::OutputLocale::EnUs,
                error.clone(),
            ))
            .map_err(|error| {
                sdable_core::error::ErrorScope::named("enqueue_session_message").capture(error)
            })?;
            let already_admitted = owner::turn_admitted(&app, &id, &turn_id).await?;
            if already_admitted {
                if let Some(owner) = app.try_state::<QueueDispatcher>() {
                    if let Ok(mut failures) = owner.failures.lock() {
                        failures.remove(&id);
                    }
                }
                owner::notify_blocking(&app, id.clone()).await?;
                continue;
            }
            let attempts = app
                .try_state::<QueueDispatcher>()
                .and_then(|owner| owner.record_failure(&id, &turn_id, std::time::Instant::now()))
                .ok_or_else(|| {
                    sdable_core::error::ErrorScope::named("enqueue_session_message")
                        .message("Queue retry state is unavailable")
                })?;
            let settled = release_failed_dispatch(error.into(), |summary| {
                mutate(&state, &id, |store| {
                    if attempts < 3 {
                        store.requeue_unadmitted_claim(&id, &turn_id, summary);
                    } else {
                        store.release_queued_message(&id, &turn_id, summary);
                    }
                    store.record_interaction_dispatch_error(&id, &turn_id, Some(envelope));
                    Ok(())
                })
            });
            let failure = match settled {
                Ok(failure) => failure,
                Err(failure) => return Err(failure),
            };
            if attempts < 3 {
                if let Some(owner) = app.try_state::<QueueDispatcher>() {
                    if let Ok(mut active) = owner.active.lock() {
                        if let Some(entry) = active.get_mut(&id) {
                            entry.retry_turn = Some(turn_id.clone());
                        }
                    }
                }
            }
            let _ = app.emit("sdable-session-queue-error", serde_json::json!({
                "sessionId": id.as_str(),
                "error": crate::response::diagnostic("enqueue_session_message", failure.clone()),
            }));
            crate::control_plane::task_supervisor::report(&app, failure);
            owner::notify_blocking(&app, id.clone()).await?;
            if attempts >= 3 {
                return Ok(());
            }
            loop {
                tokio::select! { _ = wake.notified() => {}, _ = tokio::time::sleep(std::time::Duration::from_secs(10)) => {} }
                if app
                    .try_state::<QueueDispatcher>()
                    .is_none_or(|owner| owner.retry_due(&id, std::time::Instant::now()))
                {
                    break;
                }
            }
            continue;
        }
        if let Some(owner) = app.try_state::<QueueDispatcher>() {
            if let Ok(mut failures) = owner.failures.lock() {
                failures.remove(&id);
            }
        }
        owner::notify_blocking(&app, id.clone()).await?;
    }
}

#[cfg(test)]
mod tests;
