use super::*;
#[path = "history.rs"]
mod history;

pub(super) fn delta(
    db: &Connection,
    before: &AuthorityStore,
    after: &AuthorityStore,
) -> Result<(), AuthorityError> {
    for (id, old) in &before.changes {
        if !after.changes.contains_key(id) {
            db.execute("DELETE FROM authority_command_receipts WHERE domain='review' AND CASE WHEN json_valid(payload_basis) THEN json_extract(payload_basis,'$[1]')=?1 ELSE 0 END", [id.as_str()]).map_err(error)?;
            db.execute(
                "DELETE FROM change_reviews WHERE change_id=?1",
                [id.as_str()],
            )
            .map_err(error)?;
            db.execute("UPDATE changes SET revision=revision+1 WHERE id IN (SELECT change_id FROM change_context_links WHERE context_change_id=?1)", [id.as_str()]).map_err(error)?;
            db.execute(
                "DELETE FROM change_context_links WHERE context_change_id=?1 OR change_id=?1",
                [id.as_str()],
            )
            .map_err(error)?;
            if old.delivery.is_some() {
                crate::experiment::release_owner(db, &format!("definition:{}", id.as_str()))
                    .map_err(error)?;
            }
            for table in ["change_requirements", "change_definitions"] {
                db.execute(
                    &format!("DELETE FROM {table} WHERE change_id=?1"),
                    [id.as_str()],
                )
                .map_err(error)?;
            }
            db.execute("DELETE FROM changes WHERE id=?1", [id.as_str()])
                .map_err(error)?;
            crate::orchestration::queue::forget_change(db, &old.project_id, id).map_err(error)?;
        }
        if !after.changes.contains_key(id)
            || (old.stage != Stage::Cancelled && after.changes[id].stage == Stage::Cancelled)
        {
            super::cleanup::clear_history(db, id)?;
        }
    }
    for (id, change) in &after.changes {
        let old = before
            .changes
            .get(id)
            .ok_or_else(|| error("Creation must use the SQL identity allocator"))?;
        if change == old {
            continue;
        }
        let value = encode(change)?;
        write::update(
            db,
            "changes",
            write::CHANGE_FIELDS,
            &value,
            "id",
            id.as_str(),
        )?;
        if old.stage == Stage::Draft && change.stage == Stage::Running && change.delivery.is_some() {
            crate::session::SessionStore::freeze_worker_discussion(db, id).map_err(error)?;
        }
        if change.stage != old.stage {
            crate::orchestration::queue::observe_change_readiness(db, &change.project_id, id)
                .map_err(error)?;
        }
        if change.definition_edit_revision != old.definition_edit_revision {
            db.execute(
                "UPDATE changes SET definition_edit_revision=?1 WHERE id=?2",
                rusqlite::params![
                    i64::try_from(change.definition_edit_revision).map_err(error)?,
                    id.as_str()
                ],
            )
            .map_err(error)?;
        }
        if change.review_revision != old.review_revision {
            db.execute(
                "UPDATE changes SET review_revision=?1 WHERE id=?2",
                rusqlite::params![
                    i64::try_from(change.review_revision).map_err(error)?,
                    id.as_str()
                ],
            )
            .map_err(error)?;
        }
        if change.delivery != old.delivery {
            let owner = format!("definition:{}", id.as_str());
            if let Some(definition) = &change.delivery {
                definition.pin(db, id)?;
            }
            if let Some(old) = &old.delivery {
                for item in &old.materials {
                    if !change
                        .delivery
                        .as_ref()
                        .is_some_and(|d| d.materials.contains(item))
                    {
                        db.execute(
                            "DELETE FROM exploration_holds WHERE owner=?1 AND version=?2",
                            (&owner, &item.version),
                        )
                        .map_err(error)?;
                    }
                }
            }
        }
        if change.definition_fingerprint != old.definition_fingerprint
            || change.definition_documents != old.definition_documents
            || change.delivery != old.delivery
            || change.spec_impacts != old.spec_impacts
        {
            write::update(
                db,
                "change_definitions",
                &[
                    ("fingerprint", "definitionFingerprint"),
                    ("documents_json", "definitionDocuments"),
                    ("delivery_json", "delivery"),
                    ("spec_impacts_json", "specImpacts"),
                ],
                &value,
                "change_id",
                id.as_str(),
            )?;
        }
        if change.requirements != old.requirements {
            db.execute(
                "DELETE FROM change_requirements WHERE change_id=?1",
                [id.as_str()],
            )
            .map_err(error)?;
            for (ordinal, requirement) in change.requirements.iter().enumerate() {
                write::insert(
                    db,
                    "change_requirements",
                    write::REQUIREMENT_FIELDS,
                    &encode(requirement)?,
                    &[("ordinal", SqlValue::Integer(ordinal as i64))],
                )?;
            }
        }
        if change.context_change_ids != old.context_change_ids {
            db.execute(
                "DELETE FROM change_context_links WHERE change_id=?1",
                [id.as_str()],
            )
            .map_err(error)?;
            for (ordinal, context) in change.context_change_ids.iter().enumerate() {
                db.execute(
                    "INSERT INTO change_context_links VALUES (?1,?2,?3)",
                    (id.as_str(), context.as_str(), ordinal as i64),
                )
                .map_err(error)?;
            }
        }
    }
    for id in before
        .attempts
        .keys()
        .filter(|id| !after.attempts.contains_key(*id))
    {
        db.execute("DELETE FROM attempts WHERE id=?1", [id.as_str()])
            .map_err(error)?;
    }
    for (id, attempt) in &after.attempts {
        if before.attempts.get(id) == Some(attempt) {
            continue;
        }
        let fields = &[
            ("id", "id"),
            ("change_id", "changeId"),
            ("target_ref", "targetRef"),
            ("state", "state"),
        ];
        put(
            db,
            "attempts",
            fields,
            &encode(attempt)?,
            "id",
            id.as_str(),
            before.attempts.contains_key(id),
        )?;
    }
    for id in before
        .receipts
        .keys()
        .filter(|id| !after.receipts.contains_key(*id))
    {
        db.execute("DELETE FROM effect_receipts WHERE id=?1", [id.as_str()])
            .map_err(error)?;
    }
    for (id, receipt) in &after.receipts {
        if before.receipts.get(id) != Some(receipt) {
            put(
                db,
                "effect_receipts",
                write::EFFECT_FIELDS,
                &encode(receipt)?,
                "id",
                id.as_str(),
                before.receipts.contains_key(id),
            )?;
        }
    }
    for id in before
        .accept_progress
        .keys()
        .filter(|id| !after.accept_progress.contains_key(*id))
    {
        db.execute(
            "DELETE FROM change_accept_progress WHERE change_id=?1",
            [id.as_str()],
        )
        .map_err(error)?;
    }
    for (id, progress) in &after.accept_progress {
        if before.accept_progress.get(id) != Some(progress) {
            put(
                db,
                "change_accept_progress",
                write::ACCEPT_FIELDS,
                &encode(progress)?,
                "change_id",
                id.as_str(),
                before.accept_progress.contains_key(id),
            )?;
        }
    }
    for key in before
        .cleanup_progress
        .keys()
        .filter(|key| !after.cleanup_progress.contains_key(*key))
    {
        db.execute(
            "DELETE FROM change_cleanup_progress WHERE request_key=?1",
            [key],
        )
        .map_err(error)?;
    }
    for (key, progress) in &after.cleanup_progress {
        if before.cleanup_progress.get(key) == Some(progress) {
            continue;
        }
        if before.cleanup_progress.contains_key(key) {
            write::update(
                db,
                "change_cleanup_progress",
                write::CLEANUP_FIELDS,
                &encode(progress)?,
                "request_key",
                key,
            )?;
        } else {
            write::insert(
                db,
                "change_cleanup_progress",
                write::CLEANUP_FIELDS,
                &encode(progress)?,
                &[("request_key", SqlValue::Text(key.clone()))],
            )?;
        }
    }
    let projects = before
        .epochs
        .keys()
        .chain(after.epochs.keys())
        .chain(before.leases.keys())
        .chain(after.leases.keys())
        .collect::<BTreeSet<_>>();
    for id in projects {
        if before.epochs.get(id) == after.epochs.get(id)
            && before.leases.get(id) == after.leases.get(id)
        {
            continue;
        }
        let epoch = after
            .epochs
            .get(id)
            .map(|v| i64::try_from(*v).map_err(error))
            .transpose()?;
        let lease = after.leases.get(id).map(text).transpose()?;
        if epoch.is_none() && lease.is_none() {
            db.execute(
                "DELETE FROM project_effect_state WHERE project_id=?1",
                [id.as_str()],
            )
            .map_err(error)?;
        } else {
            db.execute("INSERT INTO project_effect_state VALUES (?1,?2,?3) ON CONFLICT(project_id) DO UPDATE SET epoch=excluded.epoch,lease_json=excluded.lease_json",(id.as_str(),epoch,lease)).map_err(error)?;
        }
    }
    commands(db, before, after)?;
    reviews(db, before, after)?;
    history::persist(db, before, after)
}

fn put(
    db: &Connection,
    table: &str,
    fields: &[(&str, &str)],
    value: &Value,
    key_column: &str,
    key: &str,
    exists: bool,
) -> Result<(), AuthorityError> {
    if exists {
        write::update(db, table, fields, value, key_column, key)
    } else {
        write::insert(db, table, fields, value, &[])
    }
}

fn commands(
    db: &Connection,
    before: &AuthorityStore,
    after: &AuthorityStore,
) -> Result<(), AuthorityError> {
    for id in before
        .command_outcomes
        .keys()
        .filter(|id| !after.command_outcomes.contains_key(*id))
    {
        db.execute(
            "DELETE FROM authority_command_receipts WHERE domain='authority' AND command_id=?1",
            [id.as_str()],
        )
        .map_err(error)?;
    }
    for (id, outcome) in &after.command_outcomes {
        if before.command_outcomes.get(id) == Some(outcome)
            && before.command_payloads.get(id) == after.command_payloads.get(id)
        {
            continue;
        }
        let value = encode(outcome)?;
        let kind = value
            .as_object()
            .and_then(|o| o.keys().next())
            .ok_or_else(|| error("Invalid command result"))?;
        let basis = after
            .command_payloads
            .get(id)
            .ok_or_else(|| error("Missing command payload"))?;
        if before.command_outcomes.contains_key(id) {
            db.execute("UPDATE authority_command_receipts SET payload_basis=?2,outcome_kind=?3,outcome_json=?4 WHERE domain='authority' AND command_id=?1",(id.as_str(),basis,kind,text(outcome)?)).map_err(error)?;
        } else {
            db.execute(
                "INSERT INTO authority_command_receipts VALUES ('authority',?1,?2,?3,?4)",
                (id.as_str(), basis, kind, text(outcome)?),
            )
            .map_err(error)?;
        }
    }
    Ok(())
}

fn reviews(
    db: &Connection,
    before: &AuthorityStore,
    after: &AuthorityStore,
) -> Result<(), AuthorityError> {
    for id in before.reviews.submitted.keys() {
        if !after.reviews.submitted.contains_key(id) {
            db.execute(
                "DELETE FROM change_reviews WHERE change_id=?1 AND kind='submitted'",
                [id.as_str()],
            )
            .map_err(error)?;
        }
    }
    for command in before.reviews.commands.keys() {
        if !after.reviews.commands.contains_key(command) {
            db.execute(
                "DELETE FROM authority_command_receipts WHERE domain='review' AND command_id=?1",
                [command.as_str()],
            )
            .map_err(error)?;
        }
    }
    for id in before
        .reviews
        .drafts
        .keys()
        .chain(after.reviews.drafts.keys())
        .collect::<BTreeSet<_>>()
    {
        if before.reviews.drafts.get(id) == after.reviews.drafts.get(id) {
            continue;
        }
        db.execute(
            "DELETE FROM change_reviews WHERE change_id=?1 AND kind='draft'",
            [id.as_str()],
        )
        .map_err(error)?;
        if let Some(review) = after.reviews.drafts.get(id) {
            insert_review(db, id, "draft", 0, review)?;
        }
    }
    for (id, reviews) in &after.reviews.submitted {
        let old = before
            .reviews
            .submitted
            .get(id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if !reviews.starts_with(old) {
            return Err(error("Submitted reviews are append-only"));
        }
        for (ordinal, review) in reviews.iter().enumerate().skip(old.len()) {
            insert_review(db, id, "submitted", ordinal, review)?;
        }
    }
    for (id, (payload, review)) in &after.reviews.commands {
        if before.reviews.commands.get(id) == Some(&(payload.clone(), review.clone())) {
            continue;
        }
        db.execute(
            "INSERT INTO authority_command_receipts VALUES ('review',?1,?2,'Review',?3)",
            (id.as_str(), payload, text(review)?),
        )
        .map_err(error)?;
    }
    Ok(())
}
fn insert_review(
    db: &Connection,
    id: &ChangeId,
    kind: &str,
    ordinal: usize,
    review: &review::ReviewDraft,
) -> Result<(), AuthorityError> {
    db.execute(
        "INSERT INTO change_reviews VALUES (?1,?2,?3,?4,?5,?6)",
        (
            id.as_str(),
            kind,
            ordinal as i64,
            &review.candidate_basis,
            i64::try_from(review.revision).map_err(error)?,
            text(&review.comments)?,
        ),
    )
    .map_err(error)?;
    Ok(())
}
