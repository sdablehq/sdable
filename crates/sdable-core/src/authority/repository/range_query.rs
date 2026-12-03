use super::*;
use crate::error::ErrorInput;
#[cfg(test)]
use crate::session::SessionSummarySource;

const SORT_KEY: &str = "COALESCE(-stage_entered_at_ms,1)";
const MAX_TIME: u64 = 8_640_000_000_000_000;
fn default_limit() -> u32 {
    50
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeListQuery {
    pub stage: Option<Stage>,
    pub exclude_stage: Option<Stage>,
    #[serde(default)]
    pub active_only: bool,
    pub stage_entered_from_ms: Option<u64>,
    pub stage_entered_before_ms: Option<u64>,
    pub search: Option<String>,
    pub cursor: Option<String>,
    pub page: Option<u32>,
    #[serde(default = "default_limit")]
    pub limit: u32,
}
impl Default for ChangeListQuery {
    fn default() -> Self {
        Self {
            stage: None,
            exclude_stage: None,
            active_only: false,
            stage_entered_from_ms: None,
            stage_entered_before_ms: None,
            search: None,
            cursor: None,
            page: None,
            limit: default_limit(),
        }
    }
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeQueryPage<T = ChangeListProjection> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub counts_deferred: bool,
    pub matched_count: u64,
    pub total_count: u64,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Cursor {
    project: String,
    query: ChangeListQuery,
    version: String,
    key: i64,
    id: String,
}

impl ChangeListQuery {
    pub(super) fn scope(&self) -> Self {
        Self {
            cursor: None,
            ..self.clone()
        }
    }
    pub(super) fn validate(&self) -> Result<(), ErrorInput> {
        if self.search.as_ref().is_some_and(|value| value.len() > 1024)
            || !(1..=100).contains(&self.limit)
            || self.stage_entered_from_ms.is_some_and(|v| v > MAX_TIME)
            || self.stage_entered_before_ms.is_some_and(|v| v > MAX_TIME)
            || matches!((self.stage_entered_from_ms, self.stage_entered_before_ms), (Some(a), Some(b)) if a >= b)
        {
            return Err(error("Invalid Change range or page size").into());
        }
        Ok(())
    }
}

pub(super) fn predicate(query: &ChangeListQuery) -> (String, Vec<SqlValue>) {
    let (conditions, values) = stage_predicate(query);
    (format!("1{conditions}"), values)
}

fn stage_predicate(query: &ChangeListQuery) -> (String, Vec<SqlValue>) {
    let mut sql = String::new();
    let mut values = Vec::new();
    if let Some(stage) = &query.stage {
        sql.push_str(" AND stage=?");
        values.push(SqlValue::Text(
            serde_json::to_value(stage)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string(),
        ));
    }
    if let Some(stage) = &query.exclude_stage {
        sql.push_str(" AND stage<>?");
        values.push(SqlValue::Text(
            serde_json::to_value(stage)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string(),
        ));
    }
    if query.active_only {
        sql.push_str(" AND (stage NOT IN ('Done','Cancelled'))=1");
    }
    (sql, values)
}
pub(super) fn range_predicate(
    query: &ChangeListQuery,
    sql: &mut String,
    values: &mut Vec<SqlValue>,
) {
    if let Some(search) = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        sql.push_str(
            " AND (instr(lower(title),lower(?))>0 OR instr(lower(description),lower(?))>0)",
        );
        values.extend([
            SqlValue::Text(search.to_string()),
            SqlValue::Text(search.to_string()),
        ]);
    }
    if let Some(from) = query.stage_entered_from_ms {
        sql.push_str(&format!(" AND {SORT_KEY}<=?"));
        values.push(SqlValue::Integer(-(from as i64)));
    }
    if let Some(before) = query.stage_entered_before_ms {
        sql.push_str(&format!(" AND {SORT_KEY}>? AND {SORT_KEY}<=0"));
        values.push(SqlValue::Integer(-(before as i64)));
    }
}

fn window_sql(selection: &str, order: &str) -> String {
    format!("SELECT id,{SORT_KEY} FROM changes WHERE {selection} ORDER BY {order} LIMIT ?")
}
fn window_rows(
    tx: &rusqlite::Connection,
    selection: &str,
    mut values: Vec<SqlValue>,
    order: &str,
    limit: i64,
) -> Result<Vec<(String, i64)>, ErrorInput> {
    values.push(SqlValue::Integer(limit));
    tx.prepare(&window_sql(selection, order))
        .map_err(ErrorInput::from)?
        .query_map(rusqlite::params_from_iter(&values), |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(ErrorInput::from)?
        .collect::<Result<_, _>>()
        .map_err(ErrorInput::from)
}

impl AuthorityRepository {
    pub(super) fn change_range_version(
        &self,
        tx: &rusqlite::Connection,
        epoch: &str,
    ) -> Result<String, ErrorInput> {
        if let Some(revision) = &self.owner_revision {
            return Ok(format!(
                "{epoch}:owner:{}",
                revision.load(std::sync::atomic::Ordering::Acquire)
            ));
        }
        let external: i64 = tx
            .query_row("PRAGMA data_version", [], |r| r.get(0))
            .map_err(ErrorInput::from)?;
        Ok(format!("{epoch}:{external}:{}", self.db.total_changes()))
    }

    pub(super) fn query_counts_in_transaction(
        &self,
        tx: &rusqlite::Connection,
        project: &ProjectId,
        query: &ChangeListQuery,
        version: &str,
    ) -> Result<(u64, u64), ErrorInput> {
        query.validate()?;
        let (conditions, condition_values) = stage_predicate(query);
        let count_key =
            serde_json::to_string(&(project, query.scope(), &version)).map_err(ErrorInput::from)?;
        let cached = self.range_counts.borrow().get(&count_key).copied();
        let counts = match cached {
            Some(counts) => counts,
            None => {
                let mut range = String::new();
                let mut count_values = Vec::new();
                range_predicate(query, &mut range, &mut count_values);
                count_values.extend(condition_values);
                let counts = tx.query_row(
                    &format!("SELECT COALESCE(SUM(CASE WHEN 1{range} THEN 1 ELSE 0 END), 0), COUNT(*)
                        FROM changes WHERE 1{conditions}"),
                    rusqlite::params_from_iter(count_values),
                    |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
                ).map_err(ErrorInput::from)?;
                let mut cache = self.range_counts.borrow_mut();
                if cache.len() >= 16 {
                    cache.clear();
                }
                cache.insert(count_key, counts);
                counts
            }
        };
        Ok(counts)
    }

    #[cfg(test)]
    pub fn query_change_page(
        &self,
        project: &ProjectId,
        query: &ChangeListQuery,
        epoch: &str,
        sessions: &dyn SessionSummarySource,
    ) -> Result<ChangeQueryPage, ErrorInput> {
        query.validate()?;
        if let Some(page) = query.page {
            return self.query_created_page(project, query, page, |tx, ids| {
                self.change_list_in_transaction(tx, project, ids, sessions)
            });
        }
        self.query_change_window(project, query, epoch, sessions, true)
    }

    #[cfg(test)]
    pub fn query_board_window(
        &self,
        project: &ProjectId,
        query: &ChangeListQuery,
        epoch: &str,
        sessions: &dyn SessionSummarySource,
    ) -> Result<ChangeQueryPage, ErrorInput> {
        if query.stage.is_none() || query.page.is_some() {
            return Err(error("Board query requires a Stage and cursor pagination").into());
        }
        self.query_change_window(project, query, epoch, sessions, false)
    }

    #[cfg(test)]
    fn query_change_window(
        &self,
        project: &ProjectId,
        query: &ChangeListQuery,
        epoch: &str,
        sessions: &dyn SessionSummarySource,
        include_counts: bool,
    ) -> Result<ChangeQueryPage, ErrorInput> {
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let page = self.query_change_page_in_transaction(
            &tx,
            project,
            query,
            epoch,
            sessions,
            include_counts,
        )?;
        tx.commit().map_err(ErrorInput::from)?;
        Ok(page)
    }

    #[cfg(test)]
    pub(super) fn query_change_page_in_transaction(
        &self,
        tx: &rusqlite::Connection,
        project: &ProjectId,
        query: &ChangeListQuery,
        epoch: &str,
        sessions: &dyn SessionSummarySource,
        include_counts: bool,
    ) -> Result<ChangeQueryPage, ErrorInput> {
        let ChangeWindow {
            ids,
            next_cursor,
            version,
        } = self.change_window_in_transaction(tx, project, query, epoch)?;
        let (matched_count, total_count) = if include_counts {
            self.query_counts_in_transaction(tx, project, query, &version)?
        } else {
            (0, 0)
        };
        let items = self.change_list_in_transaction(tx, project, ids, sessions)?;
        Ok(ChangeQueryPage {
            items,
            next_cursor,
            counts_deferred: !include_counts,
            matched_count,
            total_count,
            version,
            page: None,
        })
    }
    pub(super) fn change_window_in_transaction(
        &self,
        tx: &rusqlite::Connection,
        project: &ProjectId,
        query: &ChangeListQuery,
        epoch: &str,
    ) -> Result<ChangeWindow, ErrorInput> {
        query.validate()?;
        if query.page.is_some() {
            return Err(error("Numbered query is not a surface window").into());
        }
        let version = self.change_range_version(tx, epoch)?;
        let cursor: Option<Cursor> = query
            .cursor
            .as_ref()
            .map(|raw| {
                if raw.len() > 4096 {
                    return Err(error("Invalid Change cursor").into());
                }
                serde_json::from_str(raw).map_err(ErrorInput::from)
            })
            .transpose()?;
        if let Some(cursor) = &cursor {
            if cursor.project != project.as_str() || cursor.query != query.scope() {
                return Err(error("Change cursor does not belong to this query").into());
            }
            if cursor.version != version {
                return Err(error("CHANGE_CURSOR_EXPIRED").into());
            }
            if !(-(MAX_TIME as i64)..=1).contains(&cursor.key) || cursor.id.is_empty() {
                return Err(error("Invalid Change cursor position").into());
            }
        }
        let (base, base_values) = predicate(query);
        let mut selection = base.clone();
        let mut values = base_values.clone();
        range_predicate(query, &mut selection, &mut values);
        if let Some(c) = &cursor {
            let mut position_values = values.clone();
            position_values.extend([SqlValue::Text(c.id.clone()), SqlValue::Integer(c.key)]);
            let exists: bool = tx.query_row(&format!("SELECT EXISTS(SELECT 1 FROM changes WHERE {selection} AND id=? AND {SORT_KEY}=?)"), rusqlite::params_from_iter(position_values), |r| r.get(0)).map_err(ErrorInput::from)?;
            if !exists {
                return Err(error("Invalid Change cursor position").into());
            }
        }
        let mut rows;
        let capacity = i64::from(query.limit) + 1;
        if let Some(c) = &cursor {
            let mut same = values.clone();
            same.extend([SqlValue::Integer(c.key), SqlValue::Text(c.id.clone())]);
            rows = window_rows(
                &tx,
                &format!("{selection} AND {SORT_KEY}=? AND id>?"),
                same,
                "id",
                capacity,
            )?;
            if rows.len() < capacity as usize {
                let mut later = values;
                later.push(SqlValue::Integer(c.key));
                rows.extend(window_rows(
                    &tx,
                    &format!("{selection} AND {SORT_KEY}>?"),
                    later,
                    &format!("{SORT_KEY},id"),
                    capacity - rows.len() as i64,
                )?);
            }
        } else {
            rows = window_rows(&tx, &selection, values, &format!("{SORT_KEY},id"), capacity)?;
        }
        let has_more = rows.len() > query.limit as usize;
        rows.truncate(query.limit as usize);
        let next_cursor = if has_more {
            let (id, key) = rows.last().unwrap();
            Some(
                serde_json::to_string(&Cursor {
                    project: project.as_str().to_string(),
                    query: query.scope(),
                    version: version.clone(),
                    key: *key,
                    id: id.clone(),
                })
                .map_err(ErrorInput::from)?,
            )
        } else {
            None
        };
        let ids = rows.into_iter().map(|(id, _)| ChangeId::from(id)).collect();
        Ok(ChangeWindow {
            ids,
            next_cursor,
            version,
        })
    }
}

pub(super) struct ChangeWindow {
    pub ids: Vec<ChangeId>,
    pub next_cursor: Option<String>,
    pub version: String,
}

#[cfg(test)]
mod tests;
