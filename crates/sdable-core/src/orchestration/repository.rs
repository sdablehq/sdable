use super::*;
use crate::{
    authority::AuthorityError,
    authority_storage::{AuthorityRepository, error},
    error::ErrorInput,
};
use projection::{Scope, encode, load, prepared_selection, save_changes, snapshot};
use rusqlite::Connection;
mod adoption;
mod advance;
pub use advance::{AdvanceObservation, AdvanceReceipt};
mod candidates;
pub use candidates::PreparedDraftCandidate;
mod human_start;
mod projection;
mod queue;
mod read;

fn initiative_start_block(operation: &OrchestrationOperation) -> Option<String> {
    let checks = operation.result.as_ref()?.get("checks")?.as_array()?;
    let check = checks
        .iter()
        .find(|check| check["id"] == crate::action::startup::DRAFT_OPENSPEC_CHECK)?;
    let conclusion = check.get("state")?.get("conclusion")?;
    if conclusion["kind"] != "blocked" {
        return None;
    }
    conclusion["reason"]["code"].as_str().map(str::to_owned)
}

pub(crate) fn withdraw_initiative_authorization(
    db: &Connection,
    project: &ProjectId,
    initiative: &str,
) -> Result<(), AuthorityError> {
    OrchestrationRepository::mutate_state(db, project, Scope::Project, |db, state| {
        let starts = db
            .prepare(
                "SELECT s.id FROM orchestration_subscriptions s
             JOIN orchestration_operations o ON o.id=s.id
             WHERE s.project_id=?1 AND s.active=1
               AND json_extract(o.record_json,'$.basis.initiative.initiativeId')=?2",
            )
            .map_err(error)?
            .query_map((project.as_str(), initiative), |row| {
                row.get::<_, String>(0)
            })
            .map_err(error)?
            .collect::<Result<std::collections::BTreeSet<_>, _>>()
            .map_err(error)?;
        for task in state
            .subscriptions
            .iter_mut()
            .filter(|task| task.current() && starts.contains(task.id.as_str()))
        {
            task.handed_over = true;
            if task.active_operation_id.is_none() {
                task.settle("initiativeAbandoned".to_owned(), false);
            }
        }
        state.rebalance();
        Ok(())
    })
}

pub struct OrchestrationRepository<'a> {
    authority: &'a mut AuthorityRepository,
}
impl AuthorityRepository {
    pub fn orchestration(&mut self) -> OrchestrationRepository<'_> {
        OrchestrationRepository { authority: self }
    }
}
impl OrchestrationRepository<'_> {
    fn mutate_orchestration<T>(
        &mut self,
        project: &ProjectId,
        scope: Scope<'_>,
        f: impl FnOnce(&Connection, &mut OrchestrationSnapshot) -> Result<T, AuthorityError>,
    ) -> Result<T, AuthorityError> {
        let tx = self
            .authority
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        let result = Self::mutate_state(&tx, project, scope, f)?;
        tx.commit().map_err(error)?;
        Ok(result)
    }

    fn mutate_state<T>(
        db: &Connection,
        project: &ProjectId,
        scope: Scope<'_>,
        f: impl FnOnce(&Connection, &mut OrchestrationSnapshot) -> Result<T, AuthorityError>,
    ) -> Result<T, AuthorityError> {
        let original = load(db, project, scope)?;
        let mut state = original.clone();
        let result = f(db, &mut state)?;
        if original != state {
            state.configuration.revision += 1;
            save_changes(db, &original, &state)?;
        }
        Ok(result)
    }

    pub fn configure_orchestration(
        &mut self,
        project: &ProjectId,
        revision: u64,
        work: u32,
        blocked: u32,
    ) -> Result<(), AuthorityError> {
        self.configure_delivery(project, revision, work, blocked, None)
    }

    pub fn configure_delivery(
        &mut self,
        project: &ProjectId,
        revision: u64,
        work: u32,
        blocked: u32,
        wait_for_human: Option<bool>,
    ) -> Result<(), AuthorityError> {
        self.mutate_orchestration(project, Scope::Configuration, |db, s| {
            if s.configuration.revision != revision {
                return Err(AuthorityError::StaleRevision {
                    expected: revision,
                    actual: s.configuration.revision,
                });
            }
            let (occupied_work, occupied_blocked) = projection::capacity_occupancy(db, project)?;
            if work == 0 || occupied_work > work || occupied_blocked > blocked {
                return Err(error(ErrorInput::message(format!(
                    "Capacity must cover current occupancy: work={occupied_work}, blocked={occupied_blocked}"
                ))));
            }
            s.configuration.work_limit = work;
            s.configuration.blocked_limit = blocked;
            if let Some(wait)=wait_for_human {s.configuration.wait_for_human=wait;}
            Ok(())
        })
    }
    pub fn play_orchestration(
        &mut self,
        project: &ProjectId,
        revision: u64,
        authorization: Delegation,
    ) -> Result<(), AuthorityError> {
        self.mutate_orchestration(project, Scope::Configuration, |db, s| {
            if s.configuration.revision != revision {
                return Err(AuthorityError::StaleRevision {
                    expected: revision,
                    actual: s.configuration.revision,
                });
            }
            if !authorization.is_current() {
                return Err(error("Orchestration policy must be explicitly confirmed"));
            }
            db.execute(
                "INSERT INTO orchestration_authorizations VALUES(?1,?2,?3)",
                (&authorization.id, project.as_str(), encode(&authorization)?),
            )
            .map_err(error)?;
            s.configuration.authorization = Some(authorization);
            Ok(())
        })
    }
    pub fn prepare_after_restart(&mut self, project: &ProjectId) -> Result<(), AuthorityError> {
        self.mutate_orchestration(project, Scope::Project, |_, snapshot| {
            for subscription in &mut snapshot.subscriptions {
                if let Some(id) = &subscription.active_operation_id
                    && snapshot.operations.iter().any(|operation| {
                        &operation.id == id
                            && operation.subscription_id == subscription.id
                            && matches!(
                                operation.kind,
                                OperationKind::Advance | OperationKind::Continue
                            )
                    })
                {
                    subscription.active_operation_id = None;
                }
            }
            Ok(())
        })
    }

    pub fn admit_next_prepared(
        &mut self,
        project: &ProjectId,
        command: &str,
        basis_for: impl FnOnce(&crate::authority::ChangeRecord) -> Result<serde_json::Value, ErrorInput>,
    ) -> Result<Option<AdmittedOperation>, AuthorityError> {
        let selected = {
            let tx = crate::project_storage::read_transaction(&self.authority.db).map_err(error)?;
            let mut state = snapshot(&tx, project)?;
            state.rebalance();
            let selected = prepared_selection(&tx, project, &state)?
                .map(|selected| {
                    let change = crate::authority_storage::read::project_change(
                        &tx,
                        selected.candidate.id.as_str(),
                    )?
                    .ok_or_else(|| error("Selected Draft disappeared"))?;
                    let change: crate::authority::ChangeRecord =
                        serde_json::from_value(change).map_err(error)?;
                    Ok::<_, AuthorityError>((selected, change))
                })
                .transpose()?;
            tx.commit().map_err(error)?;
            selected
        };
        let Some((selected, change)) = selected else {
            return self.mutate_orchestration(project, Scope::Project, |_, state| {
                state.rebalance();
                Ok(None)
            });
        };
        let basis = basis_for(&change).map_err(error)?;
        self.admit_selected(
            project,
            command,
            &selected.candidate,
            Some(&selected.authorization),
            basis,
        )
    }

    pub fn admit_next_prepared_with_basis(
        &mut self,
        project: &ProjectId,
        command: &str,
        expected: &PreparedDraftCandidate,
        basis: serde_json::Value,
    ) -> Result<Option<AdmittedOperation>, AuthorityError> {
        self.admit_selected(project, command, expected, None, basis)
    }

    fn admit_selected(
        &mut self,
        project: &ProjectId,
        command: &str,
        expected: &PreparedDraftCandidate,
        expected_authorization: Option<&Delegation>,
        mut basis: serde_json::Value,
    ) -> Result<Option<AdmittedOperation>, AuthorityError> {
        self.mutate_orchestration(project, Scope::Project, |db, state| {
            state.rebalance();
            let Some(selected) = prepared_selection(db, project, state)? else {
                return Ok(None);
            };
            if &selected.candidate != expected
                || expected_authorization
                    .is_some_and(|expected| expected != &selected.authorization)
            {
                return Ok(None);
            }
            let change =
                crate::authority_storage::read::project_change(db, selected.candidate.id.as_str())?
                    .ok_or_else(|| error("Prepared Draft disappeared before admission"))?;
            let change: crate::authority::ChangeRecord =
                serde_json::from_value(change).map_err(error)?;
            if let (Some(documents), Some(fingerprint)) = (
                change.definition_documents.as_ref(),
                change.definition_fingerprint.as_deref(),
            ) && crate::authority::definition_documents_fingerprint(documents) != fingerprint
            {
                return Err(error(
                    "Prepared Draft Definition fingerprint does not match its documents",
                ));
            }
            if !crate::authority::first_start_qualified(&change) {
                return Ok(None);
            }
            if let Some(initiative) = &selected.candidate.initiative {
                let fields = basis.as_object_mut().ok_or_else(|| {
                    error("Start basis must contain its exact commit and revision")
                })?;
                fields.insert(
                    "initiative".to_owned(),
                    serde_json::to_value(initiative).map_err(error)?,
                );
                fields.insert(
                    "preparedMarkerId".to_owned(),
                    serde_json::Value::String(selected.candidate.marker.operation_id.clone()),
                );
                fields.insert(
                    "initiativeStartKey".to_owned(),
                    serde_json::to_value(selected.candidate.initiative_start_key()?)
                        .map_err(error)?,
                );
            }
            crate::orchestration::queue::consume_admission(
                db,
                project,
                &selected.candidate.id,
                selected
                    .candidate
                    .initiative
                    .as_ref()
                    .map(|initiative| initiative.initiative_id.as_str()),
            )
            .map_err(error)?;
            let subscription = OrchestrationSubscription {
                id: command.into(),
                project_id: project.clone(),
                change_id: selected.candidate.id.clone(),
                source: OrchestrationSource::prepared_marker(selected.candidate.source_key()?),
                group: Group::Work,
                waiting_reason: None,
                acceptance_wait: None,
                active_operation_id: Some(command.into()),
                last_operation_id: Some(command.into()),
                continue_intents: Vec::new(),
                handed_over: false,
                settled_reason: None,
                auto_advance: AutoAdvance::default(),
            };
            let operation = OrchestrationOperation {
                id: command.into(),
                subscription_id: subscription.id.clone(),
                kind: OperationKind::Start,
                state: OperationState::Recorded,
                source: OperationSource::Delegation {
                    authorization: selected.authorization,
                },
                basis,
                result: None,
            };
            state.subscriptions.push(subscription);
            state.operations.push(operation.clone());
            Ok(Some(AdmittedOperation {
                project: project.clone(),
                change: selected.candidate.id,
                operation,
            }))
        })
    }

    pub fn settle_orchestration_operation(
        &mut self,
        project: &ProjectId,
        id: &str,
        state: OperationState,
        result: Option<serde_json::Value>,
    ) -> Result<(), AuthorityError> {
        let tx = self
            .authority
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        let (mut operation, attached) = projection::operation_for_settlement(&tx, project, id)?;
        if !attached || !operation.state.unsettled() {
            if operation.state != state || operation.result != result {
                return Err(error("Settled operation cannot be rewritten"));
            }
        } else if operation.kind == OperationKind::HumanStart {
            if operation.state != state || operation.result != result {
                operation.state = state;
                operation.result = result;
                let mut configuration = projection::read_config(&tx, project)?;
                configuration.revision += 1;
                projection::save_config(&tx, &configuration)?;
                projection::save_operation(&tx, &operation)?;
            }
        } else {
            Self::mutate_state(&tx, project, Scope::Project, |_, current| {
                operation.state = state;
                operation.result = result;
                let subscription_id = operation.subscription_id.clone();
                let initiative_block = (state == OperationState::Failed
                    && operation.basis.get("initiative").is_some()
                    && operation.kind == OperationKind::Start)
                    .then(|| initiative_start_block(&operation))
                    .flatten();
                let stored = current
                    .operations
                    .iter_mut()
                    .find(|stored| stored.id == id)
                    .ok_or_else(|| error("Original orchestration operation missing"))?;
                *stored = operation;
                if !state.unsettled() {
                    let subscription = current
                        .subscriptions
                        .iter_mut()
                        .find(|subscription| subscription.id == subscription_id)
                        .ok_or_else(|| error("Original subscription missing"))?;
                    subscription.active_operation_id = None;
                    if let Some(reason) = initiative_block {
                        subscription.settle(reason, false);
                    } else if state == OperationState::Failed {
                        subscription.waiting_reason = Some("operationFailed".into());
                    }
                }
                current.rebalance();
                Ok(())
            })?;
        }
        tx.commit().map_err(error)?;
        Ok(())
    }
    pub fn update_orchestration_subscription(
        &mut self,
        project: &ProjectId,
        id: &str,
        waiting: Option<String>,
        terminal: Option<String>,
        active: bool,
    ) -> Result<bool, AuthorityError> {
        self.mutate_orchestration(project, Scope::Project, |_, s| {
            let before = s.subscriptions.clone();
            let retain_history = terminal.is_some() && s.retains_human_start_history(id);
            if s.has_active_human_start(id) {
                return Ok(false);
            }
            let subscription = s
                .subscriptions
                .iter_mut()
                .find(|subscription| subscription.id == id)
                .ok_or_else(|| error("Original subscription missing"))?;
            if subscription.active_operation_id.is_some() || (active && !subscription.handed_over) {
                subscription.waiting_reason = None;
            } else if let Some(reason) = terminal {
                let preserve_group =
                    retain_history && !subscription.handed_over && reason != "deleted";
                subscription.settle(reason, preserve_group);
            } else if subscription.handed_over {
                subscription.settle("humanTakeover".into(), false);
            } else {
                subscription.waiting_reason = waiting;
            }
            s.rebalance();
            Ok(before != s.subscriptions)
        })
    }
    pub fn handover_orchestration(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<(), AuthorityError> {
        self.mutate_orchestration(project, Scope::CurrentChange(change), |_, s| {
            let subscription = s
                .subscriptions
                .iter_mut()
                .find(|subscription| &subscription.change_id == change && subscription.current())
                .ok_or_else(|| error("No current managed subscription to hand over"))?;
            subscription.handed_over = true;
            Ok(())
        })
    }
    pub fn admit_orchestration_operation(
        &mut self,
        project: &ProjectId,
        subscription_id: &str,
        id: &str,
        kind: OperationKind,
        basis: serde_json::Value,
    ) -> Result<Option<AdmittedOperation>, AuthorityError> {
        self.mutate_orchestration(project, Scope::Subscription(subscription_id), |_, s| {
            if s.configuration.wait_for_human {return Ok(None);}
            let Some(authorization) = s.configuration.valid_authorization().cloned() else {
                return Ok(None);
            };
            let Some(subscription) = s
                .subscriptions
                .iter_mut()
                .find(|subscription| subscription.id == subscription_id)
            else {
                return Ok(None);
            };
            if subscription.handed_over
                || subscription.group != Group::Work
                || subscription.active_operation_id.is_some()
            {
                return Ok(None);
            }
            if !matches!(kind, OperationKind::PrepareAccept | OperationKind::Accept) {
                return Err(error("Only acceptance operations are admitted here; Start requires Draft reservation and HumanStart requires explicit Change play"));
            }
            subscription.active_operation_id = Some(id.into());
            subscription.last_operation_id = Some(id.into());
            subscription.waiting_reason = None;
            let change = subscription.change_id.clone();
            let operation = OrchestrationOperation {
                id: id.into(),
                subscription_id: subscription_id.into(),
                kind,
                state: OperationState::Recorded,
                source: OperationSource::Delegation { authorization },
                basis,
                result: None,
            };
            s.operations.push(operation.clone());
            Ok(Some(AdmittedOperation {
                project: project.clone(),
                change,
                operation,
            }))
        })
    }
}

impl OrchestrationRepository<'_> {
    pub fn record_orchestration_preflight(
        &mut self,
        project: &ProjectId,
        subscription_id: &str,
        preflight: crate::acceptance::AcceptPreflight,
    ) -> Result<bool, AuthorityError> {
        self.mutate_orchestration(project, Scope::Project, |_, s| {
            let before = s.subscriptions.clone();
            let preserve_wait = s.has_active_human_start(subscription_id);
            let subscription = s
                .subscriptions
                .iter_mut()
                .find(|subscription| subscription.id == subscription_id)
                .ok_or_else(|| error("Original subscription missing"))?;
            if preflight.project_id != *project || preflight.change_id != subscription.change_id {
                return Err(AuthorityError::ProjectMismatch);
            }
            if preserve_wait {
                return Ok(false);
            }
            let shared_busy = !preflight.blockers.is_empty()
                && preflight.blockers.iter().all(|b| {
                    matches!(
                        b,
                        crate::acceptance::AcceptPreflightBlocker::WriterBusy
                            | crate::acceptance::AcceptPreflightBlocker::AcceptInProgress
                    )
                });
            let failed = s.operations.iter().find(|operation| {
                subscription.last_operation_id.as_deref() == Some(operation.id.as_str())
            });
            subscription.waiting_reason = if acceptance_retry_required(failed, Some(&preflight)) {
                Some("operationFailed".into())
            } else if shared_busy
                || (preflight.eligible
                    && preflight.operation == crate::acceptance::AcceptPreflightOperation::Accept)
            {
                None
            } else {
                Some("acceptanceBlocked".into())
            };
            subscription.acceptance_wait = Some(preflight);
            s.rebalance();
            Ok(before != s.subscriptions)
        })
    }
}

#[cfg(test)]
#[path = "repository/prepared_tests.rs"]
mod prepared_tests;
