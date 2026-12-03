use super::*;
use crate::error::ErrorInput;
use crate::evidence::resources::collect_references;
use std::collections::BTreeSet;

pub(crate) fn references(
    db: &Connection,
    cleanup: &ChangeId,
    result: &mut BTreeSet<String>,
) -> Result<(), ErrorInput> {
    for table in records::TABLES.iter().copied().chain(["work_gate_results"]) {
        collect_references(db, table, "record_json", None, cleanup, result)?;
    }
    Ok(())
}
