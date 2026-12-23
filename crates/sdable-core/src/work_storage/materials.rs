use super::records;
use crate::{authority::ChangeId, material_references::collect_images};
use rusqlite::Connection;
use std::collections::BTreeSet;

pub(crate) fn references(
    db: &Connection,
    cleanup: &ChangeId,
    result: &mut BTreeSet<String>,
) -> rusqlite::Result<()> {
    for table in records::TABLES.iter().copied().chain(["work_gate_results"]) {
        let retained = format!(
            "SELECT record_json AS payload FROM {table} WHERE change_id IS NULL OR change_id<>?1"
        );
        collect_images(db, &retained, [cleanup.as_str()], result)?;
    }
    Ok(())
}
