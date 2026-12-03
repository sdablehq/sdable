use super::*;
use crate::{error::ErrorInput, session::SessionSummarySource, work_round::WorkRoundListSummary};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RailChangePage {
    pub items: Vec<RailChangeGroup>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RailChangeGroup {
    pub change: RailChangeIdentity,
    pub work_round: Option<WorkRoundListSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RailChangeIdentity {
    pub id: ChangeId,
    pub title: String,
    pub stage: Stage,
    pub revision: u64,
    pub created_at_ms: Option<u64>,
    pub stage_entered_at_ms: Option<u64>,
}

impl AuthorityRepository {
    pub fn query_rail_change_page(
        &self,
        project: &ProjectId,
        cursor: Option<String>,
        epoch: &str,
        sessions: &dyn SessionSummarySource,
    ) -> Result<RailChangePage, ErrorInput> {
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let window = self.change_window_in_transaction(
            &tx,
            project,
            &ChangeListQuery {
                active_only: true,
                limit: 10,
                cursor,
                ..Default::default()
            },
            epoch,
        )?;
        let items = self.rail_change_groups(&tx, project, &window.ids, sessions)?;
        tx.commit().map_err(ErrorInput::from)?;
        Ok(RailChangePage {
            items,
            next_cursor: window.next_cursor,
        })
    }
    fn rail_change_groups(
        &self,
        tx: &rusqlite::Connection,
        project: &ProjectId,
        ids: &[ChangeId],
        sessions: &dyn SessionSummarySource,
    ) -> Result<Vec<RailChangeGroup>, ErrorInput> {
        let mut items = Vec::with_capacity(ids.len());
        if !ids.is_empty() {
            let marks = vec!["?"; ids.len()].join(",");
            let mut stmt = tx.prepare(&format!(
                "SELECT id,title,stage,revision,created_at_ms,stage_entered_at_ms FROM changes WHERE {}=? AND id IN ({marks})", read::PROJECT_OWNER
            )).map_err(ErrorInput::from)?;
            let mut identities = stmt
                .query_map(
                    rusqlite::params_from_iter(
                        std::iter::once(project.as_str()).chain(ids.iter().map(|id| id.as_str())),
                    ),
                    |r| {
                        Ok((
                            ChangeId::from(r.get::<_, String>(0)?),
                            (
                                r.get::<_, String>(1)?,
                                r.get::<_, String>(2)?,
                                r.get::<_, i64>(3)? as u64,
                                r.get::<_, Option<i64>>(4)?.map(|value| value as u64),
                                r.get::<_, Option<i64>>(5)?.map(|value| value as u64),
                            ),
                        ))
                    },
                )
                .map_err(ErrorInput::from)?
                .collect::<Result<std::collections::BTreeMap<_, _>, _>>()
                .map_err(ErrorInput::from)?;
            let facts = crate::work_storage::round_list_facts(tx, ids)?;
            let activity = if !facts.needs_session_activity() {
                Default::default()
            } else {
                sessions.read_change_activity(
                    project,
                    ids,
                    crate::session::ChangeSessionRead::Stop,
                )?
            };
            for id in ids.iter().cloned() {
                let (title, stage, revision, created_at_ms, stage_entered_at_ms) =
                    identities.remove(&id).ok_or("Change disappeared")?;
                let stage =
                    serde_json::from_value(Value::String(stage)).map_err(ErrorInput::from)?;
                let work_round =
                    facts.summary(&id, |session_id| activity.active_turns.contains(session_id));
                items.push(RailChangeGroup {
                    change: RailChangeIdentity {
                        id,
                        title,
                        stage,
                        revision,
                        created_at_ms,
                        stage_entered_at_ms,
                    },
                    work_round,
                });
            }
        }
        Ok(items)
    }
}
