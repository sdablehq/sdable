
mod preview;
mod ready;
pub use preview::preview_scope_allowed;
pub(crate) use ready::request_ready_capability;

use crate::{
    ProjectId,
    acceptance::AcceptProgress,
    action::{ActionExecution, ActionKey, ActionStatus, ActionStore},
    authority::{
        AttemptId, AttemptRecord, AttemptState, AuthorityStore, ChangeId, ChangeRecord,
        EffectReceipt, ExecutionState, ReceiptId, Stage,
    },
    candidate::{CandidateRecord, CandidateStore},
    candidate_gate::{CandidateGateResult, CandidateGateStore},
    evidence::{EvidenceBinding, EvidenceRecord, EvidenceStore},
    session::{AgentSession, ChangeSessionIdentity, SessionStore},
};
use serde::{Deserialize, Serialize};

use crate::change_runtime_state::{
    AcceptRuntimeFacts, derive_runtime_capabilities, derive_runtime_state,
};
pub use crate::change_runtime_state::{
    CapabilityDecision, ChangeRuntimeBlocker, ChangeRuntimeCapabilities, ChangeRuntimeState,
    DraftRuntimeActivity, ReadyRuntimeActivity, RunningAttention, RunningNotice,
    RunningRuntimeActivity,
};
pub use crate::change_runtime_state::{accept_progress_requires_recovery, current_implementation};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRuntime {
    pub session: AgentSession,
    pub event_count: usize,
    pub unread_count: usize,
    pub active_turn: bool,
}

impl SessionRuntime {
    pub fn build(session: AgentSession, sessions: &SessionStore) -> Self {
        let facts = sessions.navigation_facts(&session);
        let event_count = facts.event_count;
        let unread_count = facts.unread_count;
        let active_turn = facts.active_turn;
        Self {
            session,
            event_count,
            unread_count,
            active_turn,
        }
    }

    pub fn observation_revision(&self) -> u64 {
        self.session
            .revision
            .wrapping_add(self.event_count as u64)
            .wrapping_add(self.unread_count as u64)
            .wrapping_add(self.active_turn as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRuntimeSession {
    pub session: ChangeSessionIdentity,
    pub active_turn: bool,
}

pub struct ChangeRuntimeSessions {
    sessions: Vec<ChangeRuntimeSession>,
    active: bool,
    pending_interactions: Vec<String>,
}

impl ChangeRuntimeSessions {
    pub fn from_store(project: &ProjectId, change: &ChangeId, store: &SessionStore) -> Self {
        Self {
            sessions: store
                .established_sessions_for_project(project)
                .into_iter()
                .filter(|session| session.change_id() == Some(change))
                .map(|session| ChangeRuntimeSession {
                    active_turn: store.navigation_facts(&session).active_turn,
                    session: (&session).into(),
                })
                .collect(),
            active: false,
            pending_interactions: store
                .interactions_for_change(change)
                .into_iter()
                .filter(|item| item.result.is_none())
                .map(|item| item.interaction_id)
                .collect(),
        }
    }
    pub fn from_activity(active: bool, pending_interactions: Vec<String>) -> Self {
        Self {
            sessions: Vec::new(),
            active,
            pending_interactions,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ChangeRuntimeViolation {
    MissingAttempt {
        attempt_id: AttemptId,
    },
    AttemptProjectMismatch {
        attempt_id: AttemptId,
    },
    AttemptChangeMismatch {
        attempt_id: AttemptId,
    },
    AttemptWorkspaceMismatch {
        attempt_id: AttemptId,
    },
    AttemptNotBound {
        attempt_id: AttemptId,
        state: AttemptState,
    },
    MultipleActiveImplementations {
        execution_ids: Vec<String>,
    },
    ActiveImplementationOutsideRunning,
    ExecutionStateOutsideRunning {
        stage: Stage,
        execution_state: ExecutionState,
    },
    RequiredAttemptMissing {
        stage: Stage,
    },
    MissingEffectReceipt {
        receipt_id: ReceiptId,
    },
    EffectReceiptChangeMismatch {
        receipt_id: ReceiptId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", content = "violations", rename_all = "camelCase")]
pub enum ChangeRuntimeIntegrity {
    Healthy,
    Inconsistent(Vec<ChangeRuntimeViolation>),
}

impl ChangeRuntimeIntegrity {
    pub fn is_healthy(&self) -> bool {
        matches!(self, Self::Healthy)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRuntime {
    pub change: ChangeRecord,
    pub attempt: Option<AttemptRecord>,
    pub sessions: Vec<ChangeRuntimeSession>,
    pub action_executions: Vec<ActionExecution>,
    #[serde(default)]
    pub human_decisions: Vec<crate::authority::decisions::HumanDecisionRecord>,
    #[serde(default)]
    pub rework_context: Option<crate::rework_context::ReworkContext>,
    pub evidence: Vec<EvidenceRecord>,
    pub evidence_bindings: Vec<EvidenceBinding>,
    pub candidates: Vec<CandidateRecord>,
    pub candidate_gate_results: Vec<CandidateGateResult>,
    pub accept_progress: Option<AcceptProgress>,
    #[serde(default)]
    pub accept_execution: Option<crate::acceptance::AcceptExecution>,
    pub cleanup_progress: Option<crate::authority::cleanup::CleanupProgress>,
    pub effect_receipts: Vec<EffectReceipt>,
    pub integrity: ChangeRuntimeIntegrity,
    pub state: ChangeRuntimeState,
    pub capabilities: ChangeRuntimeCapabilities,
}

impl ChangeRuntime {
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        change: ChangeRecord,
        authority: &AuthorityStore,
        sessions: &SessionStore,
        actions: &ActionStore,
        evidence: &EvidenceStore,
        candidates: &CandidateStore,
        candidate_gates: &CandidateGateStore,
    ) -> Self {
        let sessions = ChangeRuntimeSessions::from_store(&change.project_id, &change.id, sessions);
        Self::build_with_session_projection(
            change,
            authority,
            sessions,
            actions,
            evidence,
            candidates,
            candidate_gates,
        )
    }

    pub fn build_with_session_projection(
        change: ChangeRecord,
        authority: &AuthorityStore,
        sessions: ChangeRuntimeSessions,
        actions: &ActionStore,
        evidence: &EvidenceStore,
        candidates: &CandidateStore,
        candidate_gates: &CandidateGateStore,
    ) -> Self {
        let ChangeRuntimeSessions {
            sessions: runtime_sessions,
            active,
            pending_interactions,
        } = sessions;
        let attempt = change
            .attempt_id
            .as_ref()
            .and_then(|id| authority.attempt(id));
        let mut violations = attempt_violations(&change, attempt.as_ref());
        let action_executions = actions
            .executions_for_project(&change.project_id)
            .into_iter()
            .filter(|execution| execution.change_id.as_ref() == Some(&change.id))
            .collect::<Vec<_>>();
        let active_implementation_ids = action_executions
            .iter()
            .filter(|execution| {
                execution.kind == ActionKey::ImplementChange
                    && execution.status == ActionStatus::Active
            })
            .map(|execution| execution.id.as_str().to_string())
            .collect::<Vec<_>>();
        violations.extend(implementation_violations(
            &change,
            active_implementation_ids,
        ));
        let project_id = &change.project_id;
        let change_id = &change.id;
        let accept_progress = authority.accept_progress(change_id);
        if let Some(progress) = &accept_progress {
            for receipt_id in progress
                .steps
                .iter()
                .filter_map(|step| step.receipt_id.as_ref())
            {
                match authority.effect_receipt(receipt_id) {
                    None => violations.push(ChangeRuntimeViolation::MissingEffectReceipt {
                        receipt_id: receipt_id.clone(),
                    }),
                    Some(receipt)
                        if receipt.project_id != change.project_id
                            || receipt.change_id.as_ref() != Some(change_id) =>
                    {
                        violations.push(ChangeRuntimeViolation::EffectReceiptChangeMismatch {
                            receipt_id: receipt_id.clone(),
                        });
                    }
                    Some(_) => {}
                }
            }
        }
        let integrity = if violations.is_empty() {
            ChangeRuntimeIntegrity::Healthy
        } else {
            ChangeRuntimeIntegrity::Inconsistent(violations)
        };
        let effect_receipts = authority.receipts_for_change(project_id, change_id);
        let accept_effect_live = effect_receipts
            .iter()
            .any(|receipt| authority.lease_is_current(&receipt.lease));
        let accept_progress =
            accept_progress.filter(|progress| accept_progress_governs(progress, &change));
        let accept_facts = accept_progress.as_ref().map(|progress| {
            let mut facts = AcceptRuntimeFacts::from(progress);
            facts.requires_recovery =
                accept_progress_requires_recovery(progress, |id| Ok(authority.effect_receipt(id)))
                    .expect("in-memory receipt lookup is infallible");
            facts
        });
        let state = derive_runtime_state(
            &change,
            &integrity,
            active || runtime_sessions.iter().any(|session| session.active_turn),
            pending_interactions,
            accept_facts.as_ref(),
            accept_effect_live,
            crate::action::startup::plan_activity(
                &action_executions,
                &change.project_id,
                &change.id,
            ),
            change.frozen_definition.is_some(),
        );
        let pending_cleanup = authority.pending_cleanup(change_id);
        let cleanup_progress = pending_cleanup
            .or_else(|| authority.retained_workspace_cleanup(change_id))
            .cloned();
        let mut capabilities = apply_lifecycle_fences(
            &state,
            &integrity,
            pending_cleanup.map(|p| p.kind),
            accept_facts
                .as_ref()
                .is_some_and(|facts| facts.effects_complete),
        );
        apply_workspace_recovery_fence(&change, &effect_receipts, &mut capabilities);
        if change.stage == Stage::Running {
            capabilities.request_ready = request_ready_capability(
                &change,
                attempt.as_ref(),
                &authority,
                action_executions
                    .iter()
                    .filter(|action| {
                        action.kind == ActionKey::ImplementChange
                            && action.status == ActionStatus::Active
                    })
                    .map(|action| action.id.as_str().to_owned())
                    .collect(),
            );
        }
        Self {
            attempt,
            sessions: runtime_sessions,
            human_decisions: authority.decision_records(&change, actions),
            rework_context: crate::rework_context::ReworkContext::build(
                &change, authority, actions, evidence, candidates,
            ),
            action_executions,
            evidence: evidence.evidence_for_change(project_id, change_id),
            evidence_bindings: evidence.bindings_for_change(project_id, change_id),
            candidates: candidates.candidates_for_change(project_id, change_id),
            candidate_gate_results: candidate_gates.results_for_change(project_id, change_id),
            accept_progress,
            accept_execution: None,
            cleanup_progress,
            effect_receipts,
            change,
            integrity,
            state,
            capabilities,
        }
    }

    pub fn workspace_recovery_admission(&self) -> CapabilityDecision {
        let capabilities = apply_lifecycle_fences(
            &self.state,
            &self.integrity,
            self.cleanup_progress
                .as_ref()
                .filter(|p| p.result.is_none())
                .map(|p| p.kind),
            self.accept_progress
                .as_ref()
                .is_some_and(AcceptProgress::external_effects_complete),
        );
        match self.change.stage {
            Stage::Running => capabilities.resume,
            Stage::Ready => capabilities.rework,
            _ => CapabilityDecision::NotApplicable,
        }
    }

    pub fn active_implementation(&self) -> Option<&ActionExecution> {
        if self.cleanup_progress.is_some() || !self.integrity.is_healthy() {
            return None;
        }
        self.action_executions.iter().find(|execution| {
            execution.kind == ActionKey::ImplementChange && execution.status == ActionStatus::Active
        })
    }
}

pub fn accept_progress_governs(progress: &AcceptProgress, change: &ChangeRecord) -> bool {
    match progress.presented_basis.as_ref() {
        Some(basis) => change.candidate_basis.as_deref() == Some(basis.candidate_basis.as_str()),
        None => progress.revision == change.revision,
    }
}

#[cfg(test)]
mod tests;

pub(crate) fn attempt_violations(
    change: &ChangeRecord,
    attempt: Option<&AttemptRecord>,
) -> Vec<ChangeRuntimeViolation> {
    let mut violations = Vec::new();
    if matches!(change.stage, Stage::Running | Stage::Ready) && change.attempt_id.is_none() {
        violations.push(ChangeRuntimeViolation::RequiredAttemptMissing {
            stage: change.stage,
        });
    }
    if let Some(id) = &change.attempt_id {
        if let Some(attempt) = attempt {
            if attempt.project_id != change.project_id {
                violations.push(ChangeRuntimeViolation::AttemptProjectMismatch {
                    attempt_id: attempt.id.clone(),
                });
            }
            if attempt.change_id != change.id {
                violations.push(ChangeRuntimeViolation::AttemptChangeMismatch {
                    attempt_id: attempt.id.clone(),
                });
            }
            if attempt.workspace_id != change.workspace.id {
                violations.push(ChangeRuntimeViolation::AttemptWorkspaceMismatch {
                    attempt_id: attempt.id.clone(),
                });
            }
            if matches!(change.stage, Stage::Running | Stage::Ready)
                && attempt.state != AttemptState::Bound
            {
                violations.push(ChangeRuntimeViolation::AttemptNotBound {
                    attempt_id: attempt.id.clone(),
                    state: attempt.state,
                });
            }
        } else {
            violations.push(ChangeRuntimeViolation::MissingAttempt {
                attempt_id: id.clone(),
            });
        }
    }
    violations
}

pub(crate) fn implementation_violations(
    change: &ChangeRecord,
    active_ids: Vec<String>,
) -> Vec<ChangeRuntimeViolation> {
    let mut violations = Vec::new();
    let count = active_ids.len();
    if count > 1 {
        violations.push(ChangeRuntimeViolation::MultipleActiveImplementations {
            execution_ids: active_ids,
        });
    }
    match (change.stage, change.execution_state) {
        (Stage::Running, ExecutionState::Active | ExecutionState::Idle) => {}
        (_, ExecutionState::Idle) if count == 1 => {
            violations.push(ChangeRuntimeViolation::ActiveImplementationOutsideRunning)
        }
        (_, ExecutionState::Idle) => {}
        _ => violations.push(ChangeRuntimeViolation::ExecutionStateOutsideRunning {
            stage: change.stage,
            execution_state: change.execution_state,
        }),
    }
    violations
}

fn apply_lifecycle_fences(
    state: &ChangeRuntimeState,
    integrity: &ChangeRuntimeIntegrity,
    cleanup: Option<crate::authority::cleanup::CleanupKind>,
    accept_effects_complete: bool,
) -> ChangeRuntimeCapabilities {
    let mut capabilities = derive_runtime_capabilities(state, integrity);
    if let Some(kind) = cleanup {
        return ChangeRuntimeCapabilities::during_cleanup(kind, capabilities.stop);
    }
    if accept_effects_complete
        && capabilities.recover_accept == CapabilityDecision::Allowed
        && matches!(
            state,
            ChangeRuntimeState::Ready {
                acceptance: ReadyRuntimeActivity::Recoverable { .. }
            }
        )
    {
        let blocked = CapabilityDecision::Blocked {
            reason: ChangeRuntimeBlocker::AcceptRecoveryRequired,
        };
        capabilities.accept = blocked;
        capabilities.rework = blocked;
    }
    capabilities
}

fn apply_workspace_recovery_fence(
    change: &ChangeRecord,
    receipts: &[EffectReceipt],
    capabilities: &mut ChangeRuntimeCapabilities,
) {
    let blocked = !matches!(
        crate::authority::pending_workspace_recovery_for(change, receipts.iter()),
        Ok(None)
    );
    apply_workspace_recovery_blocker(blocked, capabilities);
}

fn apply_workspace_recovery_blocker(blocked: bool, capabilities: &mut ChangeRuntimeCapabilities) {
    if blocked {
        for admission in [
            &mut capabilities.resume,
            &mut capabilities.begin_implementation,
            &mut capabilities.request_ready,
        ] {
            if matches!(
                admission,
                CapabilityDecision::Allowed | CapabilityDecision::Satisfied
            ) {
                *admission = CapabilityDecision::Blocked {
                    reason: ChangeRuntimeBlocker::WorkspaceRecoveryRequired,
                };
            }
        }
    }
}

pub(crate) fn interpret_list(
    change: &ChangeRecord,
    attempt: Option<&AttemptRecord>,
    active_session_ids: Vec<crate::session::SessionId>,
    pending_interactions: Vec<String>,
    active_ids: Vec<String>,
    mut receipt_violations: Vec<ChangeRuntimeViolation>,
    accept: Option<&AcceptRuntimeFacts>,
    accept_effect_live: bool,
    cleanup: Option<crate::authority::cleanup::CleanupKind>,
    workspace_recovery_blocked: bool,
    startup_actions: &[ActionExecution],
    has_frozen_definition: bool,
) -> (
    ChangeRuntimeState,
    ChangeRuntimeIntegrity,
    ChangeRuntimeCapabilities,
) {
    let mut violations = attempt_violations(change, attempt);
    violations.extend(implementation_violations(change, active_ids));
    violations.append(&mut receipt_violations);
    let integrity = if violations.is_empty() {
        ChangeRuntimeIntegrity::Healthy
    } else {
        ChangeRuntimeIntegrity::Inconsistent(violations)
    };
    let state = derive_runtime_state(
        change,
        &integrity,
        !active_session_ids.is_empty(),
        pending_interactions,
        accept,
        accept_effect_live,
        crate::action::startup::plan_activity(startup_actions, &change.project_id, &change.id),
        has_frozen_definition,
    );
    let mut capabilities = apply_lifecycle_fences(
        &state,
        &integrity,
        cleanup,
        accept.is_some_and(|facts| facts.effects_complete),
    );
    apply_workspace_recovery_blocker(workspace_recovery_blocked, &mut capabilities);
    (state, integrity, capabilities)
}
