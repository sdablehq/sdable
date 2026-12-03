use super::read_scope::Records;
use super::*;

#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredCategory {
    provider_session_id: String,
    provider_turn_id: String,
    provider_item_id: String,
    part_id: String,
    part_kind: SessionMessagePartKind,
    activity_kind: SessionActivityKind,
}

impl StoredCategory {
    fn into_category(self, ordinal: Option<u64>) -> SessionPartCategory {
        SessionPartCategory {
            provider_session_id: self.provider_session_id,
            provider_turn_id: self.provider_turn_id,
            provider_item_id: self.provider_item_id,
            part_id: self.part_id,
            part_kind: self.part_kind,
            activity_kind: self.activity_kind,
            ordinal,
        }
    }

    fn from_category(category: &SessionPartCategory) -> Self {
        Self {
            provider_session_id: category.provider_session_id.clone(),
            provider_turn_id: category.provider_turn_id.clone(),
            provider_item_id: category.provider_item_id.clone(),
            part_id: category.part_id.clone(),
            part_kind: category.part_kind,
            activity_kind: category.activity_kind,
        }
    }
}

pub(super) fn load(
    db: &Connection,
    store: &mut SessionStore,
    scope: &SessionReadScope,
    receipt_table: &str,
) -> Result<(), SessionError> {
    if receipt_table == "command_receipts" {
        return Ok(());
    }
    load_rows(db, store, scope)
}

pub(super) fn load_rows(
    db: &Connection,
    store: &mut SessionStore,
    scope: &SessionReadScope,
) -> Result<(), SessionError> {
    let turns = scope.query("SELECT id FROM turns", Records::Turns);
    let mut statement = db.prepare(&format!(
        "SELECT turn_id,part_id,category_json,ordinal AS observed_ordinal FROM session_part_categories WHERE turn_id IN ({turns}) ORDER BY turn_id,observed_ordinal IS NULL,observed_ordinal,part_id"
    )).map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let turn_id = TurnId::from(row.get::<_, String>(0).map_err(persistence)?);
        let part_id: String = row.get(1).map_err(persistence)?;
        let identity: StoredCategory = decode(row.get(2).map_err(persistence)?)?;
        let category =
            identity.into_category(optional_stored_integer(row.get(3).map_err(persistence)?)?);
        let turn = store
            .turns
            .get(&turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        category.validate(turn, &category.provider_session_id)?;
        if part_id != category.part_id {
            return Err(SessionError::EventPayloadMismatch(part_id));
        }
        store
            .part_categories
            .entry(turn_id)
            .or_default()
            .push(category);
    }
    Ok(())
}

pub(super) fn persist(
    db: &Connection,
    previous: &SessionStore,
    next: &SessionStore,
    receipt_table: &str,
) -> Result<(), SessionError> {
    if receipt_table == "command_receipts" {
        if !next.part_categories.is_empty() {
            return Err(persistence(
                "Historical Session source cannot contain Part category records",
            ));
        }
        return Ok(());
    }
    for (turn_id, categories) in &next.part_categories {
        let turn = next
            .turns
            .get(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        for category in categories {
            category.validate(turn, &category.provider_session_id)?;
            if previous
                .part_categories
                .get(turn_id)
                .is_some_and(|old| old.contains(category))
            {
                continue;
            }
            let identity = StoredCategory::from_category(category);
            db.execute("INSERT INTO session_part_categories(turn_id,part_id,category_json,ordinal) VALUES(?1,?2,?3,?4) ON CONFLICT(turn_id,part_id) DO UPDATE SET category_json=excluded.category_json,ordinal=excluded.ordinal",
                params![turn_id.as_str(), category.part_id, encode(&identity)?, optional_sql_integer(category.ordinal)?]).map_err(persistence)?;
        }
    }
    Ok(())
}
