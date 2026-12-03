use super::*;
use crate::{ProjectId, authority::AuthorityStore};
use rusqlite::params;
use sha2::{Digest, Sha256};

fn owner(value: &Value, command_id: &str, payload_basis: &str) -> Result<String, AuthorityError> {
    let object = value
        .as_object()
        .filter(|v| v.len() == 1)
        .ok_or_else(|| error("Invalid authority command outcome"))?;
    let (kind, value) = object.iter().next().expect("one variant");
    let owned = |value: &Value, key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .ok_or_else(|| error("Command receipt ownership cannot be proved"))
    };
    match kind.as_str() {
        "Change" | "Attempt" => owned(value, "projectId"),
        "AttentionResolution" => owned(&value["change"], "projectId"),
        "Receipt" => owned(value, "project_id"),
        "Changes" => {
            let values = value
                .as_array()
                .ok_or_else(|| error("Invalid Changes outcome"))?;
            if values.is_empty() {
                let (_, project) = command_id
                    .strip_prefix("app-stop:")
                    .and_then(|id| id.strip_suffix(":changes"))
                    .and_then(|id| id.split_once(':'))
                    .filter(|(operation, project)| {
                        !operation.is_empty()
                            && operation.bytes().all(|b| b.is_ascii_digit())
                            && !project.is_empty()
                    })
                    .ok_or_else(|| error("Empty Changes outcome has no provable Project owner"))?;
                let expected =
                    crate::authority::stable_id("payload", &format!("stop-all|{project}"));
                if payload_basis != expected {
                    return Err(error(
                        "Empty Changes outcome payload does not prove Project owner",
                    ));
                }
                return Ok(project.into());
            }
            let project = owned(&values[0], "projectId")?;
            if values
                .iter()
                .any(|v| v["projectId"].as_str() != Some(&project))
            {
                return Err(error("Authority command spans Projects"));
            }
            Ok(project)
        }
        "ChangeCommit" => Err(error(
            "Unfinished legacy Change postcondition must be resolved before Project conversion",
        )),
        _ => Err(error(crate::error::ErrorInput::message(format!(
            "Unsupported offline Authority outcome {kind}"
        )))),
    }
}
impl AuthorityRepository {
    #[cfg(test)]
    pub fn create_project_database(
        path: &Path,
        project: &ProjectId,
        store: &AuthorityStore,
    ) -> Result<Self, AuthorityError> {
        crate::project_storage::ProjectDatabase::create(path, project).map_err(error)?;
        let mut db = crate::project_storage::ProjectDatabase::open(path, project).map_err(error)?;
        Self::import_project_records(&mut db, project, store)?;
        drop(db);
        Self::open_project(path, project)
    }
    pub fn import_project_records(
        db: &mut Connection,
        project: &ProjectId,
        store: &AuthorityStore,
    ) -> Result<(), AuthorityError> {
        let value = serde_json::to_value(store).map_err(error)?;
        for (key, outcome) in value["command_outcomes"]
            .as_object()
            .ok_or_else(|| error("Missing command outcomes"))?
        {
            let basis = value["command_payloads"]
                .get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| error("Missing command payload"))?;
            if owner(outcome, key, basis)? != project.as_str() {
                return Err(error("Imported command belongs to another Project"));
            }
        }
        crate::project_storage::ProjectDatabase::verify(db, project).map_err(error)?;
        let result = (|| {
            let tx = db.transaction().map_err(error)?;
            tx.execute_batch("CREATE TEMP TABLE import_expected(kind TEXT,key TEXT,digest TEXT,PRIMARY KEY(kind,key));CREATE TEMP TABLE import_commands(id TEXT PRIMARY KEY,payload TEXT,outcome TEXT);CREATE TEMP TABLE import_attempt_bindings(id TEXT PRIMARY KEY,project_id TEXT,workspace_id TEXT);CREATE TEMP TABLE import_accept_projects(id TEXT PRIMARY KEY,project_id TEXT);").map_err(error)?;
            for kind in [
                "changes",
                "attempts",
                "epochs",
                "leases",
                "receipts",
                "accept_progress",
                "cleanup_progress",
                "reviews.drafts",
                "reviews.submitted",
                "reviews.commands",
                "command_payloads",
                "command_outcomes",
            ] {
                let mut records = &value;
                for segment in kind.split('.') {
                    records = &records[segment];
                }
                for (key, record) in records.as_object().ok_or_else(|| {
                    error(crate::error::ErrorInput::message(format!(
                        "Missing {kind} map"
                    )))
                })? {
                    if kind == "changes" && record["projectId"].as_str() != Some(project.as_str()) {
                        return Err(error("Imported Change belongs to another Project"));
                    }
                    write::record_to(&tx, kind, key, record.clone(), "authority_command_receipts")?;
                }
            }
            import::finalize_commands_to(&tx, "authority_command_receipts")?;
            import::validate_relations(&tx, true)?;
            {
                let mut statement = tx
                    .prepare("SELECT kind,key,digest FROM import_expected ORDER BY kind,key")
                    .map_err(error)?;
                let mut rows = statement.query([]).map_err(error)?;
                while let Some(row) = rows.next().map_err(error)? {
                    let kind: String = row.get(0).map_err(error)?;
                    let key: String = row.get(1).map_err(error)?;
                    let expected: String = row.get(2).map_err(error)?;
                    let actual =
                        read::imported_record_from(&tx, &kind, &key, "authority_command_receipts")?;
                    let actual = format!("{:x}", Sha256::digest(json(&actual)?.as_bytes()));
                    if actual != expected {
                        return Err(error(crate::error::ErrorInput::message(format!(
                            "Project Authority import roundtrip mismatch at {kind}/{key}"
                        ))));
                    }
                }
            }
            let bytes = serde_json::to_vec(&value).map_err(error)?;
            tx.execute("UPDATE authority_storage_meta SET source_sha256=?1,source_bytes=?2,imported=1,published=1 WHERE singleton=1",params![format!("{:x}",Sha256::digest(&bytes)),i64::try_from(bytes.len()).map_err(error)?]).map_err(error)?;
            tx.commit().map_err(error)?;
            Ok(())
        })();
        result
    }
}
