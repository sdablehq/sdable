use super::*;

pub(super) fn project(
    db: &Connection,
    store: &mut AuthorityStore,
    project: &ProjectId,
) -> Result<(), AuthorityError> {
    let row: Option<(Option<u64>, Option<String>)> = db
        .query_row(
            "SELECT epoch,lease_json FROM project_effect_state WHERE project_id=?1",
            [project.as_str()],
            |r| Ok((r.get::<_, Option<i64>>(0)?.map(|n| n as u64), r.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    if let Some((epoch, lease)) = row {
        if let Some(epoch) = epoch {
            store.epochs.insert(project.clone(), epoch);
        }
        if let Some(lease) = lease {
            store.leases.insert(
                project.clone(),
                serde_json::from_str(&lease).map_err(error)?,
            );
        }
    }
    Ok(())
}

pub(super) fn commands(
    db: &Connection,
    store: &mut AuthorityStore,
    ids: &[CommandId],
) -> Result<(), AuthorityError> {
    for id in ids {
        let row: Option<(String,String)> = db.query_row("SELECT payload_basis,outcome_json FROM authority_command_receipts WHERE domain='authority' AND command_id=?1", [id.as_str()], |r| Ok((r.get(0)?,r.get(1)?))).optional().map_err(error)?;
        if let Some((basis, outcome)) = row {
            store.command_payloads.insert(id.clone(), basis);
            store
                .command_outcomes
                .insert(id.clone(), serde_json::from_str(&outcome).map_err(error)?);
        }
        let row: Option<(String,String)> = db.query_row("SELECT payload_basis,outcome_json FROM authority_command_receipts WHERE domain='review' AND command_id=?1", [id.as_str()], |r| Ok((r.get(0)?,r.get(1)?))).optional().map_err(error)?;
        if let Some((basis, outcome)) = row {
            store.reviews.commands.insert(
                id.clone(),
                (basis, serde_json::from_str(&outcome).map_err(error)?),
            );
        }
    }
    Ok(())
}

pub(super) fn change(
    db: &Connection,
    project_id: &ProjectId,
    id: &ChangeId,
    command_ids: &[CommandId],
    references: &[ChangeId],
) -> Result<AuthorityStore, AuthorityError> {
    AuthorityStore::validate_context_capacity(references)?;
    let mut store = AuthorityStore::default();
    project(db, &mut store, project_id)?;
    one(db, &mut store, id)?;
    if let Some(change) = store.changes.get(id) {
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
    }
    for reference in references {
        one(db, &mut store, reference)?;
    }
    commands(db, &mut store, command_ids)?;
    Ok(store)
}

pub(super) fn change_detail(
    db: &Connection,
    project_id: &ProjectId,
    id: &ChangeId,
) -> Result<AuthorityStore, AuthorityError> {
    let mut store = AuthorityStore::default();
    project(db, &mut store, project_id)?;
    one_content(db, &mut store, id, true, false).map_err(|failure| match failure {
        AuthorityError::ContentDecode(_) => AuthorityError::UnsupportedContentFormat(id.clone()),
        other => other,
    })?;
    Ok(store)
}

pub(super) fn human_decisions(
    db: &Connection,
    store: &mut AuthorityStore,
    change: &ChangeId,
) -> Result<(), AuthorityError> {
    let mut statement = db
        .prepare(
            "SELECT command_id,payload_basis,outcome_json FROM authority_command_receipts
         WHERE domain='authority' AND outcome_kind='AttentionResolution'
           AND json_extract(outcome_json,'$.AttentionResolution.change.id')=?1",
        )
        .map_err(error)?;
    let mut rows = statement.query([change.as_str()]).map_err(error)?;
    while let Some(row) = rows.next().map_err(error)? {
        let id = CommandId::from(row.get::<_, String>(0).map_err(error)?);
        let basis = row.get(1).map_err(error)?;
        let outcome: String = row.get(2).map_err(error)?;
        store.command_payloads.insert(id.clone(), basis);
        store
            .command_outcomes
            .insert(id, serde_json::from_str(&outcome).map_err(error)?);
    }
    Ok(())
}

pub(super) fn one(
    db: &Connection,
    store: &mut AuthorityStore,
    id: &ChangeId,
) -> Result<(), AuthorityError> {
    one_content(db, store, id, false, true).map_err(|failure| match failure {
        AuthorityError::ContentDecode(_) => AuthorityError::UnsupportedContentFormat(id.clone()),
        other => other,
    })
}

pub(super) fn verification(
    db: &Connection,
    project: &ProjectId,
    id: &ChangeId,
    expected_revision: u64,
) -> Result<AuthorityStore, AuthorityError> {
    let mut store = AuthorityStore::default();
    let value = read::project_verification_basis(db, id.as_str())?
        .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()))?;
    decode_change(&mut store, id, value)?;
    let record = &store.changes[id];
    if &record.project_id != project {
        return Err(AuthorityError::ProjectMismatch);
    }
    if record.revision != expected_revision {
        return Err(AuthorityError::StaleRevision {
            expected: expected_revision,
            actual: record.revision,
        });
    }
    let done = record.stage == Stage::Done;
    attempts(db, &mut store, id, true)?;
    submitted_reviews(db, &mut store, id, true)?;
    // Only Done uses the review basis fixed at acceptance.
    if done {
        accept_progress(db, &mut store, id)?;
    }
    Ok(store)
}

fn change_and_attempt(
    db: &Connection,
    store: &mut AuthorityStore,
    id: &ChangeId,
    current_only: bool,
) -> Result<(), AuthorityError> {
    if let Some(value) = read::project_change(db, id.as_str())? {
        decode_change(store, id, value)?;
    }
    attempts(db, store, id, current_only)
}

fn decode_change(
    store: &mut AuthorityStore,
    id: &ChangeId,
    value: Value,
) -> Result<(), AuthorityError> {
    store.changes.insert(
        id.clone(),
        serde_json::from_value(value)
            .map_err(|_| AuthorityError::UnsupportedContentFormat(id.clone()))?,
    );
    Ok(())
}

fn attempts(
    db: &Connection,
    store: &mut AuthorityStore,
    id: &ChangeId,
    current_only: bool,
) -> Result<(), AuthorityError> {
    let attempt_query = if current_only {
        "SELECT id FROM attempts WHERE change_id=?1 AND id=(SELECT current_attempt_id FROM changes WHERE id=?1)"
    } else {
        "SELECT id FROM attempts WHERE change_id=?1"
    };
    for key in keys(db, attempt_query, id.as_str())? {
        let attempt: AttemptRecord = serde_json::from_value(read::imported_record_from(
            db,
            "attempts",
            &key,
            "authority_command_receipts",
        )?)
        .map_err(|e| AuthorityError::ContentDecode(e.to_string()))?;
        store.attempts.insert(attempt.id.clone(), attempt);
    }
    Ok(())
}

fn accept_progress(
    db: &Connection,
    store: &mut AuthorityStore,
    id: &ChangeId,
) -> Result<Option<AcceptProgress>, AuthorityError> {
    if !db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM change_accept_progress WHERE change_id=?1)",
            [id.as_str()],
            |r| r.get::<_, bool>(0),
        )
        .map_err(error)?
    {
        return Ok(None);
    }
    let progress: AcceptProgress = serde_json::from_value(read::imported_record_from(
        db,
        "accept_progress",
        id.as_str(),
        "authority_command_receipts",
    )?)
    .map_err(|e| AuthorityError::ContentDecode(e.to_string()))?;
    store.accept_progress.insert(id.clone(), progress.clone());
    Ok(Some(progress))
}

fn one_content(
    db: &Connection,
    store: &mut AuthorityStore,
    id: &ChangeId,
    runtime_only: bool,
    include_reviews: bool,
) -> Result<(), AuthorityError> {
    change_and_attempt(db, store, id, runtime_only)?;
    let receipt_query = if runtime_only {
        "SELECT id FROM effect_receipts WHERE (change_id=?1 AND (state='Prepared' OR (state<>'Failed' AND description GLOB 'workspace-recovery:*') OR EXISTS (SELECT 1 FROM project_effect_state p WHERE p.project_id=effect_receipts.project_id AND p.lease_json IS NOT NULL AND json_extract(p.lease_json,'$.project_id')=json_extract(effect_receipts.lease_json,'$.project_id') AND json_extract(p.lease_json,'$.holder')=json_extract(effect_receipts.lease_json,'$.holder') AND json_extract(p.lease_json,'$.epoch')=json_extract(effect_receipts.lease_json,'$.epoch') AND json_extract(p.lease_json,'$.fence')=json_extract(effect_receipts.lease_json,'$.fence')))) OR id IN (SELECT json_extract(value,'$.receiptId') FROM change_accept_progress, json_each(steps_json) WHERE change_id=?1)"
    } else {
        "SELECT id FROM effect_receipts WHERE change_id=?1"
    };
    for key in keys(db, receipt_query, id.as_str())? {
        let receipt: EffectReceipt =
            serde_json::from_value(read::imported_record(db, "receipts", &key)?)
                .map_err(|e| AuthorityError::ContentDecode(e.to_string()))?;
        store.receipts.insert(receipt.id.clone(), receipt);
    }
    if let Some(progress) = accept_progress(db, store, id)? {
        if !runtime_only {
            commands(
                db,
                store,
                &[CommandId::from(format!("{}:done", progress.command_id))],
            )?;
        }
    }
    let cleanup_query = if runtime_only {
        "SELECT request_key FROM change_cleanup_progress WHERE change_id=?1 AND (result_json IS NULL OR json_type(workspace_cleanup_json, '$.remainingFailure') = 'object')"
    } else {
        "SELECT request_key FROM change_cleanup_progress WHERE change_id=?1"
    };
    for key in keys(db, cleanup_query, id.as_str())? {
        store.cleanup_progress.insert(
            key.clone(),
            serde_json::from_value(read::imported_record_from(
                db,
                "cleanup_progress",
                &key,
                "authority_command_receipts",
            )?)
            .map_err(|e| AuthorityError::ContentDecode(e.to_string()))?,
        );
    }
    if !runtime_only
        && let Some(accept) = store.accept_progress.get(id)
        && let Some(cleanup) = store.pending_cleanup(id)
    {
        let command = AuthorityStore::handoff_command(cleanup, accept);
        commands(db, store, &[command])?;
    }
    if !include_reviews {
        return Ok(());
    }
    if !runtime_only
        && db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM change_reviews WHERE change_id=?1 AND kind='draft')",
                [id.as_str()],
                |r| r.get::<_, bool>(0),
            )
            .map_err(error)?
    {
        store.reviews.drafts.insert(
            id.clone(),
            serde_json::from_value(read::imported_record(db, "reviews.drafts", id.as_str())?)
                .map_err(|e| AuthorityError::ContentDecode(e.to_string()))?,
        );
    }
    submitted_reviews(db, store, id, runtime_only)
}

fn submitted_reviews(
    db: &Connection,
    store: &mut AuthorityStore,
    id: &ChangeId,
    current_only: bool,
) -> Result<(), AuthorityError> {
    let submitted: Vec<review::ReviewDraft> = if current_only {
        let mut statement = db.prepare("SELECT candidate_basis,revision,comments_json FROM change_reviews WHERE change_id=?1 AND kind='submitted' ORDER BY ordinal DESC LIMIT 1").map_err(error)?;
        let rows = statement
            .query_map([id.as_str()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(error)?;
        let mut values = Vec::new();
        for row in rows {
            let (candidate_basis, revision, comments) = row.map_err(error)?;
            let comments = serde_json::from_str(&comments)
                .map_err(|e| AuthorityError::ContentDecode(e.to_string()))?;
            values.push(review::ReviewDraft {
                candidate_basis,
                revision: u64::try_from(revision).map_err(error)?,
                draft_version: review::comments_version(&comments),
                comments,
            });
        }
        values.reverse();
        values
    } else {
        let mut values: Vec<review::ReviewDraft> =
            serde_json::from_value(read::imported_record(db, "reviews.submitted", id.as_str())?)
                .map_err(|e| AuthorityError::ContentDecode(e.to_string()))?;
        for value in &mut values {
            value.draft_version = review::comments_version(&value.comments);
        }
        values
    };
    if !submitted.is_empty() {
        store.reviews.submitted.insert(id.clone(), submitted);
    }
    Ok(())
}
