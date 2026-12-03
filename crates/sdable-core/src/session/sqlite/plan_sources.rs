use super::read_scope::Records;
use super::*;
use crate::session::native_source::PlanVersionSource;

pub(super) fn load(
    db: &Connection,
    store: &mut SessionStore,
    scope: &SessionReadScope,
    receipt_table: &str,
) -> Result<(), SessionError> {
    if store.turns.is_empty() || receipt_table != "session_command_receipts" {
        return Ok(());
    }
    let turns = scope.query("SELECT id FROM turns", Records::Turns);
    let mut query = db.prepare(&format!(
        "SELECT s.request_id,s.turn_id,v.plan_id,s.anchor_json FROM definition_plan_version_sources s
         JOIN definition_plan_project_receipts r USING(request_id) JOIN definition_plan_project_versions v USING(version_id) WHERE s.turn_id IN ({turns})"
    )).map_err(persistence)?;
    let mut rows = query.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let raw: Option<String> = row.get(3).map_err(persistence)?;
        store.plan_sources.insert(
            row.get(0).map_err(persistence)?,
            PlanVersionSource {
                turn: TurnId::from(row.get::<_, String>(1).map_err(persistence)?),
                plan_id: row.get(2).map_err(persistence)?,
                anchor: raw.map(decode).transpose()?,
            },
        );
    }
    Ok(())
}

pub(super) fn persist(
    db: &Connection,
    previous: &SessionStore,
    next: &SessionStore,
) -> Result<(), SessionError> {
    for (request, source) in &next.plan_sources {
        let Some(anchor) = source.anchor.as_ref() else {
            continue;
        };
        if previous
            .plan_sources
            .get(request)
            .and_then(|old| old.anchor.as_ref())
            == Some(anchor)
        {
            continue;
        }
        let raw = encode(anchor)?;
        let updated = db
            .execute(
                "UPDATE definition_plan_version_sources SET anchor_json=?1
            WHERE request_id=?2 AND turn_id=?3 AND (anchor_json IS NULL OR anchor_json=?1)",
                (&raw, request, source.turn.as_str()),
            )
            .map_err(persistence)?;
        if updated != 1 {
            return Err(SessionError::EventPayloadMismatch(request.clone()));
        }
    }
    Ok(())
}
