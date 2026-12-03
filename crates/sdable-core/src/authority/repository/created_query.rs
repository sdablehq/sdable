use super::*;
use crate::error::ErrorInput;

impl AuthorityRepository {
    pub(super) fn query_created_page<T>(
        &self,
        _project: &ProjectId,
        query: &ChangeListQuery,
        requested_page: u32,
        load: impl FnOnce(&rusqlite::Connection, Vec<ChangeId>) -> Result<Vec<T>, ErrorInput>,
    ) -> Result<ChangeQueryPage<T>, ErrorInput> {
        if requested_page == 0
            || ![10, 20, 50, 100].contains(&query.limit)
            || query.stage.is_some()
            || query.exclude_stage.is_some()
            || query.active_only
            || query.cursor.is_some()
            || query.stage_entered_from_ms.is_some()
            || query.stage_entered_before_ms.is_some()
        {
            return Err(error("Invalid project Change list query").into());
        }
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let mut selection = String::from("1");
        let mut values = Vec::new();
        range_query::range_predicate(query, &mut selection, &mut values);
        let matched_count: u64 = tx
            .query_row(
                &format!("SELECT COUNT(*) FROM changes WHERE {selection}"),
                rusqlite::params_from_iter(&values),
                |row| row.get::<_, i64>(0).map(|count| count as u64),
            )
            .map_err(ErrorInput::from)?;
        let total_count = tx.query_row("SELECT COUNT(*) FROM changes", [], |row| {
            row.get::<_, i64>(0).map(|count| count as u64)
        })?;
        let last = matched_count.div_ceil(u64::from(query.limit)).max(1);
        let page = u64::from(requested_page).min(last) as u32;
        values.push(SqlValue::Integer(i64::from(query.limit)));
        values.push(SqlValue::Integer(
            i64::from(page - 1) * i64::from(query.limit),
        ));
        let ids = tx.prepare(&format!("SELECT id FROM changes WHERE {selection} ORDER BY created_at_ms DESC,id ASC LIMIT ? OFFSET ?"))
            .map_err(ErrorInput::from)?.query_map(rusqlite::params_from_iter(&values), |row| row.get::<_, String>(0).map(ChangeId::from))
            .map_err(ErrorInput::from)?.collect::<Result<Vec<_>, _>>().map_err(ErrorInput::from)?;
        let items = load(&tx, ids)?;
        let external: i64 = tx
            .query_row("PRAGMA data_version", [], |row| row.get::<_, i64>(0))
            .map_err(ErrorInput::from)?;
        let version = format!("created:{external}:{}", self.db.total_changes());
        tx.commit().map_err(ErrorInput::from)?;
        Ok(ChangeQueryPage {
            counts_deferred: false,
            items,
            next_cursor: None,
            matched_count,
            total_count,
            version,
            page: Some(page),
        })
    }
}
