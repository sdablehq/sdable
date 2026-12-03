#![cfg(test)]
use super::*;
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use serde_json::json;
use std::{cell::Cell, path::PathBuf};

struct SqlitePackage {
    path: PathBuf,
    target: u32,
    steps: Vec<StorageUpgradeStep>,
    fail_before_commit_at: Cell<Option<u32>>,
    fail_after_commit_at: Cell<Option<u32>>,
    fail_formal_read_after_execution: Cell<bool>,
    executions: Cell<u32>,
}

impl SqlitePackage {
    fn new(path: PathBuf, target: u32) -> Self {
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE facts(value INTEGER NOT NULL); INSERT INTO facts VALUES(1); PRAGMA user_version=1;").unwrap();
        drop(db);
        Self {
            path,
            target,
            steps: (1..target)
                .map(|source| StorageUpgradeStep {
                    id: format!("test.sqlite.{source}-to-{}", source + 1),
                    source_version: source,
                    target_version: source + 1,
                })
                .collect(),
            fail_before_commit_at: Cell::new(None),
            fail_after_commit_at: Cell::new(None),
            fail_formal_read_after_execution: Cell::new(false),
            executions: Cell::new(0),
        }
    }
    fn facts(&self) -> (u32, u32) {
        let db = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let version = db
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        let value = db
            .query_row("SELECT value FROM facts", [], |row| row.get(0))
            .unwrap();
        (version, value)
    }
}

impl StorageUpgradePackage for SqlitePackage {
    fn object_id(&self) -> &str {
        "test.sqlite"
    }
    fn target_version(&self) -> u32 {
        self.target
    }
    fn committed_version(&self) -> Result<u32, AppError> {
        if self.fail_formal_read_after_execution.get() && self.executions.get() > 0 {
            return Err(ErrorScope::named("storageMaintenance")
                .source(std::io::Error::other("formal SQLite version read failed")));
        }
        let db = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(upgrade_source)?;
        db.query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(upgrade_source)
    }
    fn validate_committed(&self, version: u32) -> Result<(), AppError> {
        let (actual, value) = self.facts();
        if actual != version || value != version {
            return Err(upgrade_error(format!(
                "SQLite data/version mismatch: {actual}/{value}"
            )));
        }
        Ok(())
    }
    fn registered_steps(&self) -> Result<Vec<StorageUpgradeStep>, AppError> {
        Ok(self.steps.clone())
    }
    fn execute_step(
        &self,
        step: &StorageUpgradeStep,
        on_phase: &mut dyn FnMut(String) -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        on_phase("Convert".into())?;
        self.executions.set(self.executions.get() + 1);
        let mut db = Connection::open(&self.path).map_err(upgrade_source)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(upgrade_source)?;
        let version: u32 = tx
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(upgrade_source)?;
        if version != step.source_version {
            return Err(upgrade_error("source changed under transaction"));
        }
        tx.execute("UPDATE facts SET value=?1", [step.target_version])
            .map_err(upgrade_source)?;
        tx.pragma_update(None, "user_version", step.target_version)
            .map_err(upgrade_source)?;
        if self.fail_before_commit_at.get() == Some(step.target_version) {
            let mut error = ErrorScope::named("projectPreparation")
                .source(std::io::Error::other("injected SQLite transaction failure"));
            error.context =
                json!({"objectId": self.object_id(), "targetVersion": step.target_version});
            return Err(error);
        }
        tx.commit().map_err(upgrade_source)?;
        on_phase("Publish".into())?;
        if self.fail_after_commit_at.get() == Some(step.target_version) {
            return Err(upgrade_error("SQLite response lost after commit"));
        }
        Ok(())
    }
}

#[test]
fn sqlite_two_steps_commit_independently_and_resume_after_rollback() {
    let dir = tempfile::tempdir().unwrap();
    let package = SqlitePackage::new(dir.path().join("data.sqlite3"), 3);
    package.fail_before_commit_at.set(Some(3));
    let mut updates = Vec::new();
    let reason = run_numeric_package(&package, &mut |object| {
        updates.push(object);
        Ok(())
    })
    .unwrap_err();
    assert!(
        reason
            .technical_detail
            .contains("injected SQLite transaction failure")
    );
    let failed = updates.last().unwrap();
    let failure = serde_json::to_value(failed.error.as_ref().unwrap()).unwrap();
    let step_failure = serde_json::to_value(failed.steps[1].error.as_ref().unwrap()).unwrap();
    assert_eq!(failure, step_failure);
    assert_eq!(failure["code"], json!(reason.code.get()));
    assert_eq!(failure["data"]["context"]["targetVersion"], json!(3));
    assert!(
        failure["data"]["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| {
                source["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("injected SQLite transaction failure"))
            })
    );
    assert_eq!(package.facts(), (2, 2));
    assert_eq!(package.executions.get(), 2);
    assert!(updates.iter().all(|object| {
        object
            .steps
            .iter()
            .filter(|step| step.status == UpgradeStatus::Active)
            .count()
            <= 1
    }));
    assert!(
        updates
            .iter()
            .any(|object| object.steps[0].status == UpgradeStatus::Active
                && object.steps[1].status == UpgradeStatus::Pending)
    );
    package.fail_before_commit_at.set(None);
    let completed = run_numeric_package(&package, &mut |_| Ok(())).unwrap();
    assert!(completed.error.is_none());
    assert!(completed.steps.iter().all(|step| step.error.is_none()));
    assert_eq!(completed.source_version, "2");
    assert_eq!(completed.committed_version.as_deref(), Some("3"));
    assert_eq!(package.facts(), (3, 3));
    assert_eq!(package.executions.get(), 3);
    let reopened = run_numeric_package(&package, &mut |_| Ok(())).unwrap();
    assert!(reopened.steps.is_empty());
    assert_eq!(package.executions.get(), 3);
}

#[test]
fn sqlite_failed_verification_and_reporting_keep_execution_error_primary() {
    let dir = tempfile::tempdir().unwrap();
    let package = SqlitePackage::new(dir.path().join("data.sqlite3"), 2);
    package.fail_before_commit_at.set(Some(2));
    package.fail_formal_read_after_execution.set(true);
    let failure = run_numeric_package(&package, &mut |object| {
        if object.status == UpgradeStatus::Failed {
            Err(ErrorScope::named("startupPreparation")
                .source(std::io::Error::other("failed snapshot publication")))
        } else {
            Ok(())
        }
    })
    .unwrap_err();
    assert_eq!(
        failure.code,
        ErrorScope::named("projectPreparation").descriptor().code
    );
    assert!(
        failure
            .technical_detail
            .contains("injected SQLite transaction failure")
    );
    let diagnostics = failure.diagnostic_data();
    let handling = &diagnostics["handlingErrors"];
    assert_eq!(handling.as_array().unwrap().len(), 2);
    assert!(
        handling
            .to_string()
            .contains("formal SQLite version read failed")
    );
    assert!(handling.to_string().contains("failed snapshot publication"));
    assert_eq!(package.facts(), (1, 1));
    package.fail_formal_read_after_execution.set(false);
    package.fail_before_commit_at.set(None);
    let retried = run_numeric_package(&package, &mut |_| Ok(())).unwrap();
    assert_eq!(retried.committed_version.as_deref(), Some("2"));
    assert!(retried.error.is_none());
    assert!(retried.steps.iter().all(|step| step.error.is_none()));
}

#[test]
fn sqlite_completed_commit_keeps_required_reporting_failure_structured() {
    let dir = tempfile::tempdir().unwrap();
    let package = SqlitePackage::new(dir.path().join("data.sqlite3"), 2);
    let mut updates = Vec::new();
    let failure = run_numeric_package(&package, &mut |object| {
        if object.status == UpgradeStatus::Completed {
            return Err(
                ErrorScope::named("startupPreparation").source(std::io::Error::other(
                    "completed snapshot publication failed",
                )),
            );
        }
        updates.push(object);
        Ok(())
    })
    .unwrap_err();
    assert_eq!(
        failure.code,
        ErrorScope::named("startupPreparation").descriptor().code
    );
    assert_eq!(package.facts(), (2, 2));
    let failed = updates.last().unwrap();
    assert_eq!(failed.status, UpgradeStatus::Failed);
    assert_eq!(failed.committed_version.as_deref(), Some("2"));
    assert_eq!(failed.steps[0].status, UpgradeStatus::Completed);
    let serialized = serde_json::to_value(failed.error.as_ref().unwrap()).unwrap();
    assert_eq!(serialized["code"], json!(failure.code.get()));
    assert!(
        serialized["data"]["sources"]
            .to_string()
            .contains("completed snapshot publication failed")
    );
}

#[test]
fn sqlite_committed_step_survives_lost_response_and_phase_callback() {
    for callback_lost in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let package = SqlitePackage::new(dir.path().join("data.sqlite3"), 3);
        if !callback_lost {
            package.fail_after_commit_at.set(Some(2));
        }
        let mut lost = false;
        let completed = run_numeric_package(&package, &mut |object| {
            if callback_lost && !lost && object.phase.as_deref() == Some("Publish") {
                lost = true;
                return Err(upgrade_error("phase event lost after commit"));
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(completed.committed_version.as_deref(), Some("3"));
        assert_eq!(package.facts(), (3, 3));
        assert_eq!(package.executions.get(), 2);
        assert!(
            run_numeric_package(&package, &mut |_| Ok(()))
                .unwrap()
                .steps
                .is_empty()
        );
    }
}

#[test]
fn sqlite_future_unknown_missing_duplicate_and_jump_refuse_before_write() {
    for case in ["future", "unknown", "missing", "duplicate", "jump"] {
        let dir = tempfile::tempdir().unwrap();
        let mut package = SqlitePackage::new(dir.path().join("data.sqlite3"), 3);
        match case {
            "future" | "unknown" => {
                let db = Connection::open(&package.path).unwrap();
                let version = if case == "future" { 4 } else { 0 };
                db.execute("UPDATE facts SET value=?1", [version]).unwrap();
                db.pragma_update(None, "user_version", version).unwrap();
            }
            "missing" => {
                package.steps.pop();
            }
            "duplicate" => {
                package.steps.push(package.steps[0].clone());
            }
            "jump" => {
                package.steps[0].target_version = 3;
            }
            _ => unreachable!(),
        }
        let before = std::fs::read(&package.path).unwrap();
        assert!(
            run_numeric_package(&package, &mut |_| Ok(())).is_err(),
            "{case}"
        );
        assert_eq!(package.executions.get(), 0, "{case}");
        assert_eq!(std::fs::read(&package.path).unwrap(), before, "{case}");
    }
}
