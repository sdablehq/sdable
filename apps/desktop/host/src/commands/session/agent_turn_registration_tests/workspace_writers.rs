#![cfg(test)]
use super::*;
use sdable_core::session::{AgentSession, SessionSpace, SessionStore, TurnId};
use std::{path::Path, sync::Barrier};
struct GitRegistrationState {
    inner: RegistrationState,
    git: Arc<crate::git::Git>,
    checked: Option<Arc<Barrier>>,
    proceed: Option<Arc<Barrier>>,
}
impl AgentTurnRegistrationState for GitRegistrationState {
    fn workflow_control(
        &self,
        session: &AgentSession,
    ) -> Result<Option<sdable_core::work_round::WorkflowControl>, ErrorInput> {
        self.inner.workflow_control(session)
    }
    fn exit(&self) -> &crate::control_plane::exit::ExitCoordinator {
        self.inner.exit()
    }
    fn registry(&self) -> &Mutex<ExecutionRegistry> {
        self.inner.registry()
    }
    fn sessions(&self) -> &Arc<agent_runtime::SessionController> {
        self.inner.sessions()
    }
    fn runtime(
        &self,
        session: &AgentSession,
    ) -> Result<Option<sdable_core::change_runtime::ChangeRuntime>, ErrorInput> {
        self.inner.runtime(session)
    }
    fn require_workspace_writer(&self, workspace: &Path) -> Result<(), ErrorInput> {
        self.git
            .session()
            .ensure_workspace_writer_admission(workspace)
            .map_err(ErrorInput::source)?;
        if let (Some(checked), Some(proceed)) = (&self.checked, &self.proceed) {
            checked.wait();
            proceed.wait();
        }
        Ok(())
    }
}
pub(in crate::commands) fn register_workspace_peer(
    sessions: &Arc<agent_runtime::SessionController>,
    registry: &Arc<Mutex<ExecutionRegistry>>,
    git: &Arc<crate::git::Git>,
    project: &ProjectId,
    id: &str,
    workspace: &Path,
) -> agent_runtime::SessionTurnGuard {
    let session = {
        let mut current = sessions.lock(project).unwrap();
        let mut next = (*current).clone();
        let session = next
            .open_global_session(project, SessionSpace::Changes, "codex".into(), id.into())
            .unwrap();
        current.persist(next).unwrap();
        session
    };
    let state = GitRegistrationState {
        inner: RegistrationState {
            exit: Default::default(),
            registry: registry.clone(),
            sessions: sessions.clone(),
            runtime: None,
        },
        git: git.clone(),
        checked: None,
        proceed: None,
    };
    register_in(&state, &session, id, workspace).unwrap()
}

fn fixture() -> (tempfile::TempDir, Arc<GitRegistrationState>, AgentSession) {
    let root = tempfile::tempdir().unwrap();
    assert!(
        std::process::Command::new("git")
            .args(["init", "-b", "main"])
            .arg(root.path())
            .output()
            .unwrap()
            .status
            .success()
    );
    let project = ProjectId::from("project:ready-admission".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "original".into(),
        )
        .unwrap();
    let database = root.path().join("project.sqlite");
    SessionStore::create_project_database(&database, &project, &store).unwrap();
    let sessions = Arc::new(agent_runtime::SessionController::new());
    sessions.register(&project, database).unwrap();
    (
        root,
        Arc::new(GitRegistrationState {
            inner: RegistrationState {
                exit: Default::default(),
                registry: Default::default(),
                sessions,
                runtime: None,
            },
            git: crate::git::Git::new(crate::control_plane::process::command_executor()),
            checked: None,
            proceed: None,
        }),
        session,
    )
}
#[test]
fn runtime_workspace_write_use_refuses_new_turn_until_last_reference_releases() {
    let (root, state, session) = fixture();
    let workspace = root.path().canonicalize().unwrap();
    let resources = state
        .git
        .session()
        .workspace_resources(&workspace)
        .unwrap()
        .unwrap();
    let owner = crate::git::ReceiptOwner {
        project_id: session.project_id.clone(),
        command_id: "original-ready-request".into(),
    };
    let usage = state
        .git
        .borrow_workspace_write(&resources.common_dir, &workspace, owner)
        .unwrap();
    assert!(register_in(state.as_ref(), &session, "blocked-turn", &workspace).is_err());
    drop(usage);
    let mut turn = register_in(state.as_ref(), &session, "allowed-turn", &workspace).unwrap();
    assert_eq!(
        state
            .sessions()
            .active_turn_workspace(&session.id, &TurnId::from("allowed-turn".to_owned()))
            .unwrap(),
        workspace
    );
    turn.mark_unknown("fixture complete".into()).unwrap();
}
#[test]
fn reservation_check_registration_and_cwd_binding_share_one_lock_domain() {
    let (root, state, session) = fixture();
    let workspace = root.path().canonicalize().unwrap();
    let checked = Arc::new(Barrier::new(2));
    let proceed = Arc::new(Barrier::new(2));
    let mut state = Arc::try_unwrap(state).ok().unwrap();
    state.checked = Some(checked.clone());
    state.proceed = Some(proceed.clone());
    let state = Arc::new(state);
    let work_state = state.clone();
    let work_session = session.clone();
    let work_workspace = workspace.clone();
    let worker = std::thread::spawn(move || {
        register_in(
            work_state.as_ref(),
            &work_session,
            "barrier-turn",
            &work_workspace,
        )
        .unwrap()
    });
    checked.wait();
    assert!(
        state.registry().try_lock().is_err(),
        "A Workspace writer cannot enter between the write-use check and registration"
    );
    proceed.wait();
    let mut turn = worker.join().unwrap();
    let _same_fence = state.registry().lock().unwrap();
    assert_eq!(
        state
            .sessions()
            .active_turn_workspace(&session.id, &TurnId::from("barrier-turn".to_owned()))
            .unwrap(),
        workspace
    );
    assert!(
        state
            .sessions()
            .require_no_other_workspace_turn(
                &session.id,
                &TurnId::from("barrier-turn".to_owned()),
                &workspace
            )
            .is_ok()
    );
    turn.mark_unknown("fixture complete".into()).unwrap();
}
