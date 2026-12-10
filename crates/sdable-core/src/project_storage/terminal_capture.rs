use super::{ProjectStorageError, Result, failure};
use crate::authority::AttemptId;
use rusqlite::{Connection, OptionalExtension, params};

/// A log file reserved by one Attempt before a verification command runs.
///
/// The registration is durable so that a Host restart can resume the same request key and
/// report a log file that disappeared. It never represents Evidence by itself.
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

/// Reserves the unique `(attempt, requestKey)` registration, returning the existing one on retry.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProjectId, project_storage::ProjectDatabase};

    fn database() -> (tempfile::TempDir, Connection) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.sqlite3");
        let project = ProjectId::from("terminal-capture-project".to_owned());
        ProjectDatabase::create(&path, &project).unwrap();
        let db = ProjectDatabase::open(&path, &project).unwrap();
        (directory, db)
    }

    #[test]
    fn reservation_is_unique_per_attempt_and_request_key() {
        let (_directory, db) = database();
        let attempt = AttemptId::from("attempt-a".to_owned());
        let first = reserve(&db, &attempt, "key", "workspace", "capture-a").unwrap();
        assert!(!first.ready);
        let retry = reserve(&db, &attempt, "key", "workspace", "capture-a").unwrap();
        assert_eq!(retry, first, "the retry resumes the original registration");
        let other = reserve(&db, &attempt, "other", "workspace", "capture-b").unwrap();
        assert_eq!(other.capture_id, "capture-b");
        assert!(
            reserve(&db, &attempt, "key", "other-workspace", "capture-a").is_err(),
            "reusing a request key from another workspace is not a silent rename"
        );
        let other_attempt = AttemptId::from("attempt-b".to_owned());
        reserve(&db, &other_attempt, "key", "workspace", "capture-c").unwrap();
        assert_eq!(registrations_for_attempt(&db, &attempt).unwrap().len(), 2);
        assert_eq!(remove_for_attempt(&db, &attempt).unwrap(), 2);
        assert_eq!(
            registrations_for_attempt(&db, &other_attempt)
                .unwrap()
                .len(),
            1,
            "retiring one Attempt keeps another Attempt's registrations"
        );
    }

    #[test]
    fn readiness_and_removal_survive_reopen() {
        let (directory, db) = database();
        let attempt = AttemptId::from("attempt-a".to_owned());
        reserve(&db, &attempt, "key", "workspace", "capture").unwrap();
        mark_ready(&db, &attempt, "key").unwrap();
        drop(db);
        let path = directory.path().join("project.sqlite3");
        let project = ProjectId::from("terminal-capture-project".to_owned());
        let reopened = ProjectDatabase::open(&path, &project).unwrap();
        assert!(
            find_by_capture(&reopened, &attempt, "capture")
                .unwrap()
                .unwrap()
                .ready
        );
        assert_eq!(remove_for_attempt(&reopened, &attempt).unwrap(), 1);
        assert!(
            find_by_capture(&reopened, &attempt, "capture")
                .unwrap()
                .is_none()
        );
    }
}
