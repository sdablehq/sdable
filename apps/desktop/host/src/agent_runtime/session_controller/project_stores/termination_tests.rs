#![cfg(test)]
#![cfg(unix)]
use super::*;
use sdable_core::session::{AgentTurn, AgentTurnOutcome, AgentTurnPhase, AgentTurnStatus, TurnId};
use std::{
    fs,
    io::Write,
    os::unix::process::ExitStatusExt,
    process::{Command, Output},
};

const ENTRY: &str = "agent_runtime::session_controller::project_stores::termination_tests::termination_process_entry";
const ROOT: &str = "SDABLE_TERMINATION_FIXTURE_ROOT";
const ROLE: &str = "SDABLE_TERMINATION_FIXTURE_ROLE";
const SOURCE: &str = "SDABLE_TERMINATION_FIXTURE_SOURCE";
const PROJECT: &str = "abort-recovery-fixture";
const TURN: &str = "turn:abort-recovery";
const MARKER: &[u8] = b"one accepted side effect\n";

struct DropWitness(PathBuf);
impl Drop for DropWitness {
    fn drop(&mut self) {
        fs::write(&self.0, b"normal Drop ran").unwrap();
    }
}

fn child(root: &Path, role: &str, source: &str) -> Output {
    Command::new(std::env::current_exe().unwrap())
        .current_dir(root)
        .args([
            "--ignored",
            "--exact",
            ENTRY,
            "--test-threads=1",
            "--nocapture",
        ])
        .env(ROOT, root)
        .env(ROLE, role)
        .env(SOURCE, source)
        .output()
        .unwrap()
}

fn read_turn(path: &Path) -> AgentTurn {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn abort_recovery_uses_original_durable_turn_without_drop_logs_or_business_replay() {
    for source in ["active", "committed"] {
        let root = tempfile::tempdir().unwrap();
        let killed = child(root.path(), "abort", source);
        assert_eq!(
            killed.status.signal(),
            Some(libc::SIGABRT),
            "{} {}",
            String::from_utf8_lossy(&killed.stdout),
            String::from_utf8_lossy(&killed.stderr)
        );
        assert!(
            !root.path().join("drop-witness").exists(),
            "abort cannot run Drop"
        );
        assert!(!root.path().join("panic.log").exists());
        let original = read_turn(&root.path().join("original.json"));
        let project = ProjectId::from(PROJECT.to_owned());
        let database = root.path().join("project.sqlite3");
        assert_eq!(
            SessionStore::read_project_snapshot(&database, &project)
                .unwrap()
                .turn(&original.id),
            Some(original.clone()),
            "no guard Drop or post-abort settlement may change the source"
        );
        if source == "active" {
            assert_eq!(original.status, AgentTurnStatus::Running);
            assert_eq!(original.phase, AgentTurnPhase::Dispatched);
            assert!(original.outcome.is_none());
        } else {
            assert_eq!(original.outcome, Some(AgentTurnOutcome::Completed));
            assert_eq!(
                original.provider_turn_id.as_deref(),
                Some("provider:committed")
            );
        }
        let mut recovered = Vec::new();
        for pass in ["recover-1", "recover-2"] {
            let reopened = child(root.path(), pass, source);
            assert!(
                reopened.status.success(),
                "{} {}",
                String::from_utf8_lossy(&reopened.stdout),
                String::from_utf8_lossy(&reopened.stderr)
            );
            assert_eq!(fs::read(root.path().join("side-effect")).unwrap(), MARKER);
            assert!(!root.path().join("drop-witness").exists());
            assert!(!root.path().join("panic.log").exists());
            recovered.push(read_turn(&root.path().join(format!("{pass}.json"))));
        }
        assert_eq!(
            recovered[0], recovered[1],
            "repeat startup must not revise recovered facts"
        );
        let final_store = SessionStore::read_project_snapshot(&database, &project).unwrap();
        assert_eq!(final_store.turn(&original.id), Some(recovered[0].clone()));
        assert_eq!(final_store.turns_for_session(&original.session_id).len(), 1);
        println!(
            "AX-03/AX-04 helper-process evidence: {}",
            serde_json::json!({
                "source": source, "terminationSignal": killed.status.signal(),
                "dropRan": false, "diagnosticProvided": false, "sideEffectCount": 1,
                "original": original, "firstRecovery": recovered[0], "repeatRecovery": recovered[1],
                "resourceScope": "these test helper processes only; no native App or Provider restart"
            })
        );
    }
}

#[test]
#[ignore = "Only launched by the parent termination fixture with a private temporary directory"]
fn termination_process_entry() {
    let root = PathBuf::from(std::env::var_os(ROOT).expect("parent fixture root"));
    let role = std::env::var(ROLE).expect("parent fixture role");
    let source = std::env::var(SOURCE).expect("parent fixture source");
    assert!(matches!(source.as_str(), "active" | "committed"));
    let project = ProjectId::from(PROJECT.to_owned());
    let path = root.join("project.sqlite3");
    let turn_id = TurnId::from(TURN.to_owned());
    let controller = Arc::new(SessionController::new());
    if role == "abort" {
        let _drop_witness = DropWitness(root.join("drop-witness"));
        let mut initial = SessionStore::default();
        let session = initial
            .open_global_session(
                &project,
                sdable_core::session::SessionSpace::Changes,
                "codex".into(),
                "open:abort-fixture".into(),
            )
            .unwrap()
            .id;
        SessionStore::create_project_database(&path, &project, &initial).unwrap();
        controller.register(&project, path.clone()).unwrap();
        let (cancel, _) = mpsc::channel();
        let guard = controller
            .register_turn(
                "stream:abort-fixture".into(),
                project.clone(),
                session.clone(),
                "model".into(),
                None,
                None,
                None,
                turn_id.clone(),
                "original-fingerprint".into(),
                "assistant:original".into(),
                cancel,
            )
            .unwrap();
        guard.mark_running().unwrap();
        controller
            .mark_session_turn_dispatched(session.as_str())
            .unwrap();
        let mut marker = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(root.join("side-effect"))
            .unwrap();
        marker.write_all(MARKER).unwrap();
        marker.sync_all().unwrap();
        if source == "committed" {
            controller
                .mutate_durable_turn(&project, |store| {
                    store
                        .finish_turn(
                            &turn_id,
                            AgentTurnStatus::Completed,
                            Some("provider:committed".into()),
                            None,
                            now_ms(),
                        )
                        .map(|_| ())
                })
                .unwrap();
        }
        let original = controller
            .snapshot(&project)
            .unwrap()
            .turn(&turn_id)
            .unwrap();
        fs::write(
            root.join("original.json"),
            serde_json::to_vec(&original).unwrap(),
        )
        .unwrap();
        assert_eq!(controller.active_turn_count(), 1);
        std::process::abort();
    }
    assert!(matches!(role.as_str(), "recover-1" | "recover-2"));
    assert!(!root.join("panic.log").exists());
    controller.register(&project, path.clone()).unwrap();
    let store = controller.snapshot(&project).unwrap();
    let recovered = store.turn(&turn_id).unwrap();
    let original = read_turn(&root.join("original.json"));
    assert_eq!(recovered.id, original.id);
    assert_eq!(recovered.session_id, original.session_id);
    assert_eq!(recovered.event_id, original.event_id);
    assert_eq!(recovered.input_fingerprint, original.input_fingerprint);
    if source == "active" {
        assert_eq!(recovered.status, AgentTurnStatus::Interrupted);
        assert_eq!(recovered.outcome, Some(AgentTurnOutcome::Unknown));
    } else {
        assert_eq!(
            recovered, original,
            "committed identity and complete result survive abort"
        );
    }
    assert_eq!(controller.active_turn_count(), 0);
    assert_eq!(store.turns_for_session(&recovered.session_id).len(), 1);
    assert_eq!(fs::read(root.join("side-effect")).unwrap(), MARKER);
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .turn(&turn_id),
        Some(recovered.clone())
    );
    fs::write(
        root.join(format!("{role}.json")),
        serde_json::to_vec(&recovered).unwrap(),
    )
    .unwrap();
}
