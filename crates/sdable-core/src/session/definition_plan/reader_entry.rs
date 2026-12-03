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
}

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPlanReaderEntry {
    pub available: bool,
    pub latest_versions: BTreeMap<String, i64>,
    pub anchors: Vec<ProjectPlanAnchorSummary>,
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
        let mut confirmations = snapshot.prepare(
            "SELECT command_id,change_id FROM definition_plan_project_confirmations
             WHERE plan_id=?1 AND version_id=?2"
        ).map_err(fail)?;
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
                entry.anchors.push(ProjectPlanAnchorSummary {
                    plan_id: plan,
                    proposal_event_id: version,
                    title: row.get(3).map_err(fail)?,
                    confirmed,
                    source_anchor: serde_json::from_str(&raw).map_err(fail)?,
                });
            }
        }
        entry.complete = entry.available && all_created;
        Ok(entry)
    }
}

#[cfg(test)]
mod tests;
