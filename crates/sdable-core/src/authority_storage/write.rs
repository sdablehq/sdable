use super::*;
#[cfg(any(test, feature = "test-support"))]
use crate::authority::{AttemptRecord, EffectReceipt};
use rusqlite::{params, types::Value as SqlValue};

pub(crate) const CLEANUP_FIELDS: &[(&str, &str)] = &[
    ("project_id", "projectId"),
    ("change_id", "changeId"),
    ("expected_revision", "expectedRevision"),
    ("kind", "kind"),
    ("completed_json", "completed"),
    ("workspace_cleanup_json", "workspaceCleanup"),
    ("failure", "failure"),
    ("result_json", "result"),
];

pub(crate) const HISTORICAL_CLEANUP_FIELDS: &[(&str, &str)] = &[
    ("project_id", "projectId"),
    ("change_id", "changeId"),
    ("expected_revision", "expectedRevision"),
    ("kind", "kind"),
    ("completed_json", "completed"),
    ("failure", "failure"),
    ("result_json", "result"),
];

pub(crate) const CHANGE_FIELDS: &[(&str, &str)] = &[
    ("id", "id"),
    ("title", "title"),
    ("description", "description"),
    ("stage", "stage"),
    ("execution_state", "executionState"),
    ("revision", "revision"),
    ("current_attempt_id", "attemptId"),
    ("created_at_ms", "createdAtMs"),
    ("stage_entered_at_ms", "stageEnteredAtMs"),
    ("stage_entry_times_json", "stageEntryTimes"),
    ("spec_keys_json", "specKeys"),
    ("principle_keys_json", "principleKeys"),
    ("destination_ref", "destinationRef"),
    ("observation_json", "observation"),
    ("frozen_definition_json", "frozenDefinition"),
    ("candidate_basis", "candidateBasis"),
    ("open_spec_change_name", "openSpecChangeName"),
    ("workspace_id", "workspace.id"),
    ("workspace_state", "workspace.state"),
    ("workspace_base_ref", "workspace.baseRef"),
    ("workspace_base_head", "workspace.baseHead"),
    ("workspace_revision", "workspace.revision"),
    ("predecessor_change_id", "predecessorChangeId"),
    ("definition_revision_json", "definitionRevision"),
];
pub(crate) const REQUIREMENT_FIELDS: &[(&str, &str)] = &[
    ("id", "id"),
    ("change_id", "changeId"),
    ("kind", "kind"),
    ("spec", "spec"),
    ("operation", "operation"),
    ("content", "content"),
    ("scenarios_json", "scenarios"),
    ("content_fingerprint", "contentFingerprint"),
];
pub(crate) const EFFECT_FIELDS: &[(&str, &str)] = &[
    ("id", "id"),
    ("project_id", "project_id"),
    ("change_id", "change_id"),
    ("lease_json", "lease"),
    ("description", "description"),
    ("state", "state"),
    ("result", "result"),
];
pub(crate) const ACCEPT_FIELDS: &[(&str, &str)] = &[
    ("change_id", "changeId"),
    ("revision", "revision"),
    ("command_id", "commandId"),
    ("failed", "failed"),
    ("done", "done"),
    ("failure", "failure"),
    ("closing_json", "closing"),
    ("steps_json", "steps"),
    ("presented_basis_json", "presentedBasis"),
    ("finalization_started_at_ms", "finalizationStartedAtMs"),
];

pub(crate) const HISTORICAL_ACCEPT_FIELDS: &[(&str, &str)] = &[
    ("change_id", "changeId"),
    ("revision", "revision"),
    ("command_id", "commandId"),
    ("failed", "failed"),
    ("done", "done"),
    ("failure", "failure"),
    ("steps_json", "steps"),
    ("presented_basis_json", "presentedBasis"),
    ("finalization_started_at_ms", "finalizationStartedAtMs"),
];

pub(crate) fn insert(
    db: &Connection,
    table: &str,
    fields: &[(&str, &str)],
    value: &Value,
    extra: &[(&str, SqlValue)],
) -> Result<(), AuthorityError> {
    let (columns, values) = columns_values(fields, value, extra)?;
    let marks = vec!["?"; columns.len()].join(",");
    db.execute(
        &format!(
            "INSERT INTO {table} ({}) VALUES ({marks})",
            columns.join(",")
        ),
        rusqlite::params_from_iter(values),
    )
    .map_err(error)?;
    Ok(())
}

#[cfg(any(test, feature = "test-support"))]
fn expected(db: &Connection, kind: &str, key: &str, value: &Value) -> Result<(), AuthorityError> {
    use sha2::{Digest, Sha256};
    let digest = format!("{:x}", Sha256::digest(json(value)?.as_bytes()));
    db.execute(
        "INSERT INTO import_expected VALUES (?1,?2,?3)",
        (kind, key, digest),
    )
    .map_err(error)?;
    Ok(())
}

#[cfg(any(test, feature = "test-support"))]
pub(super) fn preserves_fields(
    source: &Value,
    normalized: &Value,
    path: &str,
) -> Result<(), AuthorityError> {
    match (source, normalized) {
        (Value::Object(source), Value::Object(normalized)) => {
            for (key, value) in source {
                let target = normalized.get(key).ok_or_else(|| {
                    error(crate::error::ErrorInput::message(format!(
                        "Unrecognized Authority field {path}.{key}"
                    )))
                })?;
                preserves_fields(value, target, &format!("{path}.{key}"))?;
            }
        }
        (Value::Array(source), Value::Array(normalized)) if source.len() == normalized.len() => {
            for (index, (a, b)) in source.iter().zip(normalized).enumerate() {
                preserves_fields(a, b, &format!("{path}[{index}]"))?;
            }
        }
        _ if source == normalized => {}
        _ => {
            return Err(error(crate::error::ErrorInput::message(format!(
                "Authority field would change during import: {path}"
            ))));
        }
    }
    Ok(())
}

#[cfg(any(test, feature = "test-support"))]
pub(super) fn record_to(
    db: &Connection,
    kind: &str,
    key: &str,
    value: Value,
    receipt_table: &str,
) -> Result<(), AuthorityError> {
    let original = value.clone();
    let normalized = match kind {
        "changes" => {
            let change: ChangeRecord = serde_json::from_value(value).map_err(error)?;
            if change.id.as_str() != key {
                return Err(error("Change map key differs from identity"));
            }
            if change.legacy_definition_worktree_path.is_some() || change.workspace.id.is_none() {
                return Err(error(
                    "Pre-Workspace Change requires an explicit legacy normalization step",
                ));
            }
            if change.requirement_keys
                != change
                    .requirements
                    .iter()
                    .map(|r| r.id.as_str().to_string())
                    .collect::<Vec<_>>()
            {
                return Err(error(crate::error::ErrorInput::message(format!(
                    "Requirement keys differ from instances for {key}"
                ))));
            }
            let edit_revision = change.definition_edit_revision;
            let review_revision = change.review_revision;
            let value = serde_json::to_value(change).map_err(error)?;
            let creation_key = key
                .split_once(':')
                .filter(|(prefix, suffix)| {
                    matches!(*prefix, "change" | "change-successor")
                        && suffix.len() == 64
                        && suffix.bytes().all(|b| b.is_ascii_hexdigit())
                })
                .map(|_| SqlValue::Text(key.to_string()))
                .unwrap_or(SqlValue::Null);
            if receipt_table == "authority_command_receipts" {
                insert_project_change(db, &value, creation_key)?;
                db.execute(
                    "UPDATE changes SET definition_edit_revision=?2,review_revision=?3 WHERE id=?1",
                    params![
                        key,
                        i64::try_from(edit_revision).map_err(error)?,
                        i64::try_from(review_revision).map_err(error)?
                    ],
                )
                .map_err(error)?;
            } else {
                insert_change(db, &value, creation_key)?;
            }
            value
        }
        "attempts" => {
            let attempt: AttemptRecord = serde_json::from_value(value).map_err(error)?;
            if attempt.id.as_str() != key
                || attempt.legacy_worktree_path.is_some()
                || attempt.legacy_allocation_receipt_id.is_some()
            {
                return Err(error(
                    "Attempt identity mismatch or unresolved legacy binding",
                ));
            }
            let value = serde_json::to_value(attempt).map_err(error)?;
            insert(
                db,
                "attempts",
                &[
                    ("id", "id"),
                    ("change_id", "changeId"),
                    ("target_ref", "targetRef"),
                    ("state", "state"),
                ],
                &value,
                &[],
            )?;
            db.execute(
                "INSERT INTO import_attempt_bindings VALUES (?1,?2,?3)",
                params![
                    key,
                    value["projectId"].as_str(),
                    value["workspaceId"].as_str()
                ],
            )
            .map_err(error)?;
            value
        }
        "receipts" => {
            let receipt: EffectReceipt = serde_json::from_value(value).map_err(error)?;
            if receipt.id.as_str() != key {
                return Err(error("Receipt map key differs from identity"));
            }
            let value = serde_json::to_value(receipt).map_err(error)?;
            insert(db, "effect_receipts", EFFECT_FIELDS, &value, &[])?;
            value
        }
        "accept_progress" => {
            let progress: crate::acceptance::AcceptProgress =
                serde_json::from_value(value).map_err(error)?;
            if progress.change_id.as_str() != key {
                return Err(error("Accept progress map key differs from Change"));
            }
            let value = serde_json::to_value(progress).map_err(error)?;
            let fields = if receipt_table == "command_receipts" {
                if !value.get("closing").is_none_or(Value::is_null) {
                    return Err(error("Authority v6 does not support Accept closing"));
                }
                HISTORICAL_ACCEPT_FIELDS
            } else {
                ACCEPT_FIELDS
            };
            insert(db, "change_accept_progress", fields, &value, &[])?;
            db.execute(
                "INSERT INTO import_accept_projects VALUES (?1,?2)",
                params![key, value["projectId"].as_str()],
            )
            .map_err(error)?;
            value
        }
        "cleanup_progress" => {
            let progress: crate::authority::cleanup::CleanupProgress =
                serde_json::from_value(value).map_err(error)?;
            progress.validate()?;
            if progress.key() != key {
                return Err(error("Cleanup request identity mismatch"));
            }
            let historical = receipt_table == "command_receipts";
            if historical && progress.workspace_cleanup.is_some() {
                return Err(error(
                    "Historical Authority cannot retain a current cleanup basis",
                ));
            }
            let mut value = serde_json::to_value(progress).map_err(error)?;
            if historical {
                value
                    .as_object_mut()
                    .expect("cleanup object")
                    .remove("workspaceCleanup");
            }
            insert(
                db,
                "change_cleanup_progress",
                if historical {
                    HISTORICAL_CLEANUP_FIELDS
                } else {
                    CLEANUP_FIELDS
                },
                &value,
                &[("request_key", SqlValue::Text(key.into()))],
            )?;
            value
        }
        "epochs" => {
            let epoch = value
                .as_u64()
                .and_then(|n| i64::try_from(n).ok())
                .ok_or_else(|| error("Invalid epoch"))?;
            db.execute(
                "INSERT INTO project_effect_state(project_id,epoch) VALUES (?1,?2)
                ON CONFLICT(project_id) DO UPDATE SET epoch=excluded.epoch",
                (key, epoch),
            )
            .map_err(error)?;
            value
        }
        "leases" => {
            let lease: crate::authority::WriterLease =
                serde_json::from_value(value).map_err(error)?;
            if lease.project_id.as_str() != key {
                return Err(error("Lease map key differs from Project"));
            }
            let value = serde_json::to_value(lease).map_err(error)?;
            db.execute(
                "INSERT INTO project_effect_state(project_id,lease_json) VALUES (?1,?2)
                ON CONFLICT(project_id) DO UPDATE SET lease_json=excluded.lease_json",
                (key, json(&value)?),
            )
            .map_err(error)?;
            value
        }
        "command_payloads" | "command_outcomes" => {
            let column = if kind == "command_payloads" {
                "payload"
            } else {
                "outcome"
            };
            db.execute(
                &format!(
                    "INSERT INTO import_commands(id,{column}) VALUES (?1,?2)
                ON CONFLICT(id) DO UPDATE SET {column}=excluded.{column}"
                ),
                (key, json(&value)?),
            )
            .map_err(error)?;
            value
        }
        "reviews.drafts" | "reviews.submitted" => {
            let values = if kind == "reviews.drafts" {
                vec![value.clone()]
            } else {
                value
                    .as_array()
                    .ok_or_else(|| error("Submitted reviews must be an array"))?
                    .clone()
            };
            for (ordinal, review) in values.into_iter().enumerate() {
                let review: crate::authority::review::ReviewDraft =
                    serde_json::from_value(review).map_err(error)?;
                insert(
                    db,
                    "change_reviews",
                    &[
                        ("candidate_basis", "candidateBasis"),
                        ("revision", "revision"),
                        ("comments_json", "comments"),
                    ],
                    &serde_json::to_value(review).map_err(error)?,
                    &[
                        ("change_id", SqlValue::Text(key.into())),
                        (
                            "kind",
                            SqlValue::Text(
                                if kind == "reviews.drafts" {
                                    "draft"
                                } else {
                                    "submitted"
                                }
                                .into(),
                            ),
                        ),
                        ("ordinal", SqlValue::Integer(ordinal as i64)),
                    ],
                )?;
            }
            value
        }
        "reviews.commands" => {
            let pair = value
                .as_array()
                .filter(|v| v.len() == 2)
                .ok_or_else(|| error("Invalid review command receipt"))?;
            let payload = pair[0]
                .as_str()
                .ok_or_else(|| error("Invalid review command payload"))?;
            serde_json::from_value::<crate::authority::review::ReviewDraft>(pair[1].clone())
                .map_err(error)?;
            db.execute(
                &format!("INSERT INTO {receipt_table} VALUES ('review',?1,?2,'Review',?3)"),
                (key, payload, json(&pair[1])?),
            )
            .map_err(error)?;
            value
        }
        _ => {
            return Err(error(crate::error::ErrorInput::message(format!(
                "Unknown Authority collection {kind}"
            ))));
        }
    };
    preserves_fields(&original, &normalized, kind)?;
    expected(db, kind, key, &normalized)
}

#[cfg(any(test, feature = "test-support"))]
pub(crate) fn insert_change(
    db: &Connection,
    value: &Value,
    creation_key: SqlValue,
) -> Result<(), AuthorityError> {
    let mut fields = CHANGE_FIELDS.to_vec();
    fields.push(("project_id", "projectId"));
    insert_change_with_fields(db, value, creation_key, &fields)
}

pub(crate) fn insert_project_change(
    db: &Connection,
    value: &Value,
    creation_key: SqlValue,
) -> Result<(), AuthorityError> {
    insert_change_with_fields(db, value, creation_key, CHANGE_FIELDS)
}

fn insert_change_with_fields(
    db: &Connection,
    value: &Value,
    creation_key: SqlValue,
    fields: &[(&str, &str)],
) -> Result<(), AuthorityError> {
    insert(
        db,
        "changes",
        fields,
        value,
        &[("creation_key", creation_key)],
    )?;
    insert(
        db,
        "change_definitions",
        &[
            ("change_id", "id"),
            ("fingerprint", "definitionFingerprint"),
            ("documents_json", "definitionDocuments"),
            ("spec_impacts_json", "specImpacts"),
        ],
        value,
        &[],
    )?;
    for (ordinal, req) in value["requirements"].as_array().unwrap().iter().enumerate() {
        if req["changeId"] != value["id"] {
            return Err(error("Requirement belongs to another Change"));
        }
        insert(
            db,
            "change_requirements",
            REQUIREMENT_FIELDS,
            req,
            &[("ordinal", SqlValue::Integer(ordinal as i64))],
        )?;
    }
    for (ordinal, context) in value["contextChangeIds"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        db.execute(
            "INSERT INTO change_context_links VALUES (?1,?2,?3)",
            params![value["id"].as_str(), context.as_str(), ordinal as i64],
        )
        .map_err(error)?;
    }
    Ok(())
}

fn columns_values<'a>(
    fields: &'a [(&str, &str)],
    value: &Value,
    extra: &'a [(&str, SqlValue)],
) -> Result<(Vec<&'a str>, Vec<SqlValue>), AuthorityError> {
    let mut columns = Vec::new();
    let mut values = Vec::new();
    for (column, path) in fields {
        columns.push(*column);
        let v = path.split('.').fold(value, |v, key| &v[key]);
        values.push(if column.ends_with("_json") && !v.is_null() {
            SqlValue::Text(json(v)?)
        } else {
            match v {
                Value::Null => SqlValue::Null,
                Value::String(s) => SqlValue::Text(s.clone()),
                Value::Bool(b) => SqlValue::Integer(i64::from(*b)),
                Value::Number(n) => SqlValue::Integer(
                    n.as_i64()
                        .ok_or_else(|| error("Authority integer exceeds SQLite range"))?,
                ),
                _ => {
                    return Err(error(crate::error::ErrorInput::message(format!(
                        "Non-scalar Authority column {column}"
                    ))));
                }
            }
        });
    }
    for (column, value) in extra {
        columns.push(*column);
        values.push(value.clone());
    }
    Ok((columns, values))
}

pub(crate) fn update(
    db: &Connection,
    table: &str,
    fields: &[(&str, &str)],
    value: &Value,
    key_column: &str,
    key: &str,
) -> Result<(), AuthorityError> {
    let (columns, mut values) = columns_values(fields, value, &[])?;
    let assignments = columns
        .iter()
        .map(|c| format!("{c}=?"))
        .collect::<Vec<_>>()
        .join(",");
    values.push(SqlValue::Text(key.into()));
    let changed = db
        .execute(
            &format!("UPDATE {table} SET {assignments} WHERE {key_column}=?"),
            rusqlite::params_from_iter(values),
        )
        .map_err(error)?;
    if changed != 1 {
        return Err(error(crate::error::ErrorInput::message(format!(
            "Missing {table} record {key}"
        ))));
    }
    Ok(())
}
