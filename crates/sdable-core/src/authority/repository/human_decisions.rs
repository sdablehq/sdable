use super::*;
use crate::{error::ErrorInput, work_round::RuntimeWorkRoundBlocker};
use serde::{Deserialize, Serialize};
#[cfg(test)]
pub(crate) mod tests;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HumanDecisionWait {
    pub work_round_blocker: bool,
    pub definition_revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition_plan_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition_version_id: Option<String>,
}

impl HumanDecisionWait {
    pub fn is_waiting(&self) -> bool {
        self.work_round_blocker || self.definition_revision.is_some()
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HumanDecisionItem {
    WorkRoundBlocker {
        blocker: RuntimeWorkRoundBlocker,
    },
    DefinitionRevision {
        #[serde(rename = "proposalRevision")]
        proposal_revision: u64,
        #[serde(default, skip_serializing_if = "Option::is_none", rename = "planId")]
        plan_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none", rename = "versionId")]
        version_id: Option<String>,
        pending: bool,
        #[serde(rename = "turnStartedAtMs")]
        turn_started_at_ms: Option<u64>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HumanDecisionProjection {
    pub waiting: HumanDecisionWait,
    pub items: Vec<HumanDecisionItem>,
}

#[derive(Debug)]
pub struct HumanDecisionPending;
impl std::fmt::Display for HumanDecisionPending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Automatic work is waiting for a Human decision")
    }
}
impl std::error::Error for HumanDecisionPending {}

pub(crate) const WAITING_SQL: &str = "json_object('workRoundBlocker', json(CASE WHEN EXISTS(
            SELECT 1 FROM work_round_blockers b JOIN work_rounds r ON r.id=b.round_id
            WHERE b.change_id=c.id AND b.attempt_id=c.current_attempt_id
              AND r.round_outcome IS NULL AND b.decision_command_id IS NULL AND c.stage='Running')
            THEN 'true' ELSE 'false' END), 'definitionRevision',
          COALESCE(
            (SELECT v.sequence FROM definition_plan_project_versions v
             JOIN definition_plan_projects p ON p.plan_id=v.plan_id
             WHERE p.target_change_id=c.id AND p.abandoned=0 AND v.intent='revision'
               AND c.stage IN ('Draft','Running','Ready')
               AND v.sequence=(SELECT max(x.sequence) FROM definition_plan_project_versions x WHERE x.plan_id=p.plan_id)
               AND NOT EXISTS(SELECT 1 FROM definition_plan_revision_decisions d WHERE d.version_id=v.version_id)
             ORDER BY p.creation_sequence DESC LIMIT 1),
            CASE WHEN c.stage IN ('Draft','Running','Ready')
              AND json_extract(c.definition_revision_json,'$.approved')=0
              AND json_type(c.definition_revision_json,'$.proposal')='object'
              THEN json_extract(c.definition_revision_json,'$.revision') END),
          'definitionPlanId',
            (SELECT p.plan_id FROM definition_plan_project_versions v
             JOIN definition_plan_projects p ON p.plan_id=v.plan_id
             WHERE p.target_change_id=c.id AND p.abandoned=0 AND v.intent='revision'
               AND c.stage IN ('Draft','Running','Ready')
               AND v.sequence=(SELECT max(x.sequence) FROM definition_plan_project_versions x WHERE x.plan_id=p.plan_id)
               AND NOT EXISTS(SELECT 1 FROM definition_plan_revision_decisions d WHERE d.version_id=v.version_id)
             ORDER BY p.creation_sequence DESC LIMIT 1),
          'definitionVersionId',
            (SELECT v.version_id FROM definition_plan_project_versions v
             JOIN definition_plan_projects p ON p.plan_id=v.plan_id
             WHERE p.target_change_id=c.id AND p.abandoned=0 AND v.intent='revision'
               AND c.stage IN ('Draft','Running','Ready')
               AND v.sequence=(SELECT max(x.sequence) FROM definition_plan_project_versions x WHERE x.plan_id=p.plan_id)
               AND NOT EXISTS(SELECT 1 FROM definition_plan_revision_decisions d WHERE d.version_id=v.version_id)
             ORDER BY p.creation_sequence DESC LIMIT 1))";

pub(crate) fn waiting_in(
    db: &Connection,
    change: &ChangeId,
) -> Result<HumanDecisionWait, ErrorInput> {
    let json: String = db.query_row(
        &format!("SELECT {WAITING_SQL} FROM changes c WHERE c.id=?1"),
        [change.as_str()],
        |row| row.get(0),
    )?;
    serde_json::from_str(&json).map_err(ErrorInput::from)
}

pub(super) fn require_no_pending(db: &Connection, change: &ChangeId) -> Result<(), ErrorInput> {
    if waiting_in(db, change)?.is_waiting() {
        return Err(crate::error::ErrorScope::named("changeAuthorityRejected")
            .source(HumanDecisionPending)
            .into());
    }
    Ok(())
}

impl AuthorityRepository {
    pub fn human_decision_wait(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<HumanDecisionWait, ErrorInput> {
        self.verify_project_owner(project)?;
        waiting_in(&self.db, change)
    }

    pub fn human_decisions(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<HumanDecisionProjection, ErrorInput> {
        self.with_read_snapshot(|repository| {
            let waiting = repository.human_decision_wait(project, change)?;
            let mut items: Vec<_> = repository
                .runtime_work_round_blockers(project, change)?
                .into_iter()
                .map(|blocker| HumanDecisionItem::WorkRoundBlocker { blocker })
                .collect();
            let registrations = repository.registered_definition_revisions(project, change)?;
            for registration in registrations {
                items.push(HumanDecisionItem::DefinitionRevision {
                    proposal_revision: registration.revision,
                    pending: waiting.definition_revision == Some(registration.revision)
                        && registration.plan_id == waiting.definition_plan_id
                        && registration.version_id == waiting.definition_version_id,
                    plan_id: registration.plan_id,
                    version_id: registration.version_id,
                    turn_started_at_ms: registration.turn_started_at_ms,
                });
            }
            if let Some(revision) = waiting.definition_revision
                && !items.iter().any(|item| matches!(item, HumanDecisionItem::DefinitionRevision { proposal_revision, plan_id, version_id, .. }
                    if *proposal_revision == revision
                        && plan_id == &waiting.definition_plan_id
                        && version_id == &waiting.definition_version_id)) {
                items.push(HumanDecisionItem::DefinitionRevision { proposal_revision: revision, plan_id: waiting.definition_plan_id.clone(), version_id: waiting.definition_version_id.clone(), pending: true, turn_started_at_ms: None });
            }
            items.sort_by_key(|item| {
                std::cmp::Reverse(match item {
                    HumanDecisionItem::WorkRoundBlocker { blocker } => blocker.turn_started_at_ms,
                    HumanDecisionItem::DefinitionRevision {
                        turn_started_at_ms, ..
                    } => *turn_started_at_ms,
                })
            });
            Ok(HumanDecisionProjection { waiting, items })
        })
    }
}
