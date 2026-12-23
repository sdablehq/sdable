use super::*;
use crate::{configuration_storage as configuration, error::ErrorInput};
use rusqlite::Connection;
use serde_json::Value;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SequentialStore {
    next_id: u64,
    principles: Vec<PrincipleRecord>,
}

fn decode(value: &Value, scope: &PrincipleScope) -> Result<PrincipleStore, ErrorInput> {
    let old: SequentialStore = serde_json::from_value(value.clone())?;
    if serde_json::to_value(&old)? != *value || old.principles.iter().any(|r| &r.scope != scope) {
        return Err("Invalid sequential Principle store or owner".into());
    }
    let store = PrincipleStore {
        principles: old.principles,
    };
    store.validate_records(true).map_err(ErrorInput::message)?;
    Ok(store)
}

pub fn inspect(value: &Value, scope: &PrincipleScope) -> Result<(), ErrorInput> {
    decode(value, scope).map(|_| ())
}

pub fn convert(db: &Connection, scope: &PrincipleScope) -> Result<(), ErrorInput> {
    let identity = match scope {
        PrincipleScope::Global => PrincipleStore::global_storage_identity(),
        PrincipleScope::Project { project_id } => PrincipleStore::storage_identity(project_id),
    };
    let mut snapshot = configuration::read_value(db, &identity)?;
    let mut store = decode(&snapshot.value, scope)?;
    for record in &mut store.principles {
        record.legacy_key = Some(std::mem::replace(&mut record.key, fresh_key()?));
    }
    store.validate_current().map_err(ErrorInput::message)?;
    snapshot.value = serde_json::to_value(store)?;
    configuration::write_snapshot(db, &identity, &snapshot)?;
    Ok(())
}
