use super::*;
use rusqlite::{OptionalExtension, types::ValueRef};
use serde_json::{Map, json};

fn value(row: &rusqlite::Row<'_>, index: usize, column: &str) -> Result<Value, AuthorityError> {
    Ok(match row.get_ref(index).map_err(error)? {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(n) if matches!(column.rsplit('.').next(), Some("failed" | "done")) => {
            Value::Bool(n != 0)
        }
        ValueRef::Integer(n) => Value::from(n),
        ValueRef::Text(text) => {
            let text = std::str::from_utf8(text).map_err(error)?;
            if column.ends_with("_json") {
                serde_json::from_str(text)
                    .map_err(|e| AuthorityError::ContentDecode(e.to_string()).with_cause(e))?
            } else {
                Value::String(text.into())
            }
        }
        _ => return Err(error("Unexpected Authority column storage class")),
    })
}

pub(crate) fn object(
    db: &Connection,
    table: &str,
    fields: &[(&str, &str)],
    key_column: &str,
    key: &str,
) -> Result<Option<Value>, AuthorityError> {
    let columns = fields
        .iter()
        .map(|(column, _)| *column)
        .collect::<Vec<_>>()
        .join(",");
    let mut statement = db
        .prepare(&format!(
            "SELECT {columns} FROM {table} WHERE {key_column}=?1"
        ))
        .map_err(error)?;
    let mut rows = statement.query([key]).map_err(error)?;
    let Some(row) = rows.next().map_err(error)? else {
        return Ok(None);
    };
    Ok(Some(decode_object(row, fields)?))
}

pub(crate) fn decode_object(
    row: &rusqlite::Row<'_>,
    fields: &[(&str, &str)],
) -> Result<Value, AuthorityError> {
    let mut result = Value::Object(Map::new());
    for (i, (column, path)) in fields.iter().enumerate() {
        let v = value(row, i, column)?;
        if let Some((parent, key)) = path.split_once('.') {
            if result[parent].is_null() {
                result[parent] = json!({});
            }
            result[parent][key] = v;
        } else {
            result[*path] = v;
        }
    }
    Ok(result)
}

fn ids(db: &Connection, sql: &str, key: &str) -> Result<Vec<String>, AuthorityError> {
    let mut statement = db.prepare(sql).map_err(error)?;
    statement
        .query_map([key], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)
}

pub(super) fn definition(db: &Connection, id: &str) -> Result<Option<Value>, AuthorityError> {
    object(
        db,
        "change_definitions",
        &[
            ("fingerprint", "definitionFingerprint"),
            ("documents_json", "definitionDocuments"),
            ("delivery_json", "legacyScope"),
            ("draft_originals_json", "draftOriginals"),
            ("spec_impacts_json", "specImpacts"),
        ],
        "change_id",
        id,
    )
}

pub(crate) const PROJECT_OWNER: &str =
    "(SELECT owner_project_id FROM project_storage_owner WHERE singleton=1)";

fn change_with_owner(
    db: &Connection,
    id: &str,
    owner_column: &str,
    include_definition: bool,
) -> Result<Option<Value>, AuthorityError> {
    let unsupported_format = || {
        AuthorityError::UnsupportedContentFormat(crate::authority::ChangeId::from(id.to_string()))
    };
    let unsupported = |failure: AuthorityError| match failure.root_failure() {
        AuthorityError::ContentDecode(_) => {
            unsupported_format().with_cause(crate::error::ErrorInput::source(failure))
        }
        _ => failure,
    };
    let mut fields = write::CHANGE_FIELDS
        .iter()
        .copied()
        .filter(|(column, _)| include_definition || *column != "definition_revision_json")
        .collect::<Vec<_>>();
    fields.push((owner_column, "projectId"));
    let Some(mut result) = object(db, "changes", &fields, "id", id).map_err(unsupported)? else {
        return Ok(None);
    };
    if include_definition {
        let definition = definition(db, id)
            .map_err(unsupported)?
            .ok_or_else(unsupported_format)?;
        for (key, value) in definition.as_object().unwrap() {
            if !matches!(key.as_str(), "legacyScope" | "draftOriginals") || !value.is_null() {
                result[key] = value.clone();
            }
        }
    } else {
        result["specImpacts"] = json!([]);
    }
    let columns = write::REQUIREMENT_FIELDS
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(",");
    let mut statement = db
        .prepare(&format!(
            "SELECT {columns} FROM change_requirements WHERE change_id=?1 ORDER BY ordinal"
        ))
        .map_err(error)?;
    let mut rows = statement.query([id]).map_err(error)?;
    let mut requirements = Vec::new();
    while let Some(row) = rows.next().map_err(error)? {
        let requirement = decode_object(row, write::REQUIREMENT_FIELDS).map_err(unsupported)?;
        if requirement["content"].as_str().is_none() {
            return Err(unsupported_format());
        }
        requirements.push(requirement);
    }
    result["requirementKeys"] =
        Value::Array(requirements.iter().map(|r| r["id"].clone()).collect());
    result["requirements"] = Value::Array(requirements);
    result["contextChangeIds"] = if include_definition {
        json!(ids(
            db,
            "SELECT context_change_id FROM change_context_links WHERE change_id=?1 ORDER BY ordinal",
            id
        )?)
    } else {
        json!([])
    };
    Ok(Some(result))
}

pub(crate) fn project_change(db: &Connection, id: &str) -> Result<Option<Value>, AuthorityError> {
    let Some(mut value) = change_with_owner(db, id, PROJECT_OWNER, true)? else {
        return Ok(None);
    };
    value["definitionEditRevision"] = definition_edit_revision(db, id)?.into();
    value["reviewRevision"] = review_revision(db, id)?.into();
    Ok(Some(value))
}

pub(crate) fn project_verification_basis(
    db: &Connection,
    id: &str,
) -> Result<Option<Value>, AuthorityError> {
    let Some(mut value) = change_with_owner(db, id, PROJECT_OWNER, false)? else {
        return Ok(None);
    };
    value["reviewRevision"] = review_revision(db, id)?.into();
    Ok(Some(value))
}

pub(crate) fn review_revision(db: &Connection, id: &str) -> Result<u64, AuthorityError> {
    let stored: i64 = db
        .query_row(
            "SELECT review_revision FROM changes WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .map_err(error)?;
    u64::try_from(stored).map_err(error)
}

pub(crate) fn definition_edit_revision(db: &Connection, id: &str) -> Result<u64, AuthorityError> {
    let stored: i64 = db
        .query_row(
            "SELECT definition_edit_revision FROM changes WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .map_err(error)?;
    u64::try_from(stored).map_err(error)
}

pub(crate) fn imported_record(
    db: &Connection,
    kind: &str,
    key: &str,
) -> Result<Value, AuthorityError> {
    historical_imported_record_from(db, kind, key, "command_receipts")
}

pub(crate) fn imported_record_from(
    db: &Connection,
    kind: &str,
    key: &str,
    receipt_table: &str,
) -> Result<Value, AuthorityError> {
    imported_record_with_fields(
        db,
        kind,
        key,
        receipt_table,
        write::ACCEPT_FIELDS,
        write::CLEANUP_FIELDS,
        PROJECT_OWNER,
    )
}

pub(crate) fn historical_imported_record_from(
    db: &Connection,
    kind: &str,
    key: &str,
    receipt_table: &str,
) -> Result<Value, AuthorityError> {
    imported_record_with_fields(
        db,
        kind,
        key,
        receipt_table,
        write::HISTORICAL_ACCEPT_FIELDS,
        write::HISTORICAL_CLEANUP_FIELDS,
        "project_id",
    )
}

fn imported_record_with_fields(
    db: &Connection,
    kind: &str,
    key: &str,
    receipt_table: &str,
    accept_fields: &[(&str, &str)],
    cleanup_fields: &[(&str, &str)],
    change_owner: &str,
) -> Result<Value, AuthorityError> {
    let result = match kind {
        "changes" => {
            let value = change_with_owner(db, key, change_owner, true)?;
            match value {
                Some(mut value) if receipt_table == "authority_command_receipts" => {
                    let edit_revision = definition_edit_revision(db, key)?;
                    if edit_revision != 0 {
                        value["definitionEditRevision"] = edit_revision.into();
                    }
                    let review_revision = review_revision(db, key)?;
                    if review_revision != 0 {
                        value["reviewRevision"] = review_revision.into();
                    }
                    Some(value)
                }
                value => value,
            }
        }
        "attempts" => {
            let Some(mut v) = object(
                db,
                "attempts",
                &[
                    ("id", "id"),
                    ("change_id", "changeId"),
                    ("target_ref", "targetRef"),
                    ("state", "state"),
                ],
                "id",
                key,
            )?
            else {
                return Err(error("Missing Attempt"));
            };
            let owner = object(
                db,
                "changes",
                &[(change_owner, "projectId"), ("workspace_id", "workspaceId")],
                "id",
                v["changeId"].as_str().unwrap(),
            )?
            .ok_or_else(|| error("Missing Attempt owner"))?;
            v["projectId"] = owner["projectId"].clone();
            v["workspaceId"] = owner["workspaceId"].clone();
            Some(v)
        }
        "receipts" => object(db, "effect_receipts", write::EFFECT_FIELDS, "id", key)?,
        "accept_progress" => {
            let Some(mut v) = object(
                db,
                "change_accept_progress",
                accept_fields,
                "change_id",
                key,
            )?
            else {
                return Err(error("Missing Accept progress"));
            };
            let project: String = db
                .query_row(
                    &format!("SELECT {change_owner} FROM changes WHERE id=?1"),
                    [key],
                    |r| r.get(0),
                )
                .map_err(error)?;
            v["projectId"] = json!(project);
            if v.get("closing").is_some_and(Value::is_null) {
                v.as_object_mut().unwrap().remove("closing");
            }
            Some(v)
        }
        "cleanup_progress" => object(
            db,
            "change_cleanup_progress",
            cleanup_fields,
            "request_key",
            key,
        )?,
        "epochs" | "leases" => {
            let field = if kind == "epochs" {
                "epoch"
            } else {
                "lease_json"
            };
            let v = object(
                db,
                "project_effect_state",
                &[(field, "value")],
                "project_id",
                key,
            )?;
            v.map(|v| v["value"].clone())
        }
        "command_payloads" | "command_outcomes" | "reviews.commands" => {
            let domain = if kind == "reviews.commands" {
                "review"
            } else {
                "authority"
            };
            let row:Option<(String,String)>=db.query_row(
                &format!("SELECT payload_basis,outcome_json FROM {receipt_table} WHERE domain=?1 AND command_id=?2"),
                (domain,key),|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(error)?;
            row.map(|(payload, outcome)| -> Result<Value, AuthorityError> {
                let outcome: Value = serde_json::from_str(&outcome).map_err(error)?;
                Ok(if kind == "command_payloads" {
                    json!(payload)
                } else if kind == "reviews.commands" {
                    json!([payload, outcome])
                } else {
                    outcome
                })
            })
            .transpose()?
        }
        "reviews.drafts" | "reviews.submitted" => {
            let review_kind = if kind == "reviews.drafts" {
                "draft"
            } else {
                "submitted"
            };
            let mut statement = db
                .prepare(
                    "SELECT candidate_basis,revision,comments_json FROM change_reviews
                WHERE change_id=?1 AND kind=?2 ORDER BY ordinal",
                )
                .map_err(error)?;
            let mut rows = statement.query((key, review_kind)).map_err(error)?;
            let mut values = Vec::new();
            while let Some(row) = rows.next().map_err(error)? {
                values.push(json!({"candidateBasis":value(row,0,"candidate_basis")?,
                    "revision":value(row,1,"revision")?,"comments":value(row,2,"comments_json")?}));
            }
            if review_kind == "draft" {
                values.into_iter().next()
            } else {
                Some(Value::Array(values))
            }
        }
        _ => return Err(error("Unknown imported record category")),
    };
    result.ok_or_else(|| {
        error(crate::error::ErrorInput::message(format!(
            "Missing imported {kind}/{key}"
        )))
    })
}
