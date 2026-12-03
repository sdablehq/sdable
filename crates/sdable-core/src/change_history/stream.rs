use super::*;

pub(super) struct Stream {
    pub version: u64,
    pub last_sequence: u64,
    pub complete_from: Option<u64>,
    pub earlier_gap: bool,
    pub has_raw: bool,
    pub first_visible: u64,
    pub pending_cutover: bool,
}

pub(super) fn read(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    expected: Option<u64>,
) -> Result<Stream, AuthorityError> {
    let stored = db
        .query_row(
            "SELECT s.project_id, s.history_version, s.last_sequence, s.complete_from_sequence,
                s.has_earlier_gap, tail.schema_version,
                (SELECT schema_version FROM change_history_events
                 WHERE change_id=s.change_id ORDER BY sequence LIMIT 1)
         FROM change_history_streams s LEFT JOIN change_history_events tail
           ON tail.change_id=s.change_id AND tail.sequence=s.last_sequence
         WHERE s.change_id=?1",
            [change.as_str()],
            |r| {
                let last = query::number(r, 2)?;
                let tail: Option<u32> = r.get(5)?;
                let first: Option<u32> = r.get(6)?;
                let pending_cutover = matches!(tail, Some(2..=4));
                let complete_from = if pending_cutover {
                    Some(last + 1)
                } else {
                    query::optional_number(r, 3)?
                };
                Ok((
                    r.get::<_, String>(0)?,
                    Stream {
                        version: query::number(r, 1)? + u64::from(pending_cutover),
                        last_sequence: last,
                        complete_from,
                        earlier_gap: pending_cutover || r.get(4)?,
                        has_raw: tail.is_some() && !pending_cutover,
                        first_visible: if matches!(first, Some(2..=4)) {
                            complete_from.unwrap_or(1)
                        } else {
                            1
                        },
                        pending_cutover,
                    },
                ))
            },
        )
        .optional()
        .map_err(error)?;
    let stream = match stored {
        Some((owner, stream)) if owner == project.as_str() => stream,
        Some(_) => return Err(AuthorityError::ProjectMismatch),
        None => Stream {
            version: 1,
            last_sequence: 0,
            complete_from: None,
            earlier_gap: true,
            has_raw: false,
            first_visible: 1,
            pending_cutover: false,
        },
    };
    if let Some(expected) = expected {
        if expected != stream.version {
            return Err(AuthorityError::HistoryVersionChanged {
                expected,
                actual: stream.version,
            });
        }
    }
    Ok(stream)
}
