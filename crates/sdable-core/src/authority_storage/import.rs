use super::*;
pub(super) fn finalize_commands_to(
    db: &Connection,
    receipt_table: &str,
) -> Result<(), AuthorityError> {
    let mut statement = db
        .prepare("SELECT id,payload,outcome FROM import_commands")
        .map_err(error)?;
    let mut rows = statement.query([]).map_err(error)?;
    while let Some(row) = rows.next().map_err(error)? {
        let id: String = row.get(0).map_err(error)?;
        let payload: Option<String> = row.get(1).map_err(error)?;
        let outcome: Option<String> = row.get(2).map_err(error)?;
        let (Some(payload), Some(outcome)) = (payload, outcome) else {
            return Err(error(crate::error::ErrorInput::message(format!(
                "Incomplete authority command receipt {id}"
            ))));
        };
        let payload: String = serde_json::from_str(&payload).map_err(error)?;
        let parsed: Value = serde_json::from_str(&outcome).map_err(error)?;
        let object = parsed
            .as_object()
            .filter(|o| o.len() == 1)
            .ok_or_else(|| error("Invalid command outcome"))?;
        let kind = object.keys().next().unwrap();
        if !matches!(
            kind.as_str(),
            "Change" | "Changes" | "Receipt" | "Attempt" | "AttentionResolution"
        ) {
            return Err(error(crate::error::ErrorInput::message(format!(
                "Unsupported authority outcome {kind}"
            ))));
        }
        match kind.as_str() {
            "AttentionResolution" => {
                let commit: crate::authority::decisions::AttentionResolution =
                    serde_json::from_value(object[kind].clone()).map_err(error)?;
                if commit.command_id.as_str() != id {
                    return Err(error("Human decision command identity mismatch"));
                }
            }
            "Change" => {
                serde_json::from_value::<ChangeRecord>(object[kind].clone()).map_err(error)?;
            }
            "Changes" => {
                serde_json::from_value::<Vec<ChangeRecord>>(object[kind].clone()).map_err(error)?;
            }
            "Attempt" => {
                serde_json::from_value::<crate::authority::AttemptRecord>(object[kind].clone())
                    .map_err(error)?;
            }
            "Receipt" => {
                serde_json::from_value::<crate::authority::EffectReceipt>(object[kind].clone())
                    .map_err(error)?;
            }
            _ => unreachable!("outcome validated above"),
        }
        db.execute(
            &format!("INSERT INTO {receipt_table} VALUES ('authority',?1,?2,?3,?4)"),
            (id, payload, kind, outcome),
        )
        .map_err(error)?;
    }
    Ok(())
}

pub(super) fn validate_relations(
    db: &Connection,
    project_owned: bool,
) -> Result<(), AuthorityError> {
    let owner = if project_owned {
        read::PROJECT_OWNER
    } else {
        "c.project_id"
    };
    let orphan: bool = db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM change_cleanup_progress p LEFT JOIN changes c ON c.id=p.change_id AND {owner}=p.project_id WHERE p.result_json IS NULL AND c.id IS NULL)"), [], |row| row.get(0)).map_err(error)?;
    if orphan {
        return Err(error("Pending cleanup has no live Change in its Project"));
    }

    let foreign_key: Option<(String, i64, String)> = {
        let mut statement = db.prepare("PRAGMA foreign_key_check").map_err(error)?;
        let mut rows = statement.query([]).map_err(error)?;
        rows.next()
            .map_err(error)?
            .map(|r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .transpose()
            .map_err(|e: rusqlite::Error| error(e))?
    };
    if let Some((table, row, parent)) = foreign_key {
        return Err(error(crate::error::ErrorInput::message(format!(
            "Authority foreign key mismatch: {table} row {row} -> {parent}"
        ))));
    }
    for (label,sql) in [
        ("Attempt binding","SELECT a.id FROM attempts a JOIN changes c ON c.id=a.change_id
            JOIN import_attempt_bindings b ON b.id=a.id
            WHERE b.project_id IS NOT c.project_id OR b.workspace_id IS NOT c.workspace_id LIMIT 1"),
        ("Accept ownership","SELECT a.id FROM import_accept_projects a JOIN changes c ON c.id=a.id
            WHERE a.project_id IS NOT c.project_id LIMIT 1"),
        ("Context project","SELECT l.change_id FROM change_context_links l JOIN changes c ON c.id=l.change_id
            JOIN changes target ON target.id=l.context_change_id WHERE c.project_id<>target.project_id LIMIT 1"),
    ] {
        use rusqlite::OptionalExtension;
        if project_owned && label == "Context project" {
            continue;
        }
        let sql = sql.replace("c.project_id", owner);
        let id:Option<String>=db.query_row(&sql,[],|r|r.get(0)).optional().map_err(error)?;
        if let Some(id)=id {return Err(error(crate::error::ErrorInput::message(format!("{label} mismatch for {id}"))));}
    }
    Ok(())
}
