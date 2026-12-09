use super::candidates::{CandidateScope, PreparedDraftCandidate, prepared_candidate};
use super::*;
use crate::authority::Stage;
use crate::orchestration::queue::{self, QueueKey};
use crate::orchestration::queue_move;
use rusqlite::OptionalExtension;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdvanceObservation {
    /// The object already owns a current managed task or live execution.
    Attached,
    /// A qualified Draft is ready for the observer to resolve its exact commit.
    Start(PreparedDraftCandidate),
    /// A Running or Ready object can be included as a managed task without a new start.
    Adopt,
    /// The object is a valid top-level object but has nothing to advance right now.
    Unavailable,
}

#[derive(Debug, Clone)]
pub struct AdvanceReceipt {
    pub admitted: bool,
    pub attached: bool,
    pub operation: Option<AdmittedOperation>,
}

impl AdvanceReceipt {
    fn unchanged() -> Self {
        Self {
            admitted: false,
            attached: false,
            operation: None,
        }
    }
}

fn is_member(db: &Connection, change: &str) -> Result<bool, AuthorityError> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM initiative_membership WHERE change_id=?1)",
        [change],
        |row| row.get(0),
    )
    .map_err(error)
}

fn stage_of(db: &Connection, change: &str) -> Result<Option<Stage>, AuthorityError> {
    let raw: Option<String> = db
        .query_row("SELECT stage FROM changes WHERE id=?1", [change], |row| {
            row.get(0)
        })
        .optional()
        .map_err(error)?;
    raw.map(|stage| serde_json::from_value(serde_json::Value::String(stage)).map_err(error))
        .transpose()
}

fn object<'a>(
    objects: &'a [crate::orchestration::ProjectQueueObject],
    kind: QueueObjectKind,
    id: &str,
) -> Result<&'a crate::orchestration::ProjectQueueObject, AuthorityError> {
    objects
        .iter()
        .find(|object| object.kind == kind && object.id == id)
        .ok_or_else(|| error("Only an active top-level orchestration object can advance"))
}

fn candidate_scope<'a>(kind: QueueObjectKind, id: &'a str) -> CandidateScope<'a> {
    match kind {
        QueueObjectKind::Change => CandidateScope::Change(id),
        QueueObjectKind::Initiative => CandidateScope::Initiative(id),
    }
}

/// Reads whether the requested object can advance without committing anything.
pub(super) fn observe_advance(
    db: &Connection,
    project: &ProjectId,
    kind: QueueObjectKind,
    id: &str,
) -> Result<AdvanceObservation, AuthorityError> {
    {
        let objects = queue::read(db, project).map_err(error)?;
        let object = object(&objects, kind, id)?;
        let snapshot = super::projection::snapshot(db, project)?;
        if kind == QueueObjectKind::Change
            && snapshot
                .current_subscription(&ChangeId::from(id.to_owned()))
                .is_some()
        {
            return Ok(AdvanceObservation::Attached);
        }
        if object
            .members
            .iter()
            .any(|member| snapshot.current_subscription(&member.change_id).is_some())
        {
            return Ok(AdvanceObservation::Attached);
        }
        if object.advancing {
            return Err(error(
                "The object's earlier advance has not settled; read its original operation first",
            ));
        }
        match kind {
            QueueObjectKind::Change => {
                if is_member(db, id)? {
                    return Err(error(
                        "An active initiative member cannot advance independently",
                    ));
                }
                match stage_of(db, id)? {
                    Some(Stage::Draft) => {
                        Ok(prepared_candidate(db, project, CandidateScope::Change(id))?
                            .map(AdvanceObservation::Start)
                            .unwrap_or(AdvanceObservation::Unavailable))
                    }
                    Some(Stage::Running | Stage::Ready) => Ok(AdvanceObservation::Adopt),
                    _ => Ok(AdvanceObservation::Unavailable),
                }
            }
            QueueObjectKind::Initiative => {
                if !queue::active_initiative_exists(db, id).map_err(error)? {
                    return Err(error("Only an active Initiative can advance"));
                }
                Ok(
                    prepared_candidate(db, project, CandidateScope::Initiative(id))?
                        .map(AdvanceObservation::Start)
                        .unwrap_or(AdvanceObservation::Unavailable),
                )
            }
        }
    }
}

impl OrchestrationRepository<'_> {
    /// Includes the object and admits at most one manual advance under the same receipt.
    #[allow(clippy::too_many_arguments)]
    pub fn commit_advance(
        &mut self,
        project: &ProjectId,
        command: &str,
        kind: QueueObjectKind,
        id: &str,
        expected: Option<&PreparedDraftCandidate>,
        mut basis: serde_json::Value,
        started_at_ms: u64,
    ) -> Result<AdvanceReceipt, AuthorityError> {
        if command.trim().is_empty() {
            return Err(error("Advance requires a command identity"));
        }
        self.mutate_orchestration(project, Scope::Project, |db, state| {
            if let Some(operation) = state.operations.iter().find(|current| current.id == command) {
                if operation.kind != OperationKind::Start
                    || operation.basis.get("manualAdvance").and_then(serde_json::Value::as_bool)
                        != Some(true)
                {
                    return Err(error("Advance command identity changed its original payload"));
                }
                return Ok(AdvanceReceipt {
                    admitted: true,
                    attached: true,
                    operation: None,
                });
            }
            let objects = queue::read(db, project).map_err(error)?;
            let object = object(&objects, kind, id)?;
            if object.advancing {
                return Err(error(
                    "The object's earlier advance has not settled; read its original operation first",
                ));
            }
            let key = QueueKey {
                kind,
                id: id.to_owned(),
            };
            if object.zone == crate::orchestration::QueueZone::Outside
                || object.zone == crate::orchestration::QueueZone::Waiting
            {
                queue_move::include(db, project, &key).map_err(error)?;
            }
            let Some(expected) = expected else {
                return adopt_existing(db, project, command, kind, id, started_at_ms, state);
            };
            let selected = prepared_candidate(db, project, candidate_scope(kind, id))?;
            if selected.as_ref() != Some(expected) {
                state.rebalance();
                return Ok(AdvanceReceipt::unchanged());
            }
            let Some(candidate) = selected else {
                state.rebalance();
                return Ok(AdvanceReceipt::unchanged());
            };
            if state
                .subscriptions
                .iter()
                .any(|subscription| subscription.change_id == candidate.id && subscription.current())
            {
                state.rebalance();
                return Ok(AdvanceReceipt {
                    admitted: true,
                    attached: true,
                    operation: None,
                });
            }
            if let Some(initiative) = &candidate.initiative {
                let fields = basis
                    .as_object_mut()
                    .ok_or_else(|| error("Start basis must contain its exact commit and revision"))?;
                fields.insert(
                    "initiative".to_owned(),
                    serde_json::to_value(initiative).map_err(error)?,
                );
                fields.insert(
                    "preparedMarkerId".to_owned(),
                    serde_json::Value::String(candidate.marker.operation_id.clone()),
                );
                fields.insert(
                    "initiativeStartKey".to_owned(),
                    serde_json::to_value(candidate.initiative_start_key()?).map_err(error)?,
                );
            }
            let temporary = state.backpressure
                || state.work_count() >= state.configuration.work_limit as usize;
            basis["temporary"] = serde_json::Value::Bool(temporary);
            basis["manualAdvance"] = serde_json::Value::Bool(true);
            let previous_subscription_id: Option<String> = db
                .query_row(
                    "SELECT id FROM orchestration_subscriptions
                     WHERE project_id=?1 AND change_id=?2 ORDER BY rowid DESC LIMIT 1",
                    (project.as_str(), candidate.id.as_str()),
                    |row| row.get(0),
                )
                .optional()
                .map_err(error)?;
            let source = OperationSource::Human {
                command_id: command.into(),
                started_at_ms,
                reason: "manualAdvance".into(),
            };
            let subscription = OrchestrationSubscription {
                id: command.into(),
                project_id: project.clone(),
                change_id: candidate.id.clone(),
                source: OrchestrationSource::manual_adoption(
                    command.into(),
                    started_at_ms,
                    previous_subscription_id,
                ),
                group: Group::Work,
                waiting_reason: None,
                acceptance_wait: None,
                active_operation_id: Some(command.into()),
                last_operation_id: Some(command.into()),
                continue_intents: Vec::new(),
                handed_over: false,
                settled_reason: None,
                auto_advance: crate::orchestration::AutoAdvance::default(),
            };
            let operation = OrchestrationOperation {
                id: command.into(),
                subscription_id: subscription.id.clone(),
                kind: OperationKind::Start,
                state: OperationState::Recorded,
                source,
                basis,
                result: None,
            };
            queue::consume_admission(
                db,
                project,
                &candidate.id,
                candidate
                    .initiative
                    .as_ref()
                    .map(|initiative| initiative.initiative_id.as_str()),
            )
            .map_err(error)?;
            state.subscriptions.push(subscription);
            state.operations.push(operation.clone());
            state.rebalance();
            Ok(AdvanceReceipt {
                admitted: true,
                attached: false,
                operation: Some(AdmittedOperation {
                    project: project.clone(),
                    change: candidate.id,
                    operation,
                }),
            })
        })
    }
}

/// Includes a Running or Ready object as a managed task when a normal work slot is free.
fn adopt_existing(
    db: &Connection,
    project: &ProjectId,
    command: &str,
    kind: QueueObjectKind,
    id: &str,
    started_at_ms: u64,
    state: &mut OrchestrationSnapshot,
) -> Result<AdvanceReceipt, AuthorityError> {
    let change = match kind {
        QueueObjectKind::Change => ChangeId::from(id.to_owned()),
        QueueObjectKind::Initiative => {
            state.rebalance();
            return Ok(AdvanceReceipt::unchanged());
        }
    };
    if !matches!(stage_of(db, id)?, Some(Stage::Running | Stage::Ready)) {
        state.rebalance();
        return Ok(AdvanceReceipt::unchanged());
    }
    if state
        .subscriptions
        .iter()
        .any(|subscription| subscription.change_id == change && subscription.current())
    {
        queue::consume_admission(db, project, &change, None).map_err(error)?;
        state.rebalance();
        return Ok(AdvanceReceipt {
            admitted: true,
            attached: true,
            operation: None,
        });
    }
    if state.backpressure || state.work_count() >= state.configuration.work_limit as usize {
        state.rebalance();
        return Ok(AdvanceReceipt::unchanged());
    }
    queue::consume_admission(db, project, &change, None).map_err(error)?;
    let subscription = OrchestrationSubscription {
        id: command.into(),
        project_id: project.clone(),
        change_id: change,
        source: OrchestrationSource::manual_adoption(command.into(), started_at_ms, None),
        group: Group::Work,
        waiting_reason: None,
        acceptance_wait: None,
        active_operation_id: None,
        last_operation_id: None,
        continue_intents: Vec::new(),
        handed_over: false,
        settled_reason: None,
        auto_advance: crate::orchestration::AutoAdvance::default(),
    };
    state.subscriptions.push(subscription);
    state.rebalance();
    Ok(AdvanceReceipt {
        admitted: true,
        attached: true,
        operation: None,
    })
}
