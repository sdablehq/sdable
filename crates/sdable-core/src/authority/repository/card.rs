use super::{range_query::ChangeWindow, *};
use crate::{error::ErrorInput, work_round::WorkRoundCardStatus};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeCardRecord {
    pub id: ChangeId,
    pub project_id: ProjectId,
    pub title: String,
    pub stage: Stage,
    pub revision: Revision,
    pub created_at_ms: Option<u64>,
    pub stage_entered_at_ms: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub has_description: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub has_current_definition: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeCard {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initiative: Option<BoardInitiative>,
    pub change: ChangeCardRecord,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_round: Option<WorkRoundCardStatus>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardInitiative {
    initiative_id: String,
    number: i64,
}

#[derive(Debug, Default)]
pub struct ChangeCardBatch {
    pub items: Vec<ChangeCard>,
    pub missing: Vec<ChangeId>,
}

impl AuthorityRepository {
    pub fn read_change_cards(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
    ) -> Result<ChangeCardBatch, ErrorInput> {
        if ids.len() > 100 {
            return Err("Change card batch exceeds limit".into());
        }
        if ids.is_empty() {
            return Ok(ChangeCardBatch::default());
        }
        let marks = vec!["?"; ids.len()].join(",");
        let mut query = self.db.prepare(&format!(
            "SELECT changes.id,changes.title,changes.stage,changes.revision,changes.created_at_ms,changes.stage_entered_at_ms,
                CASE WHEN changes.stage='Draft' THEN {saved_content} ELSE 0 END,
                CASE WHEN changes.stage='Draft' AND ({current_definition}) THEN 1 ELSE 0 END, i.initiative_id, i.creation_sequence
             FROM changes LEFT JOIN change_definitions d ON d.change_id=changes.id
             LEFT JOIN initiative_membership m ON m.change_id=changes.id
             LEFT JOIN (SELECT initiative_id, creation_sequence FROM initiatives) i ON i.initiative_id=m.initiative_id
             WHERE changes.id IN ({marks})",
            saved_content = crate::authority::SAVED_CHANGE_CONTENT_SQL,
            current_definition = crate::authority::CURRENT_DEFINITION_SQL,
        ))?;
        let mut rows = query.query(rusqlite::params_from_iter(ids.iter().map(ChangeId::as_str)))?;
        let mut found = std::collections::BTreeMap::new();
        while let Some(row) = rows.next()? {
            let id = ChangeId::from(row.get::<_, String>(0)?);
            let stage = serde_json::from_value(Value::String(row.get(2)?))?;
            let initiative = match row.get::<_, Option<String>>(8)? {
                Some(initiative_id) => Some(BoardInitiative {
                    initiative_id,
                    number: row.get(9)?,
                }),
                None => None,
            };
            found.insert(
                id.clone(),
                ChangeCard {
                    initiative,
                    change: ChangeCardRecord {
                        id,
                        project_id: project.clone(),
                        title: row.get(1)?,
                        stage,
                        revision: row.get::<_, i64>(3)? as u64,
                        created_at_ms: row.get::<_, Option<i64>>(4)?.map(|ms| ms as u64),
                        stage_entered_at_ms: row.get::<_, Option<i64>>(5)?.map(|ms| ms as u64),
                        has_description: row.get(6)?,
                        has_current_definition: row.get(7)?,
                    },
                    work_round: None,
                },
            );
        }
        let mut batch = ChangeCardBatch::default();
        let mut seen = std::collections::BTreeSet::new();
        for id in ids.iter().filter(|id| seen.insert(*id)) {
            if let Some(card) = found.remove(id) {
                batch.items.push(card);
            } else {
                batch.missing.push(id.clone());
            }
        }
        Ok(batch)
    }

    pub fn query_change_cards(
        &self,
        project: &ProjectId,
        query: &ChangeListQuery,
        epoch: &str,
        include_counts: bool,
    ) -> Result<ChangeQueryPage<ChangeCard>, ErrorInput> {
        query.validate()?;
        if let Some(page) = query.page {
            return self.query_created_page(project, query, page, |_, ids| {
                Ok(self.read_change_cards(project, &ids)?.items)
            });
        }
        let tx = crate::project_storage::read_transaction(&self.db)?;
        let ChangeWindow {
            ids,
            next_cursor,
            version,
        } = self.change_window_in_transaction(&tx, project, query, epoch)?;
        let (matched_count, total_count) = if include_counts {
            self.query_counts_in_transaction(&tx, project, query, &version)?
        } else {
            (0, 0)
        };
        let items = self.read_change_cards(project, &ids)?.items;
        tx.commit()?;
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
}
