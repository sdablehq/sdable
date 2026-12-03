use super::*;
pub(super) fn clear_history(db: &Connection, id: &ChangeId) -> Result<(), AuthorityError> {
    db.execute("DELETE FROM authority_command_receipts WHERE domain='authority' AND (json_extract(outcome_json,'$.Change.id')=?1 OR json_extract(outcome_json,'$.AttentionResolution.change.id')=?1 OR json_extract(outcome_json,'$.Attempt.changeId')=?1 OR json_extract(outcome_json,'$.Receipt.change_id')=?1)",[id.as_str()]).map_err(error)?;
    db.execute("UPDATE authority_command_receipts SET outcome_json=json_set(outcome_json,'$.Changes',json((SELECT json_group_array(json(value)) FROM json_each(outcome_json,'$.Changes') WHERE json_extract(value,'$.id')<>?1))) WHERE domain='authority' AND outcome_kind='Changes' AND EXISTS(SELECT 1 FROM json_each(outcome_json,'$.Changes') WHERE json_extract(value,'$.id')=?1)",[id.as_str()]).map_err(error)?;
    db.execute("DELETE FROM authority_command_receipts WHERE domain='authority' AND outcome_kind='Changes' AND json_array_length(outcome_json,'$.Changes')=0",[]).map_err(error)?;
    Ok(())
}
