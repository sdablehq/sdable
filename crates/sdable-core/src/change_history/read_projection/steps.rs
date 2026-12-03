use super::*;
pub(super) fn maintain(
    db: &Connection,
    event: &ReadEvent,
    node: &HistoryTimelineNode,
) -> Result<bool, AuthorityError> {
    let HistoryData::ActionStepRecorded {
        key,
        status,
        started_at_ms,
        finished_at_ms,
        ..
    } = &event.data
    else {
        return Ok(false);
    };
    let prior: Option<String> = if let Some(start) = started_at_ms {
        db.query_row("SELECT summary_json FROM change_history_node_steps WHERE node_id=?1 AND step_key=?2 AND started_at_ms=?3 ORDER BY first_sequence DESC LIMIT 1",(&node.id,key,sql_number(*start)?),|r|r.get(0)).optional().map_err(error)?
    } else {
        None
    };
    let prior: Option<HistoryStepLine> = prior
        .map(|raw| {
            serde_json::from_str(&raw).map_err(|cause| {
                AuthorityError::ContentDecode("Unreadable history step".into()).with_cause(cause)
            })
        })
        .transpose()?;
    let mut line = prior.unwrap_or_else(|| HistoryStepLine {
        id: event.summary.event_id.clone(),
        key: key.clone(),
        status: *status,
        time_kind: node.time_kind,
        end_recorded: false,
        end_at_ms: None,
        duration_ms: None,
        anchor_event_id: event.summary.event_id.clone(),
        first_sequence: event.summary.sequence,
        fragment: started_at_ms.is_none(),
    });
    let is_new = line.first_sequence == event.summary.sequence;
    line.status = *status;
    line.anchor_event_id = event.summary.event_id.clone();
    line.end_recorded = matches!(
        status,
        ActionStepStatus::Completed | ActionStepStatus::Failed | ActionStepStatus::Skipped
    );
    line.end_at_ms = if line.end_recorded {
        *finished_at_ms
    } else {
        None
    };
    line.duration_ms = if node.time_kind == HistoryTimeKind::LongRunning && line.end_recorded {
        started_at_ms
            .zip(*finished_at_ms)
            .and_then(|(s, e)| e.checked_sub(s))
    } else {
        None
    };
    db.execute("INSERT INTO change_history_node_steps VALUES (?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(step_id) DO UPDATE SET summary_json=excluded.summary_json",rusqlite::params![line.id,node.id,line.id,sql_number(line.first_sequence)?,key,started_at_ms.map(sql_number).transpose()?,json(&line)?]).map_err(error)?;
    Ok(is_new)
}
