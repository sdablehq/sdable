use super::*;
use sdable_core::{
    error::ErrorInput,
    session::{AgentTurnPhase, AgentTurnStatus, QueueMessageState, SteeringSettlement, TurnId},
};

pub(crate) const STEERING_TURN_ENDED_DIAGNOSTIC: &str =
    "The original Turn ended before this input could be confirmed as consumed.";
mod negotiation;
pub(super) use negotiation::{negotiated_steering, validate_steering_transport};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SteeringUnavailable {
    NotDeclared,
    MaterialUnknown,
    IdentityMismatch,
    ContractUnsupported,
    IdleNotHostOwned,
    IntegrationUnverified,
}

impl std::fmt::Display for SteeringUnavailable {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(match self {
            Self::NotDeclared => "The ACP peer did not declare Steering support",
            Self::MaterialUnknown => "The launched Connector artifact identity is unknown",
            Self::IdentityMismatch => "ACP agentInfo differs from the launched Connector artifact",
            Self::ContractUnsupported => {
                "The ACP peer does not expose a supported Steering transport contract"
            }
            Self::IdleNotHostOwned => "The ACP peer did not declare host-owned idle behavior",
            Self::IntegrationUnverified => "The integration has no verified safe idle contract",
        })
    }
}

impl std::error::Error for SteeringUnavailable {}

#[derive(Debug, Clone, Copy, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SteeringAvailability {
    pub supported: bool,
    pub available: bool,
    pub observation: u64,
}

impl SteeringAvailability {
    pub(crate) fn begin_observation() -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SteeringResult {
    Injected,
    NoRunningTurn,
    OriginalRunEnded,
    UnsupportedContent,
}

pub(in crate::agent_runtime) trait SteeringBoundary: Send {
    fn release(self: Box<Self>, accepted: bool) -> Result<(), ErrorInput>;
}

pub(crate) struct SteeringDelivery {
    pub(crate) result: SteeringResult,
    pub(crate) position: Option<sdable_core::session::AgentSteeringPosition>,
    boundary: Option<Box<dyn SteeringBoundary>>,
}

impl SteeringDelivery {
    pub(in crate::agent_runtime) fn injected(boundary: Box<dyn SteeringBoundary>) -> Self {
        Self {
            result: SteeringResult::Injected,
            position: None,
            boundary: Some(boundary),
        }
    }

    pub(in crate::agent_runtime) fn without_native(result: SteeringResult) -> Self {
        Self {
            result,
            position: None,
            boundary: None,
        }
    }

    pub(crate) fn release(self, accepted: bool) -> Result<(), ErrorInput> {
        match self.boundary {
            Some(boundary) => boundary.release(accepted),
            None => Ok(()),
        }
    }
}

#[derive(Clone)]
pub(crate) struct SteeringConnection(SteeringRoute);

#[derive(Clone)]
enum SteeringRoute {
    Acp {
        server: Arc<AcpServer>,
        session_id: String,
    },
    Sdk {
        host: Arc<super::SdkHost>,
        run_id: String,
        session_id: String,
    },
}

fn lock_routes<T>(
    map: &Mutex<T>,
    wait: bool,
) -> Result<Option<std::sync::MutexGuard<'_, T>>, ErrorInput> {
    let map = if wait {
        map.lock().map_err(|_| "ACP route lock poisoned")?
    } else {
        match map.try_lock() {
            Ok(map) => map,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => {
                return Err("ACP route lock poisoned".into());
            }
        }
    };
    Ok(Some(map))
}

impl SteeringConnection {
    pub(crate) fn require_compatible(&self) -> Result<(), ErrorInput> {
        match &self.0 {
            SteeringRoute::Acp { server, .. } => {
                if let Some(error) = server.steering_transport_error.as_ref() {
                    return Err(error.clone());
                }
                Ok(())
            }
            SteeringRoute::Sdk { host, .. } if host.is_initialized() => Ok(()),
            SteeringRoute::Sdk { .. } => Err("The SDK execution binding is not running".into()),
        }
    }

    pub(crate) fn inject(
        &self,
        content: impl AcpPrompt,
        images: &[String],
        image_offsets: &[usize],
    ) -> Result<SteeringDelivery, ErrorInput> {
        match &self.0 {
            SteeringRoute::Acp { server, session_id } => {
                if content.requires_supplement()
                    && !matches!(
                        super::providers::provider_definition(server.provider)
                            .local
                            .supplement_delivery(),
                        super::providers::SupplementDelivery::Meta
                    )
                {
                    return Ok(SteeringDelivery::without_native(
                        SteeringResult::UnsupportedContent,
                    ));
                }
                let prompt = content.content_blocks(server.provider, images, image_offsets)?;
                let mut meta = json!({});
                if let Some(supplement) = content.supplement_meta() {
                    for (key, value) in supplement.as_object().into_iter().flatten() {
                        meta[key] = value.clone();
                    }
                }
                provider_definition(server.provider)
                    .local
                    .delivery_steering(server, session_id, Value::Array(prompt), meta)
            }
            SteeringRoute::Sdk {
                host,
                session_id,
                run_id,
            } => {
                if !images.is_empty() || !image_offsets.is_empty() {
                    return Ok(SteeringDelivery::without_native(
                        SteeringResult::UnsupportedContent,
                    ));
                }
                let text = super::cursor_sdk::build_steering_text(&content)?;
                let claim_id = content
                    .supplement_meta()
                    .and_then(|meta| meta.get(super::agent_input::CLAIM_KEY).cloned())
                    .and_then(|claim| {
                        claim
                            .get("turnId")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    })
                    .unwrap_or_default();
                let cursor = host
                    .cursor()
                    .ok_or("SDK does not support stream boundaries")?;
                let cut = cursor.expect_cut(session_id, run_id, &claim_id)?;
                match host.steer(session_id, text, &claim_id, run_id) {
                    Ok(super::cursor_sdk::CursorSteerOutcome::Delivered { seq, offset }) => {
                        let mut delivery = SteeringDelivery::injected(Box::new(cut.wait()?));
                        delivery.position = Some(sdable_core::session::AgentSteeringPosition {
                            run_id: run_id.clone(),
                            seq,
                            offset,
                        });
                        Ok(delivery)
                    }
                    Ok(super::cursor_sdk::CursorSteerOutcome::DeliveredWithoutPosition) => {
                        Ok(SteeringDelivery::injected(Box::new(cut.wait()?)))
                    }
                    Ok(super::cursor_sdk::CursorSteerOutcome::NotDelivered) => Ok(
                        SteeringDelivery::without_native(SteeringResult::OriginalRunEnded),
                    ),
                    Err(error) => Err(error),
                }
            }
        }
    }
}

fn steering_event_id(display: &AgentInputDisplay, id: &TurnId) -> String {
    if display.source == sdable_core::session::SessionMessageSource::Delegated {
        id.as_str().to_owned()
    } else {
        format!("user:{}", id.as_str())
    }
}

impl SessionController {
    pub(crate) fn prepare_steering_input(
        &self,
        id: &SessionId,
        message: &sdable_core::session::QueuedMessage,
    ) -> Result<PreparedAgentInput, ErrorInput> {
        self.with_session_owned(id, |store| {
            let continuation = store.interaction_continuation_for_turn(id, &message.turn_id);
            let mut display = AgentInputDisplay::for_queued_interaction(
                &message.input,
                store.queued_message_source(id, &message.turn_id),
                continuation.as_ref(),
            )?;
            let mut input = sdable_core::session_context::AgentInput {
                instructions: String::new(),
                context: json!({}),
                user_message: message.input.content.clone(),
            };
            if let Some(fact) = store.delegated_fact(message.turn_id.as_str()) {
                display.kind = sdable_core::session::SessionEventKind::SystemNotice;
                input.user_message = format!(
                    "Sdable delegated input from {} ({}):\n{}",
                    fact.source_session_id.as_str(),
                    fact.id,
                    message.input.content
                );
                display.display_text = Some(message.input.content.clone());
            }
            if continuation.is_some() {
                input.context["humanInteractions"] = self.interaction_answers_from(store, id)?;
                Self::prepare_interaction_continuation(&mut input, continuation.as_ref())?;
            }
            if let Some(blocks) = &message.structured {
                blocks.apply(&mut input);
            }
            PreparedAgentInput::new(
                input,
                AgentInputBinding {
                    session_id: id.as_str().into(),
                    turn_id: message.turn_id.as_str().into(),
                    user_event_id: steering_event_id(&display, &message.turn_id),
                },
                display,
            )
        })
    }

    pub(crate) fn settle_steering_before_send(
        &self,
        id: &SessionId,
        message_id: &sdable_core::session::TurnId,
        active_turn_id: &sdable_core::session::TurnId,
        diagnostic: &str,
    ) -> Result<QueueMessageState, ErrorInput> {
        self.settle_steering_delivery(
            id,
            message_id,
            active_turn_id,
            SteeringSettlement::Rejected,
            Some(diagnostic.to_owned()),
        )
    }

    pub(crate) fn settle_steering_delivery(
        &self,
        id: &SessionId,
        message_id: &sdable_core::session::TurnId,
        active_turn_id: &sdable_core::session::TurnId,
        result: SteeringSettlement,
        diagnostic: Option<String>,
    ) -> Result<QueueMessageState, ErrorInput> {
        self.settle_steering_at(id, message_id, active_turn_id, result, diagnostic, None)
    }

    pub(crate) fn settle_steering_at(
        &self,
        id: &SessionId,
        message_id: &sdable_core::session::TurnId,
        active_turn_id: &sdable_core::session::TurnId,
        result: SteeringSettlement,
        diagnostic: Option<String>,
        position: Option<sdable_core::session::AgentSteeringPosition>,
    ) -> Result<QueueMessageState, ErrorInput> {
        self.with_session_owned(id, |store| {
            let mut next = store.clone();
            let turn = next
                .turn(active_turn_id)
                .filter(|turn| &turn.session_id == id)
                .ok_or_else(|| {
                    sdable_core::session::SessionError::TurnNotFound(active_turn_id.clone())
                })?;
            let assistant_event_id = turn.event_id.clone();
            let target_running = turn.status == AgentTurnStatus::Running
                && !matches!(
                    turn.phase,
                    AgentTurnPhase::Settling | AgentTurnPhase::Terminal
                );
            let (result, diagnostic) = if result == SteeringSettlement::Injected && !target_running
            {
                (
                    SteeringSettlement::Uncertain,
                    diagnostic.or_else(|| Some(STEERING_TURN_ENDED_DIAGNOSTIC.to_owned())),
                )
            } else {
                (result, diagnostic)
            };
            let event = if result == SteeringSettlement::Injected {
                let message = next
                    .queued_message(id, message_id)
                    .ok_or("Steered message is missing")?;
                let mut display = AgentInputDisplay::for_queued_interaction(
                    &message.input,
                    next.queued_message_source(id, message_id),
                    next.interaction_continuation_for_turn(id, message_id)
                        .as_ref(),
                )?;
                if display.source == sdable_core::session::SessionMessageSource::Delegated {
                    display.kind = sdable_core::session::SessionEventKind::SystemNotice;
                }
                Some(display.to_session_event(
                    steering_event_id(&display, message_id),
                    0,
                    &message.input.content,
                    &message.input.images,
                ))
            } else {
                None
            };
            let state =
                next.settle_steering_message(id, message_id, active_turn_id, result, diagnostic)?;
            let boundary = event
                .as_ref()
                .map(|event| {
                    self.stage_visible_steering(
                        &mut next,
                        id,
                        active_turn_id,
                        event,
                        &assistant_event_id,
                        position,
                    )
                })
                .transpose()?;
            store.persist(next)?;
            if let (Some(event), Some(boundary)) = (event, boundary) {
                self.append_history_steering(id.as_str(), event, boundary)?;
            }
            Ok(state)
        })
    }

    pub(crate) fn steering_candidate(
        &self,
        id: &SessionId,
    ) -> Result<Option<(TurnId, SteeringConnection)>, ErrorInput> {
        let Some((turn, adapter)) = self.current_steering_target(id)? else {
            return Ok(None);
        };
        if !self.supports_steering(&adapter)? {
            return Ok(None);
        }
        Ok(self
            .steering_connection(&adapter, id, false)?
            .filter(|connection| connection.require_compatible().is_ok())
            .map(|connection| (turn, connection)))
    }

    fn steering_connection(
        &self,
        adapter: &str,
        id: &SessionId,
        wait_for_route: bool,
    ) -> Result<Option<SteeringConnection>, ErrorInput> {
        match self.runtime.steering_driver(adapter, id.as_str())? {
            Some(driver) => driver.steering(id, wait_for_route),
            None => Ok(None),
        }
    }

    pub(crate) fn steering_projection(
        &self,
        id: &SessionId,
    ) -> Result<SteeringAvailability, ErrorInput> {
        let observation = SteeringAvailability::begin_observation();
        self.steering_availability(&self.read_queue_projection(id)?, id, observation)
    }

    pub(crate) fn steering_availability(
        &self,
        store: &sdable_core::session::SessionStore,
        id: &SessionId,
        observation: u64,
    ) -> Result<SteeringAvailability, ErrorInput> {
        let session = store.session(id).ok_or("Session is missing")?;
        let supported = self.supports_steering(&session.adapter)?;
        let available = supported
            && Self::steering_turn_active(store, id)
            && store.queue_can_steer_new_message(id)
            && self
                .steering_connection(&session.adapter, id, true)?
                .is_some_and(|connection| connection.require_compatible().is_ok());
        Ok(SteeringAvailability {
            supported,
            available,
            observation,
        })
    }

    fn supports_steering(&self, adapter: &str) -> Result<bool, ErrorInput> {
        self.runtime.steering_supported(adapter)
    }

    pub(crate) fn steering_turn_active(
        store: &sdable_core::session::SessionStore,
        id: &SessionId,
    ) -> bool {
        store.active_turn_for_session(id).is_some_and(|turn| {
            turn.status == sdable_core::session::AgentTurnStatus::Running
                && !matches!(
                    turn.phase,
                    sdable_core::session::AgentTurnPhase::Settling
                        | sdable_core::session::AgentTurnPhase::Terminal
                )
        })
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod boundary_tests;

#[cfg(test)]
mod delivery_tests;

#[cfg(test)]
#[path = "../../../../../quality/cases/rust/desktop/agent_runtime/steering_history_live_tests.rs"]
mod history_live_tests;

impl Driver {
    fn steering(
        self,
        id: &SessionId,
        wait_for_route: bool,
    ) -> Result<Option<SteeringConnection>, ErrorInput> {
        let host = match self {
            Driver::Sdk(host) => {
                if host.is_initialized()
                    && let Some(cursor) = host.cursor()
                    && let Some(run_id) = cursor.active_run(id.as_str())?
                {
                    return Ok(Some(SteeringConnection(SteeringRoute::Sdk {
                        host,
                        run_id,
                        session_id: id.as_str().to_owned(),
                    })));
                }
                return Ok(None);
            }
            Driver::Acp(host) => host,
        };
        let Some(sessions) = lock_routes(&host.sessions, wait_for_route)? else {
            return Ok(None);
        };
        let Some(servers) = lock_routes(&host.servers, wait_for_route)? else {
            return Ok(None);
        };
        let record = sessions.get(id.as_str()).cloned();
        let server = servers.get(id.as_str()).cloned();
        drop(servers);
        drop(sessions);
        let (Some(record), Some(server)) = (record, server) else {
            return Ok(None);
        };
        if !server.is_alive() {
            return Ok(None);
        }
        Ok(Some(SteeringConnection(SteeringRoute::Acp {
            server,
            session_id: record.provider_session_id,
        })))
    }
}
