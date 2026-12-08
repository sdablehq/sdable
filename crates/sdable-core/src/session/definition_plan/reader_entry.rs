use super::project_confirmation::creation_command;
use super::project_plans::LINKED_LATEST;
use super::*;
use crate::authority_storage::AuthorityRepository;
use crate::session::SessionSourceAnchor;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPlanAnchorSummary {
    pub plan_id: String,
    pub proposal_event_id: String,
    pub title: Option<String>,
    pub confirmed: bool,
    pub source_anchor: SessionSourceAnchor,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initiative: Option<crate::initiative_plan::InitiativeMembershipLink>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanAnchorSummary {
    pub request_id: String,
    pub registered: bool,
    pub review_identity: String,
    pub initiative_id: String,
    pub version_id: String,
    pub title: String,
    pub fingerprint: String,
    pub source_anchor: SessionSourceAnchor,
}

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPlanReaderEntry {
    pub available: bool,
    pub latest_versions: BTreeMap<String, i64>,
    pub anchors: Vec<ProjectPlanAnchorSummary>,
    pub initiative_anchors: Vec<InitiativePlanAnchorSummary>,
    pub initiative_entries: Vec<crate::initiative_plan::InitiativeReviewEntry>,
    pub complete: bool,
}

impl AuthorityRepository {
    pub fn project_plan_reader_entry(
        &self,
        project: &ProjectId,
        session: &str,
    ) -> Result<ProjectPlanReaderEntry, ProjectStorageError> {
        let snapshot = crate::project_storage::read_transaction(&self.db).map_err(fail)?;
        let mut latest = snapshot
            .prepare(&format!(
                "SELECT p.plan_id,v.version_id,
                    CASE WHEN origin.id IS NOT NULL THEN src.anchor_json END,
                    CASE WHEN origin.id IS NOT NULL AND src.anchor_json IS NOT NULL
                         THEN json_extract(v.review_json,'$.title') END,
                    EXISTS(SELECT 1 FROM definition_plan_project_confirmations c
                           WHERE c.plan_id=p.plan_id AND c.version_id=v.version_id),
                    v.sequence
             {LINKED_LATEST} AND p.abandoned=0 ORDER BY p.creation_sequence"
            ))
            .map_err(fail)?;
        let mut confirmations = snapshot
            .prepare(
                "SELECT command_id,change_id FROM definition_plan_project_confirmations
             WHERE plan_id=?1 AND version_id=?2",
            )
            .map_err(fail)?;
        let mut rows = latest.query([session]).map_err(fail)?;
        let mut entry = ProjectPlanReaderEntry::default();
        let mut all_created = true;
        while let Some(row) = rows.next().map_err(fail)? {
            entry.available = true;
            let plan: String = row.get(0).map_err(fail)?;
            let Some(version) = row.get::<_, Option<String>>(1).map_err(fail)? else {
                all_created = false;
                continue;
            };
            let confirmed: bool = row.get(4).map_err(fail)?;
            entry
                .latest_versions
                .insert(plan.clone(), row.get(5).map_err(fail)?);
            if all_created && confirmed {
                let mut own = confirmations.query((&plan, &version)).map_err(fail)?;
                let mut created = false;
                while let Some(command) = own.next().map_err(fail)? {
                    let command_id: String = command.get(0).map_err(fail)?;
                    let target: Option<String> = command.get(1).map_err(fail)?;
                    if self
                        .creation_command_receipt(project, &creation_command(&command_id))
                        .map_err(fail)?
                        .is_some_and(|receipt| {
                            target.as_deref().is_none_or(|id| id == receipt.id.as_str())
                        })
                    {
                        created = true;
                        break;
                    }
                }
                all_created = created;
            } else {
                all_created = false;
            }
            if let Some(raw) = row.get::<_, Option<String>>(2).map_err(fail)? {
                let initiative = crate::initiative_plan::membership_for_plan_in(&snapshot, &plan)
                    .map_err(fail)?;
                entry.anchors.push(ProjectPlanAnchorSummary {
                    plan_id: plan,
                    proposal_event_id: version,
                    title: row.get(3).map_err(fail)?,
                    confirmed,
                    source_anchor: serde_json::from_str(&raw).map_err(fail)?,
                    initiative,
                });
            }
        }
        let mut initiative_anchors = snapshot
            .prepare(
                "SELECT s.initiative_id,s.version_id,v.title,v.fingerprint,s.anchor_json,
                        EXISTS(SELECT 1 FROM initiative_plan_receipts r
                               WHERE r.request_id=s.request_id AND r.version_id=s.version_id
                                 AND v.sequence=1),
                        coalesce(d.target_initiative_id,d.initiative_id),s.request_id
                 FROM initiative_plan_view_sources s
                 JOIN initiative_plan_drafts d ON d.initiative_id=s.initiative_id
                 JOIN turns t ON t.id=s.turn_id
                 JOIN initiative_plan_versions v ON v.version_id=s.version_id
                 WHERE t.session_id=?1 AND s.anchor_json IS NOT NULL
                 ORDER BY s.request_id",
            )
            .map_err(fail)?;
        let mut initiative_rows = initiative_anchors.query([session]).map_err(fail)?;
        while let Some(row) = initiative_rows.next().map_err(fail)? {
            let raw: String = row.get(4).map_err(fail)?;
            let summary = InitiativePlanAnchorSummary {
                request_id: row.get(7).map_err(fail)?,
                registered: row.get(5).map_err(fail)?,
                review_identity: row.get(6).map_err(fail)?,
                initiative_id: row.get(0).map_err(fail)?,
                version_id: row.get(1).map_err(fail)?,
                title: row.get(2).map_err(fail)?,
                fingerprint: row.get(3).map_err(fail)?,
                source_anchor: serde_json::from_str(&raw).map_err(fail)?,
            };
            entry.initiative_anchors.push(summary);
        }
        entry.initiative_entries = crate::initiative_plan::review_entries(&snapshot, session)?;
        entry.complete = entry.available && all_created;
        Ok(entry)
    }
}

#[cfg(test)]
mod tests;
