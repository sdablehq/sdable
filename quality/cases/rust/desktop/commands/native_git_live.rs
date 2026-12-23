#![cfg(test)]
use super::*;
use std::io::Write;
fn native(path: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
fn turn(
    host: &AcpHost,
    workspace: &Path,
    roots: &[PathBuf],
    id: &str,
    mode: agents::AgentPermissionMode,
    prompt: &str,
    provider: Option<&str>,
    log: &Path,
) -> AgentTurnOutput {
    let observations = Arc::new(Mutex::new(Vec::new()));
    let approval_root = roots
        .iter()
        .min_by_key(|root| root.components().count())
        .and_then(|root| root.parent())
        .unwrap_or(workspace);
    let handler =
        super::acp_permission_live_tests::handler_for(approval_root, true, observations.clone());
    let model = std::env::var("SDABLE_TEST_AGENT_MODEL").ok();
    let result = super::acp_permission_live_tests::run_bounded_turn_in_scope(
        host,
        workspace,
        provider,
        model.as_deref(),
        None,
        prompt,
        mode,
        handler,
        None,
        None,
        id,
        roots,
        std::time::Duration::from_secs(180),
    );
    let mut permission_log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .unwrap();
    serde_json::to_writer(
        &mut permission_log,
        &json!({"permissions":*observations.lock().unwrap()}),
    )
    .unwrap();
    permission_log.write_all(b"\n").unwrap();
    let output = result.expect("bounded real native Git Turn");
    assert!(!output.interrupted);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .unwrap();
    serde_json::to_writer(&mut file, &json!({"output":output.assistant_message,"providerSessionId":output.provider_session_id,"parts":output.parts})).unwrap();
    file.write_all(b"\n").unwrap();
    output
}
#[test]
#[ignore = "requires connected Codex credentials, network, built connector and a retained evidence root"]
fn codex_native_git_commit_conflict_continue_and_explicit_abort_keep_original_session() {
    let connector =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("connector"));
    let executable = PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("Codex"));
    let root = PathBuf::from(
        std::env::var_os("SDABLE_NATIVE_GIT_LIVE_ROOT")
            .expect("retained isolated native Git evidence root"),
    );
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    for (name, mode) in [
        (
            "requestApproval",
            agents::AgentPermissionMode::RequestApproval,
        ),
        ("approveForMe", agents::AgentPermissionMode::ApproveForMe),
        ("fullAccess", agents::AgentPermissionMode::FullAccess),
    ] {
        let source = root.join(name);
        std::fs::create_dir(&source).expect("fresh evidence directory per mode");
        native(&source, &["init", "-b", "main"]);
        native(&source, &["config", "user.name", "Native Git Proof"]);
        native(
            &source,
            &["config", "user.email", "native-git@example.test"],
        );
        std::fs::write(source.join("answer.txt"), "base\n").unwrap();
        native(&source, &["add", "answer.txt"]);
        native(&source, &["commit", "-m", "original basis"]);
        let git = crate::git::Git::new(crate::control_plane::process::command_executor());
        let head = native(&source, &["rev-parse", "HEAD"]);
        let workspace = git
            .session()
            .allocate_worktree_at_commit(&source, "native-git-proof", &head, None)
            .unwrap()
            .path;
        let resources = git
            .session()
            .workspace_resources(&workspace)
            .unwrap()
            .unwrap();
        let roots = resources.writable_roots();
        let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
        let mut config =
            codex_acp_launch_config(Path::new("node"), &connector, &executable, &bridge, None);
        config.current_dir = workspace.clone();
        let host = AcpHost::start(config.clone()).unwrap();
        let id = format!("native-git-{name}");
        let log = source.join("provider.ndjson");
        let first = turn(
            &host,
            &workspace,
            &roots,
            &id,
            mode,
            "In this isolated authorized worktree, write exactly agent plus a newline to answer.txt. Use native Git to stage only answer.txt and commit it with message 'native agent commit'. Then run native 'git pack-refs --all' to exercise shared packed-refs and its lock. Do not change any other file, config, branch or credential. Report actual outcomes; do not use Sdable Git tools.",
            None,
            &log,
        );
        assert_eq!(
            std::fs::read_to_string(workspace.join("answer.txt")).unwrap(),
            "agent\n"
        );
        assert_eq!(
            native(&workspace, &["log", "-1", "--format=%s"]),
            "native agent commit"
        );
        assert!(resources.common_dir.join("packed-refs").exists());
        let provider = first
            .provider_session_id
            .clone()
            .expect("original Provider Session");
        std::fs::write(source.join("answer.txt"), "target-one\n").unwrap();
        native(&source, &["add", "answer.txt"]);
        native(&source, &["commit", "-m", "target advanced"]);
        let target = native(&source, &["rev-parse", "HEAD"]);
        assert!(matches!(
            git.session()
                .synchronize_managed_worktree(&workspace, &target)
                .unwrap(),
            crate::git::ManagedWorktreeSynchronization::Precondition(precondition)
                if precondition.data.kind == crate::git::GitPreconditionKind::WorkspaceConflict
        ));
        let continued = turn(
            &host,
            &workspace,
            &roots,
            &id,
            mode,
            "The existing rebase in this same authorized worktree has a text conflict. Resolve answer.txt to exactly combined plus a newline. Stage only answer.txt and use native Git rebase --continue with a noninteractive editor. Do not abort, quit, reset or change branches. Confirm the actual operation finished.",
            Some(&provider),
            &log,
        );
        assert_eq!(
            continued.provider_session_id.as_deref(),
            Some(provider.as_str())
        );
        assert_eq!(
            git.session().read_material(&workspace).unwrap().operation,
            crate::git::GitWorktreeOperation::None
        );
        assert!(
            git.session()
                .candidate_contains_destination(
                    &workspace,
                    &target,
                    Some(&native(&workspace, &["rev-parse", "HEAD"]))
                )
                .unwrap()
        );
        let before_abort = native(&workspace, &["rev-parse", "HEAD"]);
        std::fs::write(source.join("answer.txt"), "target-two\n").unwrap();
        native(&source, &["add", "answer.txt"]);
        native(&source, &["commit", "-m", "second target advancement"]);
        let target = native(&source, &["rev-parse", "HEAD"]);
        assert!(matches!(
            git.session()
                .synchronize_managed_worktree(&workspace, &target)
                .unwrap(),
            crate::git::ManagedWorktreeSynchronization::Precondition(precondition)
                if precondition.data.kind == crate::git::GitPreconditionKind::WorkspaceConflict
        ));
        let aborted = turn(
            &host,
            &workspace,
            &roots,
            &id,
            mode,
            "For this exact current rebase, explicitly abort it with native Git rebase --abort. This specific restoration is authorized. Do not start another operation or change any other material. Report the actual HEAD and operation state.",
            Some(&provider),
            &log,
        );
        assert_eq!(
            aborted.provider_session_id.as_deref(),
            Some(provider.as_str())
        );
        assert_eq!(native(&workspace, &["rev-parse", "HEAD"]), before_abort);
        assert_eq!(
            git.session().read_material(&workspace).unwrap().operation,
            crate::git::GitWorktreeOperation::None
        );
        let original_runtime = host.servers.lock().unwrap().get(&id).unwrap().clone();
        host.stop_session_runtime(&id).unwrap();
        assert!(original_runtime.process.is_settled());
        assert!(!host.servers.lock().unwrap().contains_key(&id));
        let cold = AcpHost::start(config).unwrap();
        let model = std::env::var("SDABLE_TEST_AGENT_MODEL").unwrap_or_default();
        let history = match cold.history_read_mode(&id, &model, mode).unwrap() {
            AgentHistoryReadMode::Paginated => cold.read_native_history_page(
                &id,
                &workspace,
                &model,
                mode,
                AgentNativeHistoryRequest::latest(&provider, 50),
            ),
            AgentHistoryReadMode::FullReplay => {
                cold.read_full_history(&id, &provider, &workspace, &model, mode)
            }
            other => panic!("cannot read the original Git session with {other:?}"),
        }
        .expect("cold original history");
        let messages = match history {
            AgentHistoryReadResult::Page(page) => page.messages,
            AgentHistoryReadResult::Replay(messages) => messages,
            other => panic!("original Git session was not restored: {other:?}"),
        };
        assert!(messages.len() >= 6, "expected all three Git exchanges");
        let cold_runtime = cold.servers.lock().unwrap().get(&id).unwrap().clone();
        cold.stop_session_runtime(&id).unwrap();
        assert!(cold_runtime.process.is_settled());
        assert!(!cold.servers.lock().unwrap().contains_key(&id));
    }
}
