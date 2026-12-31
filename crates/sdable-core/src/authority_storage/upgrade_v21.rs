//! The last reader of the v15–20 definition format. Never expose historical
//! discussion to an agent or grant a new confirmation during conversion.
use crate::ProjectId;
use crate::authority::{
    AuthorityStore, ChangeRecord, Stage, definition_documents_fingerprint,
    references::{DefinitionReference, Original},
    stable_id,
};
use crate::change_history::{self, HistoryData, HistoryFact, HistorySource};
use crate::project_storage::{ProjectStorageError, Result, failure};
use rusqlite::Connection;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Scope {
    plan: String,
    #[serde(default)]
    requirements: Vec<Commitment>,
    #[serde(default)]
    materials: Vec<Original>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revision: Option<SpecRevision>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Commitment {
    key: String,
    content: String,
    #[serde(default)]
    scenarios: Vec<String>,
    #[serde(default)]
    versions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum SpecRevision {
    Proposed {
        text: String,
    },
    Markdown {
        path: String,
        original: String,
        text: String,
    },
}

pub(crate) fn convert(db: &Connection, project: &ProjectId) -> Result<()> {
    let orphan: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM project_upgrade_archive r
        WHERE source='requirement' AND NOT EXISTS(SELECT 1 FROM project_upgrade_archive d
        WHERE d.source='definition' AND d.record_id=json_extract(r.payload_json,'$.changeId')))",
            [],
            |r| r.get(0),
        )
        .map_err(failure)?;
    if orphan {
        return Err(ProjectStorageError::Invalid(
            "Unowned historical requirement".into(),
        ));
    }
    let mut stmt = db
        .prepare(
            "SELECT source,record_id,payload_json,original_digest FROM project_upgrade_archive
        WHERE source IN ('command','definition','proposal')",
        )
        .map_err(failure)?;
    let mut rows = stmt.query([]).map_err(failure)?;
    while let Some(row) = rows.next().map_err(failure)? {
        let source: String = row.get(0).map_err(failure)?;
        let id: String = row.get(1).map_err(failure)?;
        let raw: String = row.get(2).map_err(failure)?;
        match source.as_str() {
            "definition" => definition(
                db,
                project,
                &id,
                serde_json::from_str(&raw).map_err(failure)?,
            )?,
            "command" => command(db, &id, &raw, row.get(3).map_err(failure)?)?,
            _ => proposal(db, &id, &raw)?,
        }
    }
    history(db)
}

fn definition(db: &Connection, project: &ProjectId, id: &str, scope: Scope) -> Result<()> {
    let value = crate::authority_storage::read::project_change(db, id)
        .map_err(failure)?
        .ok_or_else(|| {
            ProjectStorageError::Invalid("Missing Change for historical definition".into())
        })?;
    let mut change: ChangeRecord = serde_json::from_value(value).map_err(failure)?;
    let before = change.clone();
    let notes = apply_scope(&mut change, &scope, true)?;
    if before != change {
        change.pin_originals(db).map_err(failure)?;
        let documents = change
            .definition_documents
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(failure)?;
        let originals = (!change.draft_originals.is_empty())
            .then(|| serde_json::to_string(&change.draft_originals))
            .transpose()
            .map_err(failure)?;
        db.execute("UPDATE change_definitions SET fingerprint=?2,documents_json=?3,draft_originals_json=?4 WHERE change_id=?1",
        (id,&change.definition_fingerprint,documents,originals)).map_err(failure)?;
    }
    if !notes.is_empty() && change.stage != Stage::Cancelled {
        change_history::append(
            db,
            project,
            &change.id,
            &[HistoryFact {
                source: HistorySource::Change {
                    revision: change.revision,
                    command_id: None,
                },
                occurred_at_ms: None,
                data: HistoryData::ImportedNote {
                    text: notes.join("\n\n"),
                },
            }],
        )
        .map_err(failure)?;
    }
    Ok(())
}

// A match must be unique by content (the reference key), with no missing scenarios.
// Never make a previously unsigned or outdated Definition executable.
fn apply_scope(change: &mut ChangeRecord, scope: &Scope, live: bool) -> Result<Vec<String>> {
    let mut notes = Vec::new();
    if !scope.plan.trim().is_empty() && scope.plan.trim() != change.description.trim() {
        notes.push(scope.plan.clone());
    }
    let signed = change.definition_documents.as_ref().is_some_and(|d| {
        change.definition_fingerprint.as_ref() == Some(&definition_documents_fingerprint(d))
    });
    let mut unresolved = false;
    let mut matched = Vec::new();
    for req in &scope.requirements {
        let mut candidates = change
            .requirements
            .iter()
            .filter(|item| item.content == req.content);
        if change.definition_documents.is_some()
            && candidates
                .next()
                .is_some_and(|item| req.scenarios.iter().all(|s| item.scenarios.contains(s)))
            && candidates.next().is_none()
            && req
                .versions
                .iter()
                .all(|v| scope.materials.iter().any(|m| &m.version == v))
        {
            matched.push(req);
        } else {
            unresolved = true;
            notes.push(
                std::iter::once(&req.content)
                    .chain(&req.scenarios)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
    }
    if let Some(revision) = &scope.revision {
        notes.push(match revision {
            SpecRevision::Proposed { text } => text.clone(),
            SpecRevision::Markdown { path, text, .. } => format!("{path}\n{text}"),
        });
    }
    for original in &scope.materials {
        let mut links = Vec::new();
        for req in &matched {
            if req.versions.contains(&original.version) && !links.contains(&req.content) {
                links.push(req.content.clone());
            }
        }
        if let Some(docs) = &mut change.definition_documents {
            if let Some(reference) = docs
                .references
                .iter_mut()
                .find(|r| r.original.version == original.version)
            {
                if reference.original.manifest != original.manifest {
                    return Err(ProjectStorageError::Invalid(
                        "Conflicting original manifests".into(),
                    ));
                }
                for link in links {
                    if !reference.requirements.contains(&link) {
                        reference.requirements.push(link);
                    }
                }
                continue;
            }
            if !links.is_empty() {
                docs.references.push(DefinitionReference {
                    original: original.clone(),
                    requirements: links,
                });
                continue;
            }
        }
        unresolved = true;
        if !change.draft_originals.contains(original) {
            change.draft_originals.push(original.clone());
        }
    }
    if live
        && matches!(change.stage, Stage::Running | Stage::Ready)
        && (unresolved
            || !signed
            || change
                .definition_documents
                .as_ref()
                .map(definition_documents_fingerprint)
                != change.definition_fingerprint)
    {
        return Err(ProjectStorageError::Conflict(format!(
            "Resolve the active definition of {} before upgrading",
            change.id.as_str()
        )));
    }
    if change.stage == Stage::Draft {
        if unresolved || !signed {
            change.definition_fingerprint = None;
        } else {
            change.definition_fingerprint = change
                .definition_documents
                .as_ref()
                .map(definition_documents_fingerprint);
        }
    }
    change.verify_references().map_err(failure)?;
    Ok(notes)
}

fn proposal(db: &Connection, id: &str, raw: &str) -> Result<()> {
    let mut review: Value = serde_json::from_str(raw).map_err(failure)?;
    let object = review.as_object_mut().unwrap();
    object.remove("delivery");
    object.entry("documents").or_insert(json!({}));
    // A saved version keeps its immutable fingerprint for confirmation replay.
    // A pending proposal must go through validation and submission again.
    db.execute("UPDATE definition_plan_project_versions SET review_json=?2,
        verified=CASE WHEN EXISTS(SELECT 1 FROM definition_plan_project_confirmations c
            WHERE c.version_id=?1 AND c.change_id IS NOT NULL) THEN verified ELSE 0 END WHERE version_id=?1",
        (id,review.to_string())).map_err(failure)?;
    Ok(())
}

fn command(db: &Connection, id: &str, raw: &str, mut basis: String) -> Result<()> {
    let mut outcome: Value = serde_json::from_str(raw).map_err(failure)?;
    let single = outcome.get("Change").is_some();
    let records = if single {
        std::slice::from_mut(&mut outcome["Change"])
    } else {
        outcome["Changes"]
            .as_array_mut()
            .ok_or_else(|| ProjectStorageError::Invalid("Invalid Changes receipt".into()))?
            .as_mut_slice()
    };
    for value in records {
        let map = value
            .as_object_mut()
            .ok_or_else(|| ProjectStorageError::Invalid("Invalid Change receipt".into()))?;
        let scope = map.remove("delivery").or_else(|| map.remove("legacyScope"));
        let removed = strip_requirements(value);
        if !removed && scope.is_none() {
            continue;
        }
        let mut change: ChangeRecord = serde_json::from_value(value.take()).map_err(failure)?;
        if removed {
            change.requirement_keys = change
                .requirements
                .iter()
                .map(|r| r.id.as_str().to_string())
                .collect();
        }
        if let Some(scope) = scope.filter(|s| !s.is_null()) {
            let scope: Scope = serde_json::from_value(scope).map_err(failure)?;
            let mut creation = None;
            if single && change.revision == 0 {
                let space: Option<String> = db
                    .query_row(
                        "SELECT initial_space FROM exploration_change_origins WHERE change_id=?1",
                        [change.id.as_str()],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(failure)?
                    .flatten();
                let mut old = AuthorityStore::receipt_creation_payload(&change, space.clone());
                if change.definition_fingerprint.is_none() {
                    old.push_str("|workflow");
                }
                old.push_str(&stable_id(
                    "delivery",
                    &serde_json::to_string(&scope).map_err(failure)?,
                ));
                if stable_id("payload", &old) == basis {
                    creation = Some(space);
                }
            }
            apply_scope(&mut change, &scope, false)?;
            if let Some(space) = creation {
                basis = stable_id(
                    "payload",
                    &AuthorityStore::receipt_creation_payload(&change, space),
                );
            }
        }
        *value = serde_json::to_value(change).map_err(failure)?;
    }
    db.execute("UPDATE authority_command_receipts SET outcome_json=?2,payload_basis=?3 WHERE domain='authority' AND command_id=?1",
        (id,outcome.to_string(),basis)).map_err(failure)?;
    Ok(())
}

// Only typed requirement arrays are rewritten. Historical free text is opaque.
fn strip_requirements(value: &mut Value) -> bool {
    let mut changed = false;
    match value {
        Value::Object(map) => {
            let field = map.get("field").is_some_and(|f| f == "requirements");
            for (key, v) in map {
                if (key == "requirements" || (field && key == "value"))
                    && let Some(items) = v.as_array_mut()
                {
                    let count = items.len();
                    items.retain(|r| r["kind"] != "outcome");
                    changed |= items.len() != count;
                } else {
                    changed |= strip_requirements(v);
                }
            }
        }
        Value::Array(items) => {
            for v in items {
                changed |= strip_requirements(v);
            }
        }
        _ => {}
    }
    changed
}

fn history(db: &Connection) -> Result<()> {
    for (table, key, column) in [
        ("change_history_events", "event_id", "payload_json"),
        ("change_history_imports", "source_id", "fact_json"),
    ] {
        let mut stmt = db
            .prepare(&format!(
                "SELECT {key},{column} FROM {table} WHERE instr({column},'\"outcome\"')"
            ))
            .map_err(failure)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(failure)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(failure)?;
        for (id, raw) in rows {
            let mut value: Value = serde_json::from_str(&raw).map_err(failure)?;
            if strip_requirements(&mut value) {
                db.execute(
                    "INSERT INTO project_upgrade_archive VALUES (?1,?2,?3,NULL)",
                    (table, &id, raw),
                )
                .map_err(failure)?;
                db.execute(
                    &format!("UPDATE {table} SET {column}=?2 WHERE {key}=?1"),
                    (id, value.to_string()),
                )
                .map_err(failure)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
