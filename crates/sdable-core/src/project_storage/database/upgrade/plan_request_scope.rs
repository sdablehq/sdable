use super::*;

pub(super) fn inspect_v4(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::super::schema::verify_v4(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

pub(super) fn add_request_scope(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v4(db, project)?;
    db.execute_batch(PLAN_REQUEST_SCOPE_COLUMN)
        .map_err(failure)?;
    db.execute(
        "WITH registrations AS MATERIALIZED (
             SELECT m.plan_version_id, v.initiative_id, b.basis_json,
                    row_number() OVER (PARTITION BY m.plan_version_id ORDER BY v.rowid) AS admission
             FROM initiative_plan_members m
             JOIN initiative_plan_versions v USING(version_id)
             JOIN initiative_plan_member_bases b USING(version_id, member_key)
             WHERE m.plan_version_id IS NOT NULL
         )
         UPDATE definition_plan_project_receipts AS receipt SET initiative_request = coalesce((
             SELECT json_array(r.initiative_id, json_extract(r.basis_json, '$.directPredecessors'))
             FROM registrations r WHERE r.plan_version_id = receipt.version_id AND r.admission = 1
         ), 'null') WHERE receipt.version_id IS NOT NULL",
        [],
    )
    .map_err(failure)?;
    Ok(())
}
