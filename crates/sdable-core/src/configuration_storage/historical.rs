use super::*;
use crate::managed_storage::{self, Identity};
pub fn read_value(db: &Connection, identity: &Identity) -> Result<Snapshot<Value>> {
    let bytes: Option<Vec<u8>> = db
        .query_row(
            "SELECT envelope FROM configuration_values WHERE kind=?1",
            [&identity.kind],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql_error)?;
    let bytes = bytes.ok_or(StorageError::Missing)?;
    managed_storage::decode(&bytes, identity, &|_: &Value| {
        Ok::<_, crate::error::ErrorInput>(())
    })
}
pub fn insert_initial(db: &Connection, identity: &Identity, value: &Value) -> Result<()> {
    let (_, bytes) = managed_storage::serialize_current(identity, value, |_| Ok(()))?;
    db.execute(
        "INSERT INTO configuration_values(kind,envelope,checksum) VALUES(?1,?2,?3)",
        (&identity.kind, &bytes, checksum(&bytes)),
    )
    .map_err(sql_error)?;
    Ok(())
}
pub fn acquire_writer(path: &Path, identity: &Identity) -> Result<WriterLease> {
    super::acquire_writer(
        path,
        &ConfigurationIdentity {
            kind: identity.kind.clone(),
            owner: identity.owner.clone(),
        },
    )
}
