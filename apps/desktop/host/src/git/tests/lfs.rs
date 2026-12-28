#![cfg(test)]
use super::*;

// Supply a private global config only to the discovery commands. Respect
// Configuration::apply on the actual invocation, just like the native executor.
struct LfsEnvironment {
    config: PathBuf,
    native: Arc<dyn CommandExecutor>,
}

impl CommandExecutor for LfsEnvironment {
    fn output(
        &self,
        mut command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        if !command
            .get_envs()
            .any(|(name, _)| name == "GIT_CONFIG_GLOBAL")
        {
            command.env("GIT_CONFIG_GLOBAL", &self.config);
        }
        command.env("GIT_CONFIG_NOSYSTEM", "1");
        self.native.output(command, input, timeout, lease)
    }
}

const FILTERS: &str = r#"[filter "lfs"]
    clean = git-lfs clean -- %f
    smudge = git-lfs smudge -- %f
    process = git-lfs filter-process
    required = true
"#;

fn session(config: &Path, contents: &str) -> GitSession {
    fs::write(config, contents).unwrap();
    test_session().with_executor(Arc::new(LfsEnvironment {
        config: config.into(),
        native: crate::control_plane::process::command_executor(),
    }))
}

#[test]
fn global_lfs_does_not_block_intake_retry_or_rebind() {
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join("global");
    let skip = FILTERS
        .replace("git-lfs smudge --", "git-lfs smudge --skip --")
        .replace("git-lfs filter-process", "git-lfs filter-process --skip");
    for settings in [FILTERS, &skip, "[filter \"lfs\"]\nrequired = true\n", ""] {
        let git = session(&config, settings);
        let repo = tempfile::tempdir().unwrap();
        let path = repo.path();
        git.initialize_for_registration(path, true).unwrap();
        let local = fs::read(path.join(".git/config")).unwrap();
        let exclude = fs::read(path.join(".git/info/exclude")).unwrap();
        fs::write(path.join(".gitattributes"), "*.bin filter=lfs -text\n").unwrap();
        git.initialize_for_registration(path, true).unwrap();
        git.initialize(path, false).unwrap();
        assert!(git.observe(path).unwrap().head.is_none());
        assert_eq!(fs::read(path.join(".git/config")).unwrap(), local);
        assert_eq!(fs::read(path.join(".git/info/exclude")).unwrap(), exclude);
        assert_eq!(fs::read_to_string(&config).unwrap(), settings);
        assert!(!path.join(".git/lfs").exists());
    }
}

#[test]
fn idle_rules_allow_worktree_and_ordinary_accept_without_host_filters() {
    let home = tempfile::tempdir().unwrap();
    let git = session(&home.path().join("global"), FILTERS);
    let repo = committed_repo();
    let path = repo.path();
    let head = exact_head(path);
    let workspace = git
        .allocate_worktree_at_commit(path, "idle-lfs", &head, None)
        .unwrap();
    fs::write(
        workspace.path.join(".gitattributes"),
        "*.bin filter=lfs -text\n",
    )
    .unwrap();
    fs::write(workspace.path.join("README.md"), "accepted\n").unwrap();
    let basis = git
        .prepare_accept_commit_effect(&workspace.path, &head, "ordinary change")
        .unwrap();
    let commit = git
        .apply_accept_commit_effect(&workspace.path, &basis)
        .unwrap();
    git.fast_forward_managed_branch(path, &workspace.branch.unwrap(), "HEAD", &head, &commit)
        .unwrap();
    assert_eq!(
        fs::read_to_string(path.join("README.md")).unwrap(),
        "accepted\n"
    );
    assert!(!path.join(".git/lfs").exists());
    assert!(!path.join(".git/hooks/post-checkout").exists());
}

#[test]
fn local_standard_filters_are_isolated_and_custom_commands_stay_rejected() {
    let repo = committed_repo();
    let path = repo.path();
    let config = path.join(".git/config");
    let original = fs::read_to_string(&config).unwrap() + FILTERS;
    fs::write(&config, &original).unwrap();
    let git = test_session();
    git.observe(path).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    fs::write(
        &config,
        original.replace(
            "git-lfs filter-process",
            "git-lfs filter-process && touch executed",
        ),
    )
    .unwrap();
    let error = git.observe(path).unwrap_err();
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::UnsupportedExtension { .. }
    ));
    assert!(!path.join("executed").exists());
}

#[test]
fn matched_file_cannot_silently_enter_git_as_raw_bytes() {
    let home = tempfile::tempdir().unwrap();
    for settings in [FILTERS, ""] {
        let git = session(&home.path().join("global"), settings);
        let repo = committed_repo();
        let path = repo.path();
        fs::write(path.join(".gitattributes"), "*.bin filter=lfs -text\n").unwrap();
        fs::write(path.join("design.bin"), b"unique local content").unwrap();
        let index = fs::read(path.join(".git/index")).unwrap();
        assert!(git.read().run_git(path, &["add", "--all"]).is_err());
        assert_eq!(fs::read(path.join(".git/index")).unwrap(), index);
        assert_eq!(
            fs::read(path.join("design.bin")).unwrap(),
            b"unique local content"
        );
        assert!(!path.join(".git/lfs").exists());
    }
}

#[test]
fn intake_does_not_clean_or_replace_an_existing_working_file() {
    let home = tempfile::tempdir().unwrap();
    let session = session(&home.path().join("global"), FILTERS);
    let repo = committed_repo();
    let path = repo.path();
    fs::write(path.join(".gitattributes"), "README.md filter=lfs -text\n").unwrap();
    fs::write(path.join("README.md"), "unsaved file\n").unwrap();
    let before = fs::read(path.join(".git/index")).unwrap();
    session.initialize_for_registration(path, false).unwrap();
    session.initialize(path, false).unwrap();
    assert_eq!(fs::read(path.join(".git/index")).unwrap(), before);
    assert_eq!(
        fs::read_to_string(path.join("README.md")).unwrap(),
        "unsaved file\n"
    );
    assert!(!path.join(".git/lfs").exists());
    fs::write(path.join(".git/index"), b"broken").unwrap();
    assert!(session.initialize(path, false).is_err());
}

#[test]
fn exact_checkout_checks_nested_attributes_before_creating_a_branch_or_advancing_head() {
    let repo = committed_repo();
    let path = repo.path();
    let base = exact_head(path);
    let branch = test_session().observe(path).unwrap().branch.unwrap();
    git(path, &["switch", "-c", "candidate"]);
    fs::create_dir(path.join("assets")).unwrap();
    fs::write(
        path.join("assets/.gitattributes"),
        "*.bin filter=lfs -text\n",
    )
    .unwrap();
    let pointer = format!(
        "version https://git-lfs.github.com/spec/v1\noid sha256:{}\nsize 3\n",
        exact_material::digest(b"abc")
    );
    fs::write(path.join("assets/test file.bin"), pointer).unwrap();
    // Construct an external commit without invoking an installed client.
    for args in [
        &["add", "assets"][..],
        &["commit", "-m", "pointer"],
        &["switch", &branch],
    ] {
        let result = Command::new("git")
            .arg("-C")
            .arg(path)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }
    let session = test_session();
    let target = session.resolve_ref(path, "candidate").unwrap();
    let before = session.observe(path).unwrap();
    let error = session
        .ensure_workspace_at_commit(path, "with-files", &target, None)
        .unwrap_err();
    assert!(
        matches!(error.root_failure(), GitMaterialError::UnsupportedExtension { extension, .. }
        if extension.contains("assets/test file.bin")),
        "{error:?}"
    );
    assert_eq!(session.observe(path).unwrap(), before);
    assert!(!workspace_path(path, "with-files").unwrap().exists());
    let error = session
        .fast_forward_managed_branch(path, "candidate", &branch, &base, &target)
        .unwrap_err();
    assert!(matches!(error, GitMaterialError::TargetWriteNotIssued(_)));
    assert_eq!(session.observe(path).unwrap(), before);
    assert!(!path.join("assets").exists());

    // Local, uncommitted rules do not change the pinned base's attributes.
    fs::write(path.join(".gitattributes"), "README.md filter=lfs\n").unwrap();
    fs::write(path.join("README.md"), "local edit\n").unwrap();
    let ordinary = session
        .ensure_workspace_at_commit(path, "ordinary", &base, None)
        .unwrap();
    assert_eq!(
        fs::read(ordinary.path.join("README.md")).unwrap(),
        b"clean\n"
    );
    assert_eq!(fs::read(path.join("README.md")).unwrap(), b"local edit\n");
}
