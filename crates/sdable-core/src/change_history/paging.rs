use super::*;
use crate::authority_storage::AuthorityRepository;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryNodeCursor {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub history_version: u64,
    pub order_sequence: u64,
    pub order_slot: u8,
    pub node_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryNodeQuery {
    pub limit: u32,
    pub cursor: Option<HistoryNodeCursor>,
}
impl Default for HistoryNodeQuery {
    fn default() -> Self {
        Self {
            limit: 30,
            cursor: None,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum HistoryMemberTarget {
    Node { node_id: String },
    Execution { execution_id: String },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryMemberCursor {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub history_version: u64,
    pub target: HistoryMemberTarget,
    pub after_sequence: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryMemberQuery {
    pub history_version: u64,
    pub target: HistoryMemberTarget,
    pub limit: u32,
    pub cursor: Option<HistoryMemberCursor>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryStepCursor {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub history_version: u64,
    pub node_id: String,
    pub first_sequence: u64,
    pub step_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryStepQuery {
    pub history_version: u64,
    pub node_id: String,
    pub limit: u32,
    pub cursor: Option<HistoryStepCursor>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryReadMetadata {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub history_version: u64,
    pub observed_last_sequence: u64,
    pub has_raw_events: bool,
    pub complete_from_sequence: Option<u64>,
    pub has_earlier_gap: bool,
    pub current_revision: u64,
    pub current_definition_revision: Option<u64>,
    pub current_candidate_basis: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryReadPage<T, C> {
    #[serde(flatten)]
    pub metadata: HistoryReadMetadata,
    pub items: Vec<T>,
    pub next_cursor: Option<C>,
    pub end_cursor: Option<C>,
}
pub type HistoryNodePage = HistoryReadPage<HistoryTimelineNode, HistoryNodeCursor>;
pub type HistoryStepPage = HistoryReadPage<HistoryStepLine, HistoryStepCursor>;
pub type HistoryMemberPage = HistoryReadPage<HistorySummary, HistoryMemberCursor>;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryNodesById {
    #[serde(flatten)]
    pub metadata: HistoryReadMetadata,
    pub items: Vec<HistoryTimelineNode>,
}

fn snapshot<T>(
    db: &Connection,
    read: impl FnOnce(&Connection) -> Result<T, AuthorityError>,
) -> Result<T, AuthorityError> {
    if db.is_autocommit() {
        let tx = db.unchecked_transaction().map_err(error)?;
        let result = read(&tx)?;
        tx.commit().map_err(error)?;
        Ok(result)
    } else {
        read(db)
    }
}
pub(super) fn metadata(
    db: &Connection,
    p: &ProjectId,
    c: &ChangeId,
    expected: Option<u64>,
) -> Result<(HistoryReadMetadata, u64), AuthorityError> {
    identity(db, p, c)?;
    let stream = stream::read(db, p, c, expected)?;
    let (revision,definition,candidate):(u64,Option<u64>,Option<String>)=db.query_row("SELECT revision,json_extract(frozen_definition_json,'$.revision'),candidate_basis FROM changes WHERE id=?1",[c.as_str()],|r|Ok((query::number(r,0)?,query::optional_number(r,1)?,r.get(2)?))).map_err(error)?;
    Ok((
        HistoryReadMetadata {
            project_id: p.clone(),
            change_id: c.clone(),
            history_version: stream.version,
            observed_last_sequence: stream.last_sequence,
            has_raw_events: stream.has_raw,
            complete_from_sequence: stream.complete_from,
            has_earlier_gap: stream.earlier_gap,
            current_revision: revision,
            current_definition_revision: definition,
            current_candidate_basis: candidate,
        },
        stream.first_visible,
    ))
}
fn limit(n: u32) -> Result<(), AuthorityError> {
    if !(1..=MAX_PAGE_SIZE).contains(&n) {
        return Err(error("History page size must be between 1 and 100"));
    }
    Ok(())
}
fn scope(p: &ProjectId, c: &ChangeId, cp: &ProjectId, cc: &ChangeId) -> Result<(), AuthorityError> {
    if p != cp || c != cc {
        return Err(AuthorityError::ProjectMismatch);
    }
    Ok(())
}
fn node_exists(
    db: &Connection,
    p: &ProjectId,
    c: &ChangeId,
    id: &str,
    first_visible: u64,
) -> Result<(), AuthorityError> {
    let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM change_history_nodes WHERE project_id=?1 AND change_id=?2 AND node_id=?3 AND first_sequence>=?4 AND order_sequence IS NOT NULL)",(p.as_str(),c.as_str(),id,sql_number(first_visible)?),|r|r.get(0)).map_err(error)?;
    if !exists {
        return Err(error("History node is missing from the requested Change"));
    }
    Ok(())
}
fn node_cursor(meta: &HistoryReadMetadata, n: &HistoryTimelineNode) -> HistoryNodeCursor {
    HistoryNodeCursor {
        project_id: meta.project_id.clone(),
        change_id: meta.change_id.clone(),
        history_version: meta.history_version,
        order_sequence: n.order_sequence,
        order_slot: n.order_slot,
        node_id: n.id.clone(),
    }
}
pub fn nodes(
    db: &Connection,
    p: &ProjectId,
    c: &ChangeId,
    input: &HistoryNodeQuery,
) -> Result<HistoryNodePage, AuthorityError> {
    snapshot(db, |db| {
        limit(input.limit)?;
        if let Some(cur) = &input.cursor {
            scope(p, c, &cur.project_id, &cur.change_id)?;
            if cur.order_slot > 1 {
                return Err(error("Invalid history node slot"));
            }
        }
        let (meta, first_visible) = metadata(
            db,
            p,
            c,
            input.cursor.as_ref().map(|cur| cur.history_version),
        )?;
        let after = input
            .cursor
            .as_ref()
            .map(|cur| (cur.order_sequence, cur.order_slot, cur.node_id.as_str()))
            .unwrap_or((0, 0, ""));
        let mut stmt=db.prepare("SELECT summary_json FROM change_history_nodes WHERE project_id=?1 AND change_id=?2 AND order_sequence>=?7 AND (order_sequence,order_slot,node_id)>(?3,?4,?5) ORDER BY order_sequence,order_slot,node_id LIMIT ?6").map_err(error)?;
        let mut items = stmt
            .query_map(
                (
                    p.as_str(),
                    c.as_str(),
                    sql_number(after.0)?,
                    after.1,
                    after.2,
                    input.limit + 1,
                    sql_number(first_visible)?,
                ),
                |r| r.get::<_, String>(0),
            )
            .map_err(error)?
            .map(|raw| read_projection::maintain::decode(&raw.map_err(error)?).map(|s| s.node))
            .collect::<Result<Vec<_>, _>>()?;
        let more = items.len() > input.limit as usize;
        items.truncate(input.limit as usize);
        let end = items
            .last()
            .map(|n| node_cursor(&meta, n))
            .or_else(|| input.cursor.clone());
        Ok(HistoryReadPage {
            metadata: meta,
            items,
            next_cursor: if more { end.clone() } else { None },
            end_cursor: end,
        })
    })
}
pub fn nodes_by_id(
    db: &Connection,
    p: &ProjectId,
    c: &ChangeId,
    version: u64,
    ids: &[String],
) -> Result<HistoryNodesById, AuthorityError> {
    snapshot(db, |db| {
        if ids.len() > MAX_PAGE_SIZE as usize || ids.iter().any(|id| id.is_empty()) {
            return Err(error(
                "History node refresh requires at most 100 nonempty identities",
            ));
        }
        let (meta, first_visible) = metadata(db, p, c, Some(version))?;
        let mut stmt=db.prepare("SELECT summary_json FROM change_history_nodes WHERE project_id=?1 AND change_id=?2 AND node_id IN (SELECT value FROM json_each(?3)) AND first_sequence>=?4 AND order_sequence IS NOT NULL ORDER BY order_sequence,order_slot,node_id").map_err(error)?;
        let items = stmt
            .query_map(
                (
                    p.as_str(),
                    c.as_str(),
                    json(&ids)?,
                    sql_number(first_visible)?,
                ),
                |r| r.get::<_, String>(0),
            )
            .map_err(error)?
            .map(|raw| read_projection::maintain::decode(&raw.map_err(error)?).map(|s| s.node))
            .collect::<Result<Vec<_>, _>>()?;
        if items.len() != ids.iter().collect::<std::collections::BTreeSet<_>>().len() {
            return Err(error(
                "History refresh identity is missing from the requested Change",
            ));
        }
        Ok(HistoryNodesById {
            metadata: meta,
            items,
        })
    })
}
pub fn steps(
    db: &Connection,
    p: &ProjectId,
    c: &ChangeId,
    input: &HistoryStepQuery,
) -> Result<HistoryStepPage, AuthorityError> {
    snapshot(db, |db| {
        limit(input.limit)?;
        if let Some(cur) = &input.cursor {
            scope(p, c, &cur.project_id, &cur.change_id)?;
            if cur.node_id != input.node_id || cur.history_version != input.history_version {
                return Err(error("History step cursor scope mismatch"));
            }
        }
        let (meta, first_visible) = metadata(db, p, c, Some(input.history_version))?;
        node_exists(db, p, c, &input.node_id, first_visible)?;
        let (seq, id) = input
            .cursor
            .as_ref()
            .map(|cur| (cur.first_sequence, cur.step_id.as_str()))
            .unwrap_or((0, ""));
        let mut stmt=db.prepare("SELECT summary_json FROM change_history_node_steps WHERE node_id=?1 AND (first_sequence,step_id)>(?2,?3) ORDER BY first_sequence,step_id LIMIT ?4").map_err(error)?;
        let mut items: Vec<HistoryStepLine> = stmt
            .query_map(
                (&input.node_id, sql_number(seq)?, id, input.limit + 1),
                |r| r.get::<_, String>(0),
            )
            .map_err(error)?
            .map(|raw| {
                serde_json::from_str(&raw.map_err(error)?).map_err(|cause| {
                    AuthorityError::ContentDecode("Unreadable history step projection".into())
                        .with_cause(cause)
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let more = items.len() > input.limit as usize;
        items.truncate(input.limit as usize);
        let end = items
            .last()
            .map(|line| HistoryStepCursor {
                project_id: p.clone(),
                change_id: c.clone(),
                history_version: meta.history_version,
                node_id: input.node_id.clone(),
                first_sequence: line.first_sequence,
                step_id: line.id.clone(),
            })
            .or_else(|| input.cursor.clone());
        Ok(HistoryReadPage {
            metadata: meta,
            items,
            next_cursor: if more { end.clone() } else { None },
            end_cursor: end,
        })
    })
}
pub fn members(
    db: &Connection,
    p: &ProjectId,
    c: &ChangeId,
    input: &HistoryMemberQuery,
) -> Result<HistoryMemberPage, AuthorityError> {
    snapshot(db, |db| {
        limit(input.limit)?;
        if let Some(cur) = &input.cursor {
            scope(p, c, &cur.project_id, &cur.change_id)?;
            if cur.target != input.target || cur.history_version != input.history_version {
                return Err(error("History member cursor scope mismatch"));
            }
        }
        let (meta, first_visible) = metadata(db, p, c, Some(input.history_version))?;
        let (column, id) = match &input.target {
            HistoryMemberTarget::Node { node_id } => {
                node_exists(db, p, c, node_id, first_visible)?;
                ("node_id", node_id)
            }
            HistoryMemberTarget::Execution { execution_id } => {
                if execution_id.is_empty() {
                    return Err(error("History execution identity is required"));
                }
                ("execution_id", execution_id)
            }
        };
        let after = input
            .cursor
            .as_ref()
            .map(|cur| cur.after_sequence)
            .unwrap_or(0);
        let columns = query::SUMMARY_COLUMNS
            .split(',')
            .map(|s| format!("e.{s}"))
            .collect::<Vec<_>>()
            .join(",");
        let mut stmt=db.prepare(&format!("SELECT {columns},e.payload_json FROM change_history_node_events m JOIN change_history_events e ON e.event_id=m.event_id WHERE m.project_id=?1 AND m.change_id=?2 AND m.{column}=?3 AND m.sequence>?4 ORDER BY m.sequence LIMIT ?5")).map_err(error)?;
        let mut items = stmt
            .query_map(
                (
                    p.as_str(),
                    c.as_str(),
                    id,
                    sql_number(after.max(first_visible - 1))?,
                    input.limit + 1,
                ),
                query::row_payload,
            )
            .map_err(error)?
            .map(|raw| query::decode_payload(raw.map_err(error)?))
            .collect::<Result<Vec<_>, _>>()?;
        let more = items.len() > input.limit as usize;
        items.truncate(input.limit as usize);
        let end = items
            .last()
            .map(|s| HistoryMemberCursor {
                project_id: p.clone(),
                change_id: c.clone(),
                history_version: meta.history_version,
                target: input.target.clone(),
                after_sequence: s.sequence,
            })
            .or_else(|| input.cursor.clone());
        Ok(HistoryReadPage {
            metadata: meta,
            items,
            next_cursor: if more { end.clone() } else { None },
            end_cursor: end,
        })
    })
}
impl AuthorityRepository {
    pub fn change_history_nodes(
        &self,
        p: &ProjectId,
        c: &ChangeId,
        input: &HistoryNodeQuery,
    ) -> Result<HistoryNodePage, AuthorityError> {
        nodes(&self.db, p, c, input)
    }
    pub fn change_history_nodes_by_id(
        &self,
        p: &ProjectId,
        c: &ChangeId,
        version: u64,
        ids: &[String],
    ) -> Result<HistoryNodesById, AuthorityError> {
        nodes_by_id(&self.db, p, c, version, ids)
    }
    pub fn change_history_steps(
        &self,
        p: &ProjectId,
        c: &ChangeId,
        input: &HistoryStepQuery,
    ) -> Result<HistoryStepPage, AuthorityError> {
        steps(&self.db, p, c, input)
    }
    pub fn change_history_members(
        &self,
        p: &ProjectId,
        c: &ChangeId,
        input: &HistoryMemberQuery,
    ) -> Result<HistoryMemberPage, AuthorityError> {
        members(&self.db, p, c, input)
    }
}
