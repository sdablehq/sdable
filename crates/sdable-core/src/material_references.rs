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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_selects_retained_payloads_and_the_scanner_follows_nested_references() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE samples(keep INTEGER, body TEXT);
         INSERT INTO samples VALUES (0, '\"sdable-image-v1:unused\"'),
         (1, '{\"array\":[\"sdable-image-v1:kept\",\"sdable-image-v1:kept\",\"text sdable-image-v1:ignored\"]}');").unwrap();
        let mut result = BTreeSet::new();
        let query = "SELECT body AS payload FROM samples WHERE keep=?1";
        collect_images(&db, query, [1], &mut result).unwrap();
        assert_eq!(result, BTreeSet::from(["sdable-image-v1:kept".into()]));
        db.execute("INSERT INTO samples VALUES (1, 'invalid')", [])
            .unwrap();
        assert!(collect_images(&db, query, [1], &mut result).is_err());
    }
}
