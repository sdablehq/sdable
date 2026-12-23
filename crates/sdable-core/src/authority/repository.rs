use super::*;
use crate::authority_storage::{AuthorityRepository, error, read, write};
use rusqlite::{Connection, OptionalExtension, types::Value as SqlValue};
use serde_json::Value;
mod action_recovery;
pub use action_recovery::ActionRecoveryFailure;
mod actions;
mod board_facts;
mod card;
pub use card::{
    ChangeCard, ChangeCardBatch, ChangeCardRecord, ChangeRequirementSummary, RequirementSummary,
};
mod cleanup;
mod commands;
mod created_query;
mod creation_governance;
mod definition_action;
mod definition_decisions;
mod detail;
mod evidence_review;
mod hydrate;
pub(super) use creation_governance::record_creation_governance;
mod implementation;
mod interactions;
mod lifecycle;
mod operation_reads;
pub use operation_reads::{ChatReadyBasis, DraftStartBasis, ReworkReviewBasis};
mod persist;
mod project_surface;
mod round_history;
mod round_dispatch;
mod work_round;
pub use round_history::{RoundSubmissionDisplay, WorkRoundHistory, WorkRoundHistoryItem};
mod work_round_blockers;
pub(crate) mod human_decisions;
pub use human_decisions::{HumanDecisionItem, HumanDecisionPending, HumanDecisionProjection, HumanDecisionWait};
pub use project_surface::ChangeCountProjection;
mod prepared;
mod projection;
mod proofs;
mod rail_change_page;
pub use rail_change_page::RailChangePage;
mod action_observation;
mod owner_reads;
mod range_query;
mod ready_preparation;
mod terminal_capture;
mod work;
pub use work::CommittedTurnReceipt;
pub use detail::RecordedProofs;
pub use owner_reads::ReviewFacts;
mod workspace_recovery;
pub use range_query::{ChangeListQuery, ChangeQueryPage};
mod queries;
pub use projection::{ChangeListProjection, ChangeListRecord, ChangeSummaryBatch};
pub use queries::{
    ChangeLifecycleObservation, DefinitionRevisionReview,
};

impl AuthorityRepository {
    pub fn with_read_snapshot<T>(
        &self,
        read: impl FnOnce(&Self) -> Result<T, crate::error::ErrorInput>,
    ) -> Result<T, crate::error::ErrorInput> {
        let snapshot = crate::project_storage::read_transaction(&self.db).map_err(error)?;
        let result = read(self)?;
        snapshot.commit().map_err(error)?;
        Ok(result)
    }

    pub fn with_ordered_read_snapshot_locked<T>(
        &self,
        snapshot_order: &std::sync::Mutex<()>,
        next_order: impl FnOnce() -> u64,
        read: impl FnOnce(&Self, u64) -> Result<T, crate::error::ErrorInput>,
    ) -> Result<T, crate::error::ErrorInput> {
        let start = snapshot_order
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let tx = crate::project_storage::read_transaction(&self.db)
            .map_err(crate::error::ErrorInput::from)?;
        tx.query_row("SELECT count(*) FROM sqlite_master", [], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(crate::error::ErrorInput::from)?;
        let revision = next_order();
        drop(start);
        let result = read(self, revision)?;
        tx.commit().map_err(crate::error::ErrorInput::from)?;
        Ok(result)
    }

    pub(crate) fn verify_project_owner(
        &self,
        project: &ProjectId,
    ) -> Result<(), crate::error::ErrorInput> {
        if self.project_owner.as_ref() == Some(project) {
            Ok(())
        } else {
            Err(crate::error::ErrorInput::source(
                crate::project_storage::ProjectStorageError::Conflict(
                    "Project query does not match its database owner".into(),
                ),
            ))
        }
    }

    pub fn session_summary_source<'a>(
        &'a self,
        project: &'a ProjectId,
    ) -> impl crate::session::SessionSummarySource + 'a {
        struct Source<'a>(&'a AuthorityRepository, &'a ProjectId);
        impl crate::session::SessionSummarySource for Source<'_> {
            fn has_established_change_session(
                &self,
                _project: &ProjectId,
                change: &ChangeId,
            ) -> Result<bool, crate::error::ErrorInput> {
                self.0.verify_project_owner(self.1)?;
                crate::session::SessionStore::has_established_change_session_in(&self.0.db, change)
                    .map_err(crate::error::ErrorInput::source)
            }

            fn read_change_activity(
                &self,
                _project: &ProjectId,
                ids: &[ChangeId],
                scope: crate::session::ChangeSessionRead,
            ) -> Result<crate::session::ChangeSessionFacts, crate::error::ErrorInput> {
                self.0.verify_project_owner(self.1)?;
                crate::session::SessionStore::read_change_activity_in(&self.0.db, ids, scope)
                    .map_err(crate::error::ErrorInput::source)
            }
        }
        Source(self, project)
    }

    pub fn project_session_list(
        &self,
        project: &ProjectId,
        cursor: Option<&crate::session::SessionNavigationCursor>,
    ) -> Result<crate::session::ProjectSessionListPage, crate::error::ErrorInput> {
        self.verify_project_owner(project)?;
        crate::session::SessionStore::project_session_list_in(&self.db, project, cursor)
            .map_err(crate::error::ErrorInput::source)
    }

    pub fn read_session_scope(
        &self,
        project: &ProjectId,
        scope: &crate::session::SessionReadScope,
    ) -> Result<crate::session::SessionStore, crate::error::ErrorInput> {
        self.verify_project_owner(project)?;
        crate::session::SessionStore::read_owner_verified_scope_in(&self.db, project, scope)
            .map_err(crate::error::ErrorInput::source)
    }

    pub fn change_snapshot(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<AuthorityStore, AuthorityError> {
        let tx = crate::project_storage::read_transaction(&self.db).map_err(error)?;
        let snapshot = hydrate::change(&tx, project, id, &[], &[])?;
        tx.commit().map_err(error)?;
        Ok(snapshot)
    }

    pub fn change(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<ChangeRecord, AuthorityError> {
        let tx = crate::project_storage::read_transaction(&self.db).map_err(error)?;
        let change: ChangeRecord = serde_json::from_value(
            read::project_change(&tx, id.as_str())?
                .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()))?,
        )
        .map_err(error)?;
        if &change.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        tx.commit().map_err(error)?;
        Ok(change)
    }

    pub fn update_change<T>(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        commands: &[CommandId],
        references: &[ChangeId],
        update: impl FnOnce(&mut AuthorityStore) -> Result<T, crate::error::ErrorInput>,
    ) -> Result<T, crate::error::ErrorInput> {
        let mut transaction = self
            .begin_change(project, id, commands, references)
            .map_err(crate::error::ErrorInput::source)?;
        let result = update(&mut transaction)?;
        transaction
            .commit()
            .map_err(crate::error::ErrorInput::from)?;
        Ok(result)
    }

    pub fn update_project_effects<T>(
        &mut self,
        project: &ProjectId,
        commands: &[CommandId],
        receipts: &[ReceiptId],
        update: impl FnOnce(&mut AuthorityStore) -> Result<T, crate::error::ErrorInput>,
    ) -> Result<T, crate::error::ErrorInput> {
        let mut transaction = self
            .begin_project(project, commands, receipts)
            .map_err(crate::error::ErrorInput::source)?;
        let result = update(&mut transaction)?;
        transaction
            .commit()
            .map_err(crate::error::ErrorInput::from)?;
        Ok(result)
    }
}

fn encode(value: &impl Serialize) -> Result<Value, AuthorityError> {
    serde_json::to_value(value).map_err(error)
}
fn text(value: &impl Serialize) -> Result<String, AuthorityError> {
    serde_json::to_string(value).map_err(error)
}
fn keys(db: &Connection, sql: &str, id: &str) -> Result<Vec<String>, AuthorityError> {
    db.prepare(sql)
        .map_err(error)?
        .query_map([id], |r| r.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)
}

#[cfg(test)]
mod tests;

pub struct AuthorityTransaction<'a> {
    tx: crate::project_storage::WriteTransaction<'a>,
    before: AuthorityStore,
    after: AuthorityStore,
    project: ProjectId,
    change: Option<ChangeId>,
}
impl std::ops::Deref for AuthorityTransaction<'_> {
    type Target = AuthorityStore;
    fn deref(&self) -> &AuthorityStore {
        &self.after
    }
}
impl std::ops::DerefMut for AuthorityTransaction<'_> {
    fn deref_mut(&mut self) -> &mut AuthorityStore {
        &mut self.after
    }
}
impl AuthorityTransaction<'_> {
    pub fn matches_initiative_start(
        &self,
        change: &ChangeId,
        expected: &crate::initiative_plan::InitiativeStartBasis,
    ) -> Result<bool, AuthorityError> {
        Ok(crate::initiative_plan::active_start_basis(&self.tx, change).map_err(error)?.as_ref() == Some(expected))
    }

    pub fn commit(self) -> Result<(), AuthorityError> {
        for (id, before) in &self.before.changes {
            let after = self.after.changes.get(id);
            let cancelled = after.is_some_and(|after| {
                after.stage == Stage::Cancelled && before.stage != Stage::Cancelled
            });
            if cancelled {
                crate::initiative_plan::unlink_cancelled_member(
                    &self.tx,
                    &self.project,
                    id.as_str(),
                )
                .map_err(error)?;
            }
            if cancelled || after.is_none() {
                crate::work_storage::delete_change(&self.tx, &self.project, id).map_err(error)?;
            } else if let Some(after) = after
                && before.stage == Stage::Draft
                && after.stage == Stage::Running
            {
                let started_at = after
                    .stage_entered_at_ms
                    .ok_or_else(|| error("Running Change has no stage entry time"))?;
                crate::work_storage::save_workflow_control(
                    &self.tx,
                    &self.project,
                    &crate::work_round::WorkflowControl::playing(id.clone(), started_at),
                )
                .map_err(error)?;
            }
        }
        persist::delta(&self.tx, &self.before, &self.after)?;
        for (id, after) in &self.after.changes {
            let entered_done = after.stage == Stage::Done
                && self
                    .before
                    .changes
                    .get(id)
                    .is_none_or(|before| before.stage != Stage::Done);
            if entered_done {
                crate::initiative_plan::settle_for_change(&self.tx, &self.project, id.as_str())
                    .map_err(error)?;
            }
        }
        self.tx.commit().map_err(error)
    }
}
impl AuthorityRepository {
    #[cfg(feature = "test-support")]
    pub fn mark_execution_idle_for_test(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<(), crate::error::ErrorInput> {
        let tx =
            self.begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)?;
        let updated = tx
            .execute(
                "UPDATE changes SET execution_state='idle' WHERE id=?1 AND stage='Running'",
                (change.as_str(),),
            )
            .map_err(crate::error::ErrorInput::source)?;
        if updated != 1 {
            return Err(crate::error::ErrorInput::message(
                "Running Change was not found for the resume fixture",
            ));
        }
        tx.commit().map_err(crate::error::ErrorInput::source)?;
        Ok(())
    }

    pub fn begin_change(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        commands: &[CommandId],
        references: &[ChangeId],
    ) -> Result<AuthorityTransaction<'_>, AuthorityError> {
        let tx = self
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        let before = hydrate::change(&tx, project, id, commands, references)?;
        let after = before.clone();
        Ok(AuthorityTransaction {
            tx,
            before,
            after,
            project: project.clone(),
            change: Some(id.clone()),
        })
    }
    pub fn begin_project(
        &mut self,
        project: &ProjectId,
        commands: &[CommandId],
        receipts: &[ReceiptId],
    ) -> Result<AuthorityTransaction<'_>, AuthorityError> {
        let tx = self
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        let mut before = AuthorityStore::default();
        hydrate::project(&tx, &mut before, project)?;
        hydrate::commands(&tx, &mut before, commands)?;
        for id in receipts {
            let receipt: EffectReceipt =
                serde_json::from_value(read::imported_record(&tx, "receipts", id.as_str())?)
                    .map_err(error)?;
            if &receipt.project_id != project {
                return Err(AuthorityError::ProjectMismatch);
            }
            before.receipts.insert(id.clone(), receipt);
        }
        let after = before.clone();
        Ok(AuthorityTransaction {
            tx,
            before,
            after,
            project: project.clone(),
            change: None,
        })
    }
}

#[cfg(test)]
mod busy_tests;
