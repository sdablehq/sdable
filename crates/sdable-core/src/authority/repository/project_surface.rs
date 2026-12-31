use super::*;
use crate::error::ErrorInput;

impl AuthorityRepository {
}

impl AuthorityRepository {
    pub fn change_titles_and_stages(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
    ) -> Result<std::collections::BTreeMap<ChangeId, (String, Stage)>, ErrorInput> {
        if ids.len() > 100 {
            return Err(error("Change identity batch exceeds limit").into());
        }
        if ids.is_empty() {
            return Ok(Default::default());
        }
        let marks = vec!["?"; ids.len()].join(",");
        let mut values = vec![SqlValue::Text(project.as_str().into())];
        values.extend(ids.iter().map(|id| SqlValue::Text(id.as_str().into())));
        let mut statement = self.db.prepare(&format!(
            "SELECT id,title,stage FROM changes WHERE {}=? AND id IN ({marks})",
            read::PROJECT_OWNER
        ))?;
        let rows = statement.query_map(rusqlite::params_from_iter(values), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?))
        })?;
        rows.map(|row| {
            let (id, title, stage) = row?;
            Ok((id.into(), (title, serde_json::from_value(Value::String(stage))?)))
        }).collect()
    }

    pub fn change_navigation_summary(
        &self,
        change: &ChangeId,
    ) -> Result<(String, Stage, u64), ErrorInput> {
        let (title, stage, revision): (String, String, u64) = self.db.query_row(
            "SELECT title,stage,revision FROM changes WHERE id=?1",
            [change.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)? as u64)),
        ).optional()?.ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
        Ok((title, serde_json::from_value(Value::String(stage))?, revision))
    }

    pub fn change_stages(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
    ) -> Result<std::collections::BTreeMap<ChangeId, Stage>, ErrorInput> {
        if ids.len() > 100 {
            return Err(error("Change stage summary batch exceeds limit").into());
        }
        if ids.is_empty() {
            return Ok(Default::default());
        }
        let marks = vec!["?"; ids.len()].join(",");
        let mut values = vec![SqlValue::Text(project.as_str().into())];
        values.extend(ids.iter().map(|id| SqlValue::Text(id.as_str().into())));
        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT id,stage FROM changes WHERE {}=? AND id IN ({marks})",
                read::PROJECT_OWNER
            ))
            .map_err(ErrorInput::from)?;
        let pairs = stmt
            .query_map(rusqlite::params_from_iter(values), |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(ErrorInput::from)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorInput::from)?;
        pairs
            .into_iter()
            .map(|(id, stage)| {
                Ok((
                    id.into(),
                    serde_json::from_value(Value::String(stage)).map_err(ErrorInput::from)?,
                ))
            })
            .collect()
    }
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeCountProjection {
    pub matched_count: u64,
    pub total_count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_stoppable_changes: Option<bool>,
}

impl AuthorityRepository {
    pub fn query_change_counts(
        &self,
        project: &ProjectId,
        queries: &[ChangeListQuery],
        epoch: &str,
    ) -> Result<Vec<ChangeCountProjection>, ErrorInput> {
        if queries.len() > 100 {
            return Err(error("Change count batch exceeds limit").into());
        }
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let version = self.change_range_version(&tx, epoch)?;
        let result = queries
            .iter()
            .map(|query| {
                let (matched_count, total_count) =
                    self.query_counts_in_transaction(&tx, project, query, &version)?;
                Ok(ChangeCountProjection {
                    matched_count,
                    total_count,
                    has_stoppable_changes: None,
                })
            })
            .collect::<Result<Vec<_>, ErrorInput>>()?;
        tx.commit().map_err(ErrorInput::from)?;
        Ok(result)
    }
}

impl AuthorityRepository {
    pub fn match_change_queries(
        &self,
        project: &ProjectId,
        queries: &[ChangeListQuery],
        ids: &[ChangeId],
    ) -> Result<Vec<Vec<ChangeId>>, ErrorInput> {
        self.verify_project_owner(project)?;
        if queries.len() > 100 || ids.len() > 100 {
            return Err(error("Change membership batch exceeds limit").into());
        }
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let result = queries
            .iter()
            .map(|query| {
                query.validate()?;
                if ids.is_empty() {
                    return Ok(vec![]);
                }
                let (mut selection, mut values) = range_query::predicate(query);
                range_query::range_predicate(query, &mut selection, &mut values);
                let marks = vec!["?"; ids.len()].join(",");
                values.extend(ids.iter().map(|id| SqlValue::Text(id.as_str().into())));
                tx.prepare(&format!(
                    "SELECT id FROM changes WHERE {selection} AND id IN ({marks}) ORDER BY id"
                ))
                .map_err(ErrorInput::from)?
                .query_map(rusqlite::params_from_iter(values), |row| {
                    row.get::<_, String>(0).map(ChangeId::from)
                })
                .map_err(ErrorInput::from)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(ErrorInput::from)
            })
            .collect::<Result<Vec<_>, ErrorInput>>()?;
        tx.commit().map_err(ErrorInput::from)?;
        Ok(result)
    }
}
