use rusqlite::{Connection, Params};
use std::collections::BTreeSet;

pub(crate) const IMAGE_PREFIX: &str = "sdable-image-v1:";

pub(crate) fn collect_images(
    db: &Connection,
    retained_payloads: &str,
    bindings: impl Params,
    result: &mut BTreeSet<String>,
) -> rusqlite::Result<()> {
    let mut statement = db.prepare(&format!(
        "SELECT DISTINCT item.atom FROM ({retained_payloads}) AS retained, json_tree(retained.payload) AS item
         WHERE item.type='text' AND instr(item.atom,'{IMAGE_PREFIX}')=1"
    ))?;
    let rows = statement.query_map(bindings, |row| row.get::<_, String>(0))?;
    for row in rows {
        result.insert(row?);
    }
    Ok(())
}
