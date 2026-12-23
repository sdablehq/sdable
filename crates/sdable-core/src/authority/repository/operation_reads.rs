use super::*;
use crate::error::ErrorInput;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftStartBasis {
    pub id: ChangeId,
    pub project_id: ProjectId,
    pub stage: Stage,
    pub revision: Revision,
    pub title: String,
    pub description: String,
    pub definition_fingerprint: Option<String>,
    #[serde(skip)]
    pub destination_ref: Option<String>,
    #[serde(skip)]
    pub observation: Option<DraftGitObservation>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReworkReviewBasis {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub revision: Revision,
    pub stage: Stage,
    pub candidate_basis: Option<String>,
    pub requirement_keys: Vec<String>,
    pub scope: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous: Option<serde_json::Value>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatReadyBasis {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub source_turn_id: crate::session::TurnId,
    pub revision: Revision,
    pub title: String,
}

impl AuthorityRepository {
    pub fn draft_start_basis(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        minimum_revision: Revision,
    ) -> Result<Option<DraftStartBasis>, ErrorInput> {
        let minimum_revision = i64::try_from(minimum_revision).map_err(ErrorInput::source)?;
        let row = self.db.query_row(
            &format!("SELECT c.revision,c.title,c.description,d.fingerprint,c.destination_ref,c.observation_json
             FROM changes c LEFT JOIN change_definitions d ON d.change_id=c.id
             WHERE {}=?1 AND c.id=?2 AND c.stage='Draft' AND c.revision>=?3", read::PROJECT_OWNER),
            (project.as_str(), change.as_str(), minimum_revision),
            |row| Ok((
                row.get::<_, i64>(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get::<_, Option<String>>(4)?, row.get::<_, Option<String>>(5)?,
            )),
        ).optional().map_err(ErrorInput::from)?;
        row.map(
            |(
                revision,
                title,
                description,
                definition_fingerprint,
                destination_ref,
                observation,
            )| {
                let observation = observation
                    .as_deref()
                    .map(serde_json::from_str)
                    .transpose()
                    .map_err(ErrorInput::from)?;
                Ok(DraftStartBasis {
                    id: change.clone(),
                    project_id: project.clone(),
                    stage: Stage::Draft,
                    revision: u64::try_from(revision).map_err(ErrorInput::source)?,
                    title,
                    description,
                    definition_fingerprint,
                    destination_ref,
                    observation,
                })
            },
        )
        .transpose()
    }

    pub fn chat_ready_basis(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<ChatReadyBasis>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            let row: Option<(String, i64, String, Option<bool>)> = reader.db.query_row(
                &format!(
                    "WITH current_change AS (
                        SELECT c.current_attempt_id AS attempt_id,c.candidate_basis AS basis,c.revision,c.review_revision,c.title
                        FROM changes c JOIN attempts a ON a.id=c.current_attempt_id AND a.change_id=c.id
                        WHERE {}=?1 AND c.id=?2 AND c.stage='Ready' AND a.state='Bound'
                              AND c.candidate_basis IS NOT NULL AND c.frozen_definition_json IS NOT NULL
                     ), latest_receipts AS (
                        SELECT s.id,a.id AS execution_id,COALESCE(json_extract(s.record_json,'$.result.reviewRevision'),json_extract(s.record_json,'$.result.revision')) AS revision,
                               json_extract(s.record_json,'$.result.review.reviewSessionId') AS review_session,
                               json_extract(a.record_json,'$.status') AS action_status,
                               json_extract(a.record_json,'$.materialBasis') AS action_basis,
                               json_extract(a.record_json,'$.resultSourceTurnId') AS source_turn_id
                        FROM current_change c
                        JOIN work_round_submissions s ON s.change_id=?2
                        JOIN work_actions a ON a.change_id=s.change_id AND a.id=s.action_id
                        WHERE json_extract(s.record_json,'$.status')='completed'
                          AND json_extract(s.record_json,'$.result.status')='ready'
                          AND json_extract(s.record_json,'$.result.changeId')=?2
                          AND json_extract(s.record_json,'$.result.candidateBasis')=c.basis
                          AND json_extract(a.record_json,'$.kind')='implementChange'
                          AND json_extract(a.record_json,'$.attemptId')=c.attempt_id
                          AND COALESCE(json_extract(s.record_json,'$.result.reviewRevision'),json_extract(s.record_json,'$.result.revision'))<=c.review_revision
                          AND COALESCE(json_extract(s.record_json,'$.result.reviewRevision'),json_extract(s.record_json,'$.result.revision'))>COALESCE(
                              (SELECT revision FROM change_reviews WHERE change_id=?2 AND kind='submitted'
                               ORDER BY ordinal DESC LIMIT 1),-1)
                        ORDER BY revision DESC LIMIT 2
                     ), current_receipt AS (
                        SELECT * FROM latest_receipts WHERE revision=(SELECT MAX(revision) FROM latest_receipts)
                     ), candidates AS (
                        SELECT json_extract(k.record_json,'$.reviewBasis.reviewSessionId') AS review_session
                        FROM current_change c JOIN current_receipt r
                        JOIN work_candidates k ON k.change_id=?2
                        WHERE json_extract(k.record_json,'$.attemptId')=c.attempt_id
                          AND json_extract(k.record_json,'$.candidateBasis')=c.basis
                          AND json_extract(k.record_json,'$.sealed')=1
                          AND json_extract(k.record_json,'$.reviewBasis.readyRequestId')=r.id
                        LIMIT 2
                     )
                     SELECT r.source_turn_id,c.revision,c.title,p.failed
                     FROM current_change c CROSS JOIN current_receipt r
                     LEFT JOIN change_accept_progress p ON p.change_id=?2 AND p.done=0 AND (
                         json_extract(p.presented_basis_json,'$.candidateBasis')=c.basis OR
                         (p.presented_basis_json IS NULL AND p.revision=c.revision)
                     )
                     WHERE (SELECT COUNT(*) FROM current_receipt)=1 AND (SELECT COUNT(*) FROM candidates)=1
                       AND (r.review_session IS NULL OR r.review_session=(SELECT review_session FROM candidates))
                       AND r.action_status='completed' AND r.action_basis=c.basis AND r.source_turn_id IS NOT NULL
                       AND NOT EXISTS (
                           SELECT 1 FROM work_actions newer WHERE newer.change_id=?2
                             AND json_extract(newer.record_json,'$.kind')='implementChange'
                             AND json_extract(newer.record_json,'$.supersedesExecutionId')=r.execution_id
                       )",
                    read::PROJECT_OWNER
                ),
                (project.as_str(), change.as_str()),
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            ).optional().map_err(ErrorInput::from)?;
            let Some((source_turn_id, revision, title, accept_failed)) = row else {
                return Ok(None);
            };
            if accept_failed == Some(false) {
                return Ok(None);
            }
            if accept_failed == Some(true)
                && let Some(progress) = reader.accept_progress(change)?
                && crate::change_runtime::accept_progress_requires_recovery(&progress, |id| {
                    reader.effect_receipt(id)
                })?
            {
                return Ok(None);
            }
            Ok(Some(ChatReadyBasis {
                project_id: project.clone(),
                change_id: change.clone(),
                source_turn_id: crate::session::TurnId::from(source_turn_id),
                revision: u64::try_from(revision).map_err(ErrorInput::source)?,
                title,
            }))
        })
    }

    pub fn review_draft(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<review::ReviewDraft>, ErrorInput> {
        let (stage, revision, candidate_basis, saved_candidate, saved_revision, comments, locked) = self.db.query_row(
            &format!("SELECT c.stage,c.review_revision,c.candidate_basis,r.candidate_basis,r.revision,r.comments_json,
                        COALESCE(a.failed=0,0)
                 FROM changes c
                 LEFT JOIN change_reviews r ON r.change_id=c.id AND r.kind='draft' AND r.ordinal=0
                 LEFT JOIN change_accept_progress a ON a.change_id=c.id
                 WHERE {}=?1 AND c.id=?2", read::PROJECT_OWNER),
            (project.as_str(), change.as_str()),
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get(2)?,
                      row.get::<_, Option<String>>(3)?, row.get::<_, Option<i64>>(4)?, row.get::<_, Option<String>>(5)?, row.get(6)?)),
        ).optional().map_err(ErrorInput::from)?.ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
        let saved = saved_candidate
            .map(|candidate_basis| {
                let comments: review::ReviewComments = serde_json::from_str(
                    comments
                        .as_deref()
                        .ok_or("Saved Review is missing its comments")?,
                )
                .map_err(ErrorInput::from)?;
                Ok::<_, ErrorInput>(review::ReviewDraft {
                    candidate_basis,
                    revision: u64::try_from(
                        saved_revision.ok_or("Saved Review is missing its revision")?,
                    )
                    .map_err(ErrorInput::source)?,
                    draft_version: review::comments_version(&comments),
                    comments,
                })
            })
            .transpose()?;
        review::draft_for_facts(
            saved,
            serde_json::from_value(Value::String(stage)).map_err(ErrorInput::from)?,
            candidate_basis,
            u64::try_from(revision).map_err(ErrorInput::source)?,
            locked,
        )
        .map_err(ErrorInput::message)
    }

    pub fn rework_review_basis(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<ReworkReviewBasis, ErrorInput> {
        self.with_read_snapshot(|reader| {
            let (stage, revision, candidate_basis): (String, i64, Option<String>) = reader
                .db
                .query_row(
                    &format!(
                        "SELECT stage,revision,candidate_basis FROM changes WHERE {}=?1 AND id=?2",
                        read::PROJECT_OWNER
                    ),
                    (project.as_str(), change.as_str()),
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()
                .map_err(ErrorInput::from)?
                .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
            let stage = serde_json::from_value(Value::String(stage)).map_err(ErrorInput::from)?;
            let mut requirement_keys = vec![];
            let mut scope=vec![];
            let mut previous=None;
            if stage==Stage::Ready {
                let raw:Option<String>=reader.db.query_row("SELECT delivery_json FROM change_definitions WHERE change_id=?1",
                    [change.as_str()],|row|row.get(0)).optional()?.flatten();
                let definition:Option<crate::authority::delivery::DeliveryDefinition>=raw.as_deref().map(serde_json::from_str).transpose()?;
                let mut references=std::collections::BTreeMap::new();
                if let Some(d)=definition {
                    for (record,req) in d.project(change).into_iter().zip(d.requirements) {
                        references.insert(record.id.as_str().to_owned(),req.versions);
                    }
                }
                let mut stmt=reader.db.prepare("SELECT id,content FROM change_requirements WHERE change_id=?1 ORDER BY ordinal")?;
                let mut rows=stmt.query([change.as_str()])?;
                while let Some(row)=rows.next()?{
                    let id:String=row.get(0)?;
                    let versions=references.remove(&id).unwrap_or_default();
                    scope.push(serde_json::json!({"id":id,"content":row.get::<_,String>(1)?,"versions":versions}));
                    requirement_keys.push(id);
                }
                let last=reader.db.query_row(
                    "SELECT candidate_basis,comments_json FROM change_reviews WHERE change_id=?1 AND kind='submitted' ORDER BY ordinal DESC LIMIT 1",
                    [change.as_str()],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional()?;
                if let Some((basis,comments))=last {
                    let saved:review::ReviewComments=serde_json::from_str(&comments)?;
                    if !saved.observations.is_empty() && candidate_basis.as_deref()!=Some(&basis){
                        previous=Some(serde_json::json!({"candidateBasis":basis,"observations":saved.observations}));
                    }
                }
            }
            Ok(ReworkReviewBasis {
                project_id: project.clone(),
                change_id: change.clone(),
                revision: u64::try_from(revision).map_err(ErrorInput::source)?,
                stage,
                candidate_basis,
                requirement_keys, scope, previous,
            })
        })
    }
}
