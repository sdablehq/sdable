use crate::project_storage::{ProjectStorageError, Result, failure};
use crate::authority::AttemptId;
use rusqlite::{Connection, OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalCaptureRegistration {
    pub attempt_id: AttemptId,
    pub request_key: String,
    pub workspace_id: String,
    pub capture_id: String,
    pub ready: bool,
}

pub fn find_by_request(
    conn: &Connection,
    attempt: &AttemptId,
    request_key: &str,
) -> Result<Option<TerminalCaptureRegistration>> {
    conn.query_row(
        "SELECT attempt_id,request_key,workspace_id,capture_id,ready
         FROM terminal_capture_registrations WHERE attempt_id=?1 AND request_key=?2",
        params![attempt.as_str(), request_key],
        row,
    )
    .optional()
    .map_err(failure)
}

pub fn find_by_capture(
    conn: &Connection,
    attempt: &AttemptId,
    capture_id: &str,
) -> Result<Option<TerminalCaptureRegistration>> {
    conn.query_row(
        "SELECT attempt_id,request_key,workspace_id,capture_id,ready
         FROM terminal_capture_registrations WHERE attempt_id=?1 AND capture_id=?2",
        params![attempt.as_str(), capture_id],
        row,
    )
    .optional()
    .map_err(failure)
}

pub fn registrations_for_attempt(
    conn: &Connection,
    attempt: &AttemptId,
) -> Result<Vec<TerminalCaptureRegistration>> {
    let mut statement = conn
        .prepare(
            "SELECT attempt_id,request_key,workspace_id,capture_id,ready
             FROM terminal_capture_registrations WHERE attempt_id=?1
             ORDER BY request_key",
        )
        .map_err(failure)?;
    statement
        .query_map(params![attempt.as_str()], row)
        .map_err(failure)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(failure)
}

pub fn reserve(
    conn: &Connection,
    attempt: &AttemptId,
    request_key: &str,
    workspace_id: &str,
    capture_id: &str,
) -> Result<TerminalCaptureRegistration> {
    conn.execute(
        "INSERT INTO terminal_capture_registrations
             (attempt_id,request_key,workspace_id,capture_id,ready)
         VALUES(?1,?2,?3,?4,0)
         ON CONFLICT(attempt_id,request_key) DO NOTHING",
        params![attempt.as_str(), request_key, workspace_id, capture_id],
    )
    .map_err(failure)?;
    let registration = find_by_request(conn, attempt, request_key)?.ok_or_else(|| {
        ProjectStorageError::Persistence("Terminal capture registration disappeared".into())
    })?;
    if registration.workspace_id != workspace_id {
        return Err(ProjectStorageError::Conflict(
            "Terminal capture request key belongs to another Workspace".into(),
        ));
    }
    Ok(registration)
}

pub fn mark_ready(conn: &Connection, attempt: &AttemptId, request_key: &str) -> Result<()> {
    let changed = conn
        .execute(
            "UPDATE terminal_capture_registrations SET ready=1
             WHERE attempt_id=?1 AND request_key=?2",
            params![attempt.as_str(), request_key],
        )
        .map_err(failure)?;
    if changed == 0 {
        return Err(ProjectStorageError::Conflict(
            "Terminal capture registration is unavailable".into(),
        ));
    }
    Ok(())
}

pub fn remove_for_attempt(conn: &Connection, attempt: &AttemptId) -> Result<usize> {
    conn.execute(
        "DELETE FROM terminal_capture_registrations WHERE attempt_id=?1",
        params![attempt.as_str()],
    )
    .map_err(failure)
}

pub fn remove_for_capture(conn: &Connection, attempt: &AttemptId, capture_id: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM terminal_capture_registrations WHERE attempt_id=?1 AND capture_id=?2",
        params![attempt.as_str(), capture_id],
    )
    .map_err(failure)?;
    Ok(())
}

fn row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TerminalCaptureRegistration> {
    Ok(TerminalCaptureRegistration {
        attempt_id: AttemptId::from(row.get::<_, String>(0)?),
        request_key: row.get(1)?,
        workspace_id: row.get(2)?,
        capture_id: row.get(3)?,
        ready: row.get::<_, i64>(4)? != 0,
    })
}
