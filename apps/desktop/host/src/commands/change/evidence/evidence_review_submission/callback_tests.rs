#![cfg(test)]
use super::test_support::{Fixture, fixture, fixture_with_basis};
use super::*;
use sdable_core::{
    command_execution::CommandExecutor,
    session::{SessionSpace, SessionStore},
};
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

struct PausedGit {
    native: Arc<dyn CommandExecutor>,
    first: AtomicBool,
    entered: mpsc::Sender<()>,
    release: Mutex<mpsc::Receiver<()>>,
}
impl CommandExecutor for PausedGit {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        if !self.first.swap(true, Ordering::SeqCst) {
            self.entered.send(()).unwrap();
            self.release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(15))
                .unwrap();
        }
        self.native.output(command, input, timeout, lease)
    }
}

fn git_workspace(root: &Path) -> (PathBuf, crate::git::GitSession, String) {
    let workspace = root.join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    assert!(
        Command::new("git")
            .arg("-C")
            .arg(&workspace)
            .arg("init")
            .output()
            .unwrap()
            .status
            .success()
    );
    std::fs::write(workspace.join("material.txt"), "original\n").unwrap();
    let git = crate::git::test_session();
    let basis = git.material_fingerprint(&workspace).unwrap();
    (workspace, git, basis)
}
fn capture(basis: &str) -> sdable_core::runtime::PreviewCapture {
    serde_json::from_value(json!({
        "id":"callback-capture", "route":"/", "filePath":"capture.png", "createdAtMs":1,
        "verificationBasis":basis, "imageSha256":super::super::capture_evidence::image_digest(b"original")
    })).unwrap()
}
fn submit_observation(
    f: &mut Fixture,
    image: bool,
    read_basis: impl FnOnce(&ChangeRecord) -> Result<String, ErrorInput>,
) -> Result<Value, ErrorInput> {
    if image {
        let reference = sdable_core::evidence::resources::retain(
            &f.directory.path().join("resources"),
            "data:image/png;base64,AQID",
        )
        .unwrap();
        f.repository
            .submit_capture_evidence(
                &f.input.project_id,
                &f.input.change_id,
                &f.input.attempt_id,
                Some(f.worker.id.clone()),
                &capture(&f.input.material_basis),
                &reference,
                "Fixture capture; no native observation",
                vec![],
                &f.input.material_basis,
                "callback-pair",
                read_basis,
            )
            .and_then(|pair| serde_json::to_value(pair).map_err(ErrorInput::from))
    } else {
        let revision = f.revision();
        let result = ReviewResult {
            codebase: CodebaseVerdict {
                summary: Some("Boundary execution result".into()),
                approved: true,
                reason: "Fixture result".into(),
            },
            verdicts: f
                .input
                .requirements
                .iter()
                .map(|r| RequirementVerdict {
                    summary: Some("Fixture conclusion".into()),
                    requirement_key: r.id.as_str().into(),
                    approved: true,
                    reason: "Fixture result".into(),
                    evidence_feedback: vec![],
                })
                .collect(),
        };
        f.repository
            .submit_evidence_review_for_turn(
                &f.reviewer,
                &f.turn,
                &f.sessions,
                revision,
                read_basis,
                result,
            )
            .and_then(|review| serde_json::to_value(review).map_err(ErrorInput::from))
    }
}

#[test]
fn review_and_capture_real_git_waits_do_not_lease_the_project_sql_writer() {
    for image in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let (workspace, git, basis) = git_workspace(directory.path());
        let mut f = fixture_with_basis(directory, vec![], false, &basis);
        let path = f.directory.path().join("project.sqlite3");
        let project = f.input.project_id.clone();
        let (entered, waiting) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let paused = git.with_executor(Arc::new(PausedGit {
            native: crate::control_plane::process::command_executor(),
            first: AtomicBool::new(false),
            entered,
            release: Mutex::new(released),
        }));
        let observations = Arc::new(AtomicUsize::new(0));
        let calls = observations.clone();
        let worker = std::thread::spawn(move || {
            let outcome = submit_observation(&mut f, image, |_| {
                calls.fetch_add(1, Ordering::SeqCst);
                paused
                    .material_fingerprint(&workspace)
                    .map_err(ErrorInput::source)
            });
            (f, outcome)
        });
        waiting.recv_timeout(Duration::from_secs(5)).unwrap();
        let (sent, committed) = mpsc::channel();
        let writer = std::thread::spawn(move || {
            let before = SessionStore::read_project_snapshot(&path, &project).unwrap();
            let mut next = before.clone();
            let session = next
                .open_global_session(
                    &project,
                    SessionSpace::Changes,
                    "codex".into(),
                    "parallel".into(),
                )
                .unwrap();
            let result = next
                .persist_project_delta(&path, &project, &before)
                .and_then(|_| SessionStore::read_project_snapshot(&path, &project))
                .map(|read| read.session(&session.id).is_some());
            sent.send(result).unwrap();
        });
        let before_git_returns = committed.recv_timeout(Duration::from_secs(3));
        release.send(()).unwrap();
        writer.join().unwrap();
        let (mut f, outcome) = worker.join().unwrap();
        assert_eq!(before_git_returns.unwrap().unwrap(), true);
        outcome.unwrap();
        assert_eq!(observations.load(Ordering::SeqCst), 1);
        let saved = serde_json::to_value(&f.work().evidence).unwrap();
        let basis = f.input.material_basis.clone();
        submit_observation(&mut f, image, |_| Ok(basis)).unwrap();
        assert_eq!(saved, serde_json::to_value(&f.work().evidence).unwrap());
    }
}

#[test]
fn changed_git_material_and_observation_failure_leave_no_submission_until_explicit_retry() {
    for image in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let (workspace, git, basis) = git_workspace(directory.path());
        let mut f = fixture_with_basis(directory, vec![], false, &basis);
        let before = serde_json::to_value(&f.work().evidence).unwrap();
        let calls = AtomicUsize::new(0);
        let error =
            ErrorScope::named("evidenceReviewStale").message("original observation failure");
        let identity = error.error_id().unwrap().to_owned();
        let failure = submit_observation(&mut f, image, |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            Err(error.into())
        })
        .unwrap_err();
        assert_eq!(
            failure.find_source::<ScopedError>().unwrap().error_id(),
            Some(identity.as_str())
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(before, serde_json::to_value(&f.work().evidence).unwrap());
        std::fs::write(workspace.join("material.txt"), "changed\n").unwrap();
        assert!(
            submit_observation(&mut f, image, |_| {
                calls.fetch_add(1, Ordering::SeqCst);
                git.material_fingerprint(&workspace)
                    .map_err(ErrorInput::source)
            })
            .is_err()
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(before, serde_json::to_value(&f.work().evidence).unwrap());
        std::fs::write(workspace.join("material.txt"), "original\n").unwrap();
        submit_observation(&mut f, image, |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            git.material_fingerprint(&workspace)
                .map_err(ErrorInput::source)
        })
        .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }
}

#[test]
fn change_mutated_during_observation_is_rejected_without_overwriting_its_new_fact() {
    for image in [false, true] {
        let mut f = fixture();
        let path = f.directory.path().join("project.sqlite3");
        let project = f.input.project_id.clone();
        let change = f.input.change_id.clone();
        let before = serde_json::to_value(&f.work().evidence).unwrap();
        let mut other = AuthorityRepository::open_project(&path, &project).unwrap();
        let failure = submit_observation(&mut f, image, |observed| {
            other.stop_change(
                &project,
                &change,
                "stop-during-observation".to_owned().into(),
                observed.revision,
            )?;
            Ok("basis".into())
        })
        .unwrap_err();
        if image {
            assert!(matches!(
                failure.find_source::<sdable_core::evidence::EvidenceError>(),
                Some(sdable_core::evidence::EvidenceError::EvidenceAuthorityMismatch)
            ));
        } else {
            assert!(failure.is_rejection());
        }
        assert_eq!(before, serde_json::to_value(&f.work().evidence).unwrap());
        assert_eq!(
            f.repository
                .change(&project, &change)
                .unwrap()
                .execution_state,
            sdable_core::authority::ExecutionState::Idle
        );
    }
}

#[test]
fn capture_pair_write_failure_rolls_back_and_only_explicit_retry_commits_the_pair_once() {
    let mut f = fixture();
    let path = f.directory.path().join("project.sqlite3");
    let injection = rusqlite::Connection::open(path).unwrap();
    injection.execute_batch("CREATE TRIGGER fail_capture_facts BEFORE INSERT ON work_evidence WHEN json_extract(NEW.record_json,'$.kind')='text' BEGIN SELECT RAISE(ABORT,'injected capture facts failure'); END").unwrap();
    let before = serde_json::to_value(&f.work().evidence).unwrap();
    let calls = AtomicUsize::new(0);
    let failure = submit_observation(&mut f, true, |_| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok("basis".into())
    })
    .unwrap_err();
    assert!(
        failure
            .as_error()
            .to_string()
            .contains("injected capture facts failure"),
        "{failure:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(before, serde_json::to_value(&f.work().evidence).unwrap());
    injection
        .execute_batch("DROP TRIGGER fail_capture_facts")
        .unwrap();
    let original = submit_observation(&mut f, true, |_| Ok("basis".into())).unwrap();
    let after = serde_json::to_value(&f.work().evidence).unwrap();
    assert_eq!(
        submit_observation(&mut f, true, |_| Ok("basis".into())).unwrap(),
        original
    );
    assert_eq!(after, serde_json::to_value(&f.work().evidence).unwrap());
}
