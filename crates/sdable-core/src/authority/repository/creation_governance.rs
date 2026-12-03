use super::*;

const EFFECT: &str = "retain sdable-schema-v1 governance pin";

impl AuthorityRepository {
    pub fn draft_governance_object(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<String>, AuthorityError> {
        creation_governance_object(&self.db, project, change)
    }
}

pub(in crate::authority) fn creation_governance_object(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<Option<String>, AuthorityError> {
    db.query_row(
        "SELECT result FROM effect_receipts WHERE project_id=?1 AND change_id=?2 AND state='Settled' AND description=?3",
        (project.as_str(), change.as_str(), EFFECT),
        |row| row.get::<_, String>(0),
    ).optional().map_err(error)
}

pub(in crate::authority) fn record_creation_governance(
    db: &Connection,
    draft: &ChangeRecord,
    object: Option<&str>,
) -> Result<(), AuthorityError> {
    let Some(object) = object else { return Ok(()) };
    let project = &draft.project_id;
    let mut before = AuthorityStore::default();
    hydrate::project(db, &mut before, project)?;
    before.changes.insert(draft.id.clone(), draft.clone());
    let mut next = before.clone();
    let lease = next.acquire_writer_lease(project, "draft-governance")?;
    let command = CommandId::from(format!("draft-governance:{}", draft.id.as_str()));
    let receipt = next.prepare_change_effect(command, &lease, &draft.id, EFFECT.into())?;
    next.settle_change_effect(
        &receipt.id,
        &lease,
        &draft.id,
        ReceiptState::Settled,
        Some(object.into()),
    )?;
    next.release_writer_lease(&lease)?;
    persist::delta(db, &before, &next)
}
