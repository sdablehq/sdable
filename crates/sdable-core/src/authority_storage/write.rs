use super::*;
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

pub(crate) fn insert_project_change(db: &Connection, value: &Value) -> Result<(), AuthorityError> {
    insert_change_with_fields(db, value, CHANGE_FIELDS)
}

fn insert_change_with_fields(
    db: &Connection,
    value: &Value,
    fields: &[(&str, &str)],
) -> Result<(), AuthorityError> {
    insert(db, "changes", fields, value, &[])?;
    insert(
        db,
        "change_definitions",
        &[
            ("change_id", "id"),
            ("fingerprint", "definitionFingerprint"),
            ("documents_json", "definitionDocuments"),
            ("draft_originals_json", "draftOriginals"),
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
