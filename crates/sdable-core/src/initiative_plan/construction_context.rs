use crate::{
    authority::{AttemptId, ChangeId},
    authority_storage::AuthorityRepository,
    error::ErrorInput,
    evidence::EvidenceRecord,
    session_context::{CONTEXT_CHANGE_LIMIT, ContextEvidenceEntry, ContextInitiativeGoal},
};
use rusqlite::OptionalExtension;

pub struct InitiativeConstructionContext {
    pub goal: ContextInitiativeGoal,
    pub direct_predecessors: Vec<ChangeId>,
}

#[derive(Default)]
pub struct InitiativePredecessorEvidence {
    pub entries: Vec<ContextEvidenceEntry>,
    pub omitted_count: usize,
    pub originals: Vec<EvidenceRecord>,
}

impl AuthorityRepository {
    pub fn initiative_construction_context(
        &self,
        change: &ChangeId,
    ) -> Result<Option<InitiativeConstructionContext>, ErrorInput> {
        let found = self
            .db
            .query_row(
                "SELECT i.initiative_id,i.title,i.description,m.depends_json
                 FROM initiative_membership AS active
                 JOIN initiatives AS i USING(initiative_id)
                 JOIN initiative_members AS m USING(initiative_id,change_id)
                 WHERE active.change_id=?1",
                [change.as_str()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        found
            .map(|(id, title, description, predecessors)| {
                Ok(InitiativeConstructionContext {
                    goal: ContextInitiativeGoal::new(id, title, &description),
                    direct_predecessors: serde_json::from_str(&predecessors)?,
                })
            })
            .transpose()
    }

    pub fn initiative_predecessor_evidence(
        &self,
        change: &ChangeId,
        attempt: &AttemptId,
        include_originals: bool,
    ) -> Result<InitiativePredecessorEvidence, ErrorInput> {
        let mut result = InitiativePredecessorEvidence::default();
        let count: i64 = self.db.query_row(
            "SELECT count(*) FROM work_evidence
             WHERE change_id=?1 AND json_extract(record_json,'$.attemptId')=?2",
            (change.as_str(), attempt.as_str()),
            |row| row.get(0),
        )?;
        let mut statement = self.db.prepare(
            "SELECT id,json_extract(record_json,'$.summary'),
                    CASE WHEN ?3 THEN record_json END
             FROM work_evidence
             WHERE change_id=?1 AND json_extract(record_json,'$.attemptId')=?2
             ORDER BY id LIMIT ?4",
        )?;
        let mut rows = statement.query((
            change.as_str(),
            attempt.as_str(),
            include_originals,
            CONTEXT_CHANGE_LIMIT as i64,
        ))?;
        while let Some(row) = rows.next()? {
            result.entries.push(ContextEvidenceEntry {
                id: row.get(0)?,
                summary: row.get(1)?,
            });
            if let Some(record) = row.get::<_, Option<String>>(2)? {
                result.originals.push(serde_json::from_str(&record)?);
            }
        }
        result.omitted_count = (count as usize).saturating_sub(result.entries.len());
        Ok(result)
    }
}
