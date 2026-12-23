use super::{range_query::ChangeWindow, *};
use crate::{
    action::ActionStore,
    authority::review::{ReviewComments, ReviewDraft},
    candidate::CandidateStore,
    error::ErrorInput,
    evidence::EvidenceStore,
    work_round::WorkRoundCardStatus,
    work_storage::{ReviewSelection, read_owned_changes_filtered},
};
use std::collections::{BTreeMap, BTreeSet};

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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate_basis: Option<String>,
    pub review_revision: Revision,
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

/// Requirement assessment counts for a Ready card's current candidate.
/// Each current requirement contributes exactly once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequirementSummary {
    pub approved: u64,
    pub not_approved: u64,
    pub unverified: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequirementSummary {
    pub change_id: ChangeId,
    pub revision: Revision,
    pub candidate_basis: Option<String>,
    pub review_revision: Revision,
    /// `None` when the whole assessment is unavailable; an empty requirement set is `Some` with zero counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<RequirementSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardInitiative {
    initiative_id: String,
    number: i64,
    title: String,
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
                changes.candidate_basis, changes.review_revision,
                CASE WHEN changes.stage='Draft' THEN {saved_content} ELSE 0 END,
                CASE WHEN changes.stage='Draft' AND ({current_definition}) THEN 1 ELSE 0 END, i.initiative_id, i.creation_sequence, i.title
             FROM changes LEFT JOIN change_definitions d ON d.change_id=changes.id
             LEFT JOIN initiative_membership m ON m.change_id=changes.id
             LEFT JOIN (SELECT initiative_id, creation_sequence, title FROM initiatives) i ON i.initiative_id=m.initiative_id
             WHERE changes.id IN ({marks})",
            saved_content = crate::authority::SAVED_CHANGE_CONTENT_SQL,
            current_definition = crate::authority::CURRENT_DEFINITION_SQL,
        ))?;
        let mut rows = query.query(rusqlite::params_from_iter(ids.iter().map(ChangeId::as_str)))?;
        let mut found = std::collections::BTreeMap::new();
        while let Some(row) = rows.next()? {
            let id = ChangeId::from(row.get::<_, String>(0)?);
            let stage = serde_json::from_value(Value::String(row.get(2)?))?;
            let initiative = match row.get::<_, Option<String>>(10)? {
                Some(initiative_id) => Some(BoardInitiative {
                    initiative_id,
                    number: row.get(11)?,
                    title: row.get(12)?,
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
                        candidate_basis: row.get(6)?,
                        review_revision: row.get::<_, Option<i64>>(7)?.unwrap_or(0) as u64,
                        has_description: row.get(8)?,
                        has_current_definition: row.get(9)?,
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

    /// Reads requirement assessment counts for the visible Ready cards in one
    /// batch window, without loading full detail projections per card.
    pub fn read_ready_requirement_summaries(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
    ) -> Result<Vec<ChangeRequirementSummary>, ErrorInput> {
        if ids.len() > 100 {
            return Err("Change requirement summary batch exceeds limit".into());
        }
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut unique = Vec::with_capacity(ids.len());
        for id in ids {
            if !unique.contains(id) {
                unique.push(id.clone());
            }
        }
        self.with_read_snapshot(|repository| {
            let bases = load_summary_bases(&repository.db, project, &unique)?;
            let ready_ids: Vec<ChangeId> = unique
                .iter()
                .filter(|id| bases.get(*id).is_some_and(|base| base.stage == Stage::Ready))
                .cloned()
                .collect();
            let (requirements, invalid_requirements) =
                load_ready_requirements(&repository.db, &ready_ids)?;
            let (latest_reviews, invalid_reviews) =
                load_latest_submitted_reviews(&repository.db, &ready_ids)?;
            let actions = read_owned_changes_filtered::<ActionStore>(
                &repository.db,
                project,
                &ready_ids,
                true,
                &["work_actions", "work_round_submissions"],
            )?;
            let evidence = read_owned_changes_filtered::<EvidenceStore>(
                &repository.db,
                project,
                &ready_ids,
                true,
                &["work_evidence", "work_bindings", "work_reviews"],
            )?;
            let candidates = read_owned_changes_filtered::<CandidateStore>(
                &repository.db,
                project,
                &ready_ids,
                true,
                &["work_candidates"],
            )?;
            let mut results = Vec::with_capacity(unique.len());
            for id in unique {
                let Some(base) = bases.get(&id) else {
                    continue;
                };
                let summary = if base.stage == Stage::Ready
                    && !invalid_requirements.contains(&id)
                    && !invalid_reviews.contains(&id)
                    && !matches!(actions.get(&id), Some(None))
                    && !matches!(evidence.get(&id), Some(None))
                    && !matches!(candidates.get(&id), Some(None))
                {
                    let requirements = requirements
                        .get(&id)
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    let latest_review = latest_reviews.get(&id);
                    match (
                        actions.get(&id).and_then(Option::as_ref),
                        evidence.get(&id).and_then(Option::as_ref),
                        candidates.get(&id).and_then(Option::as_ref),
                    ) {
                        (Some(actions), Some(evidence), Some(candidates)) => {
                            summarize_ready_requirements(
                                project,
                                base,
                                requirements,
                                latest_review,
                                actions,
                                evidence,
                                candidates,
                            )
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                results.push(ChangeRequirementSummary {
                    change_id: id,
                    revision: base.revision,
                    candidate_basis: base.candidate_basis.clone(),
                    review_revision: base.review_revision,
                    summary,
                });
            }
            Ok(results)
        })
    }
}

#[derive(Clone)]
struct SummaryChangeBase {
    id: ChangeId,
    title: String,
    stage: Stage,
    revision: u64,
    attempt_id: Option<AttemptId>,
    candidate_basis: Option<String>,
    review_revision: u64,
    frozen_definition_json: Option<String>,
}

fn load_summary_bases(
    db: &rusqlite::Connection,
    project: &ProjectId,
    ids: &[ChangeId],
) -> Result<BTreeMap<ChangeId, SummaryChangeBase>, ErrorInput> {
    let mut bases = BTreeMap::new();
    if ids.is_empty() {
        return Ok(bases);
    }
    let marks = vec!["?"; ids.len()].join(",");
    let mut statement = db
        .prepare(&format!(
            "SELECT id,title,stage,revision,current_attempt_id,candidate_basis,review_revision,frozen_definition_json
             FROM changes WHERE id IN ({marks}) AND {}=?",
            read::PROJECT_OWNER
        ))
        .map_err(ErrorInput::source)?;
    let mut rows = statement
        .query(rusqlite::params_from_iter(
            ids.iter()
                .map(ChangeId::as_str)
                .chain(std::iter::once(project.as_str())),
        ))
        .map_err(ErrorInput::source)?;
    while let Some(row) = rows.next().map_err(ErrorInput::source)? {
        let id = ChangeId::from(row.get::<_, String>(0).map_err(ErrorInput::source)?);
        let stage: Stage = serde_json::from_value(Value::String(
            row.get::<_, String>(2).map_err(ErrorInput::source)?,
        ))?;
        let revision = u64::try_from(row.get::<_, i64>(3).map_err(ErrorInput::source)?)
            .map_err(ErrorInput::source)?;
        let review_revision =
            u64::try_from(row.get::<_, i64>(6).map_err(ErrorInput::source)?)
                .map_err(ErrorInput::source)?;
        bases.insert(
            id.clone(),
            SummaryChangeBase {
                id,
                title: row.get(1).map_err(ErrorInput::source)?,
                stage,
                revision,
                attempt_id: row
                    .get::<_, Option<String>>(4)
                    .map_err(ErrorInput::source)?
                    .map(AttemptId::from),
                candidate_basis: row.get(5).map_err(ErrorInput::source)?,
                review_revision,
                frozen_definition_json: row.get(7).map_err(ErrorInput::source)?,
            },
        );
    }
    Ok(bases)
}

fn load_ready_requirements(
    db: &rusqlite::Connection,
    ready_ids: &[ChangeId],
) -> Result<(BTreeMap<ChangeId, Vec<RequirementRecord>>, BTreeSet<ChangeId>), ErrorInput> {
    let mut values: BTreeMap<ChangeId, Vec<RequirementRecord>> = BTreeMap::new();
    let mut invalid = BTreeSet::new();
    if ready_ids.is_empty() {
        return Ok((values, invalid));
    }
    let marks = vec!["?"; ready_ids.len()].join(",");
    let mut statement = db
        .prepare(&format!(
            "SELECT id,change_id,kind,spec,operation,content,scenarios_json,content_fingerprint
             FROM change_requirements WHERE change_id IN ({marks})
             ORDER BY change_id,ordinal"
        ))
        .map_err(ErrorInput::source)?;
    let mut rows = statement
        .query(rusqlite::params_from_iter(
            ready_ids.iter().map(ChangeId::as_str),
        ))
        .map_err(ErrorInput::source)?;
    while let Some(row) = rows.next().map_err(ErrorInput::source)? {
        let id: String = row.get(0).map_err(ErrorInput::source)?;
        let change_id = ChangeId::from(row.get::<_, String>(1).map_err(ErrorInput::source)?);
        if invalid.contains(&change_id) {
            continue;
        }
        let value = serde_json::json!({
            "id": id,
            "changeId": change_id,
            "kind": row.get::<_, String>(2).map_err(ErrorInput::source)?,
            "spec": row.get::<_, String>(3).map_err(ErrorInput::source)?,
            "operation": row.get::<_, String>(4).map_err(ErrorInput::source)?,
            "content": row.get::<_, String>(5).map_err(ErrorInput::source)?,
            "scenarios": serde_json::from_str::<Value>(
                &row.get::<_, String>(6).map_err(ErrorInput::source)?
            ).unwrap_or(Value::Null),
            "contentFingerprint": row.get::<_, String>(7).map_err(ErrorInput::source)?,
        });
        match serde_json::from_value::<RequirementRecord>(value) {
            Ok(requirement) => values.entry(change_id).or_default().push(requirement),
            Err(_) => {
                invalid.insert(change_id);
            }
        }
    }
    Ok((values, invalid))
}

fn load_latest_submitted_reviews(
    db: &rusqlite::Connection,
    ready_ids: &[ChangeId],
) -> Result<(BTreeMap<ChangeId, ReviewDraft>, BTreeSet<ChangeId>), ErrorInput> {
    let mut reviews = BTreeMap::new();
    let mut invalid = BTreeSet::new();
    if ready_ids.is_empty() {
        return Ok((reviews, invalid));
    }
    let marks = vec!["?"; ready_ids.len()].join(",");
    let mut statement = db
        .prepare(&format!(
            "SELECT r.change_id,r.candidate_basis,r.revision,r.comments_json
             FROM change_reviews r
             WHERE r.kind='submitted' AND r.change_id IN ({marks})
               AND r.ordinal=(SELECT MAX(m.ordinal) FROM change_reviews m
                 WHERE m.change_id=r.change_id AND m.kind='submitted')
             ORDER BY r.change_id"
        ))
        .map_err(ErrorInput::source)?;
    let mut rows = statement
        .query(rusqlite::params_from_iter(
            ready_ids.iter().map(ChangeId::as_str),
        ))
        .map_err(ErrorInput::source)?;
    while let Some(row) = rows.next().map_err(ErrorInput::source)? {
        let change_id = ChangeId::from(row.get::<_, String>(0).map_err(ErrorInput::source)?);
        let candidate_basis: String = row.get(1).map_err(ErrorInput::source)?;
        let revision = match u64::try_from(row.get::<_, i64>(2).map_err(ErrorInput::source)?) {
            Ok(revision) => revision,
            Err(_) => {
                invalid.insert(change_id);
                continue;
            }
        };
        let comments: ReviewComments = match serde_json::from_str(
            &row.get::<_, String>(3).map_err(ErrorInput::source)?,
        ) {
            Ok(comments) => comments,
            Err(_) => {
                invalid.insert(change_id);
                continue;
            }
        };
        reviews.insert(
            change_id,
            ReviewDraft {
                candidate_basis,
                revision,
                draft_version: crate::authority::review::comments_version(&comments),
                comments,
            },
        );
    }
    Ok((reviews, invalid))
}

fn build_ready_change(
    project: &ProjectId,
    base: &SummaryChangeBase,
    requirements: &[RequirementRecord],
) -> Option<ChangeRecord> {
    let frozen = match &base.frozen_definition_json {
        Some(raw) => serde_json::from_str::<Value>(raw).ok()?,
        None => Value::Null,
    };
    let requirement_keys: Vec<&str> = requirements
        .iter()
        .map(|requirement| requirement.id.as_str())
        .collect();
    let value = serde_json::json!({
        "id": &base.id,
        "projectId": project,
        "title": &base.title,
        "stage": &base.stage,
        "revision": base.revision,
        "attemptId": &base.attempt_id,
        "frozenDefinition": frozen,
        "candidateBasis": &base.candidate_basis,
        "reviewRevision": base.review_revision,
        "requirementKeys": requirement_keys,
        "requirements": requirements,
    });
    serde_json::from_value::<ChangeRecord>(value).ok()
}

fn summarize_ready_requirements(
    project: &ProjectId,
    base: &SummaryChangeBase,
    requirements: &[RequirementRecord],
    latest_review: Option<&ReviewDraft>,
    actions: &ActionStore,
    evidence: &EvidenceStore,
    candidates: &CandidateStore,
) -> Option<RequirementSummary> {
    let change = build_ready_change(project, base, requirements)?;
    if change.requirements.is_empty() {
        return Some(RequirementSummary::default());
    }
    let mut authority = AuthorityStore::default();
    if let Some(review) = latest_review {
        authority.set_latest_rework_review_for_summary(change.id.clone(), review.clone());
    }
    let selection = ReviewSelection::new(actions, evidence, candidates);
    let statuses = selection
        .read_recorded_requirement_statuses(&change, &authority)
        .ok()?;
    if statuses.len() != change.requirements.len() {
        return None;
    }
    let mut summary = RequirementSummary::default();
    for status in statuses {
        match status {
            crate::change_read_projection::RequirementReadStatus::Approved => {
                summary.approved += 1;
            }
            crate::change_read_projection::RequirementReadStatus::NotApproved => {
                summary.not_approved += 1;
            }
            crate::change_read_projection::RequirementReadStatus::Unverified => {
                summary.unverified += 1;
            }
        }
    }
    Some(summary)
}
