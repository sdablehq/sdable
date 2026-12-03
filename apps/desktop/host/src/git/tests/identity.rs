#![cfg(test)]
use super::*;

const MESSAGE: &str = "feat: accepted\n\nSdable-Accept: change:identity\n";

fn commit_identity(path: &Path, commit: &str) -> String {
    String::from_utf8(
        fixture_output(
            path,
            &["show", "-s", "--format=%an <%ae>|%cn <%ce>", commit],
        )
        .expect("read identity")
        .stdout,
    )
    .expect("identity text")
    .trim()
    .to_owned()
}

fn config(path: &Path, key: &str) -> String {
    String::from_utf8(
        fixture_output(path, &["config", key])
            .expect("read configuration")
            .stdout,
    )
    .expect("configuration text")
    .trim()
    .to_owned()
}

fn configure_separate_identity(path: &Path) {
    git(path, &["config", "author.name", "Author User"]);
    git(path, &["config", "author.email", "author@example.test"]);
    git(path, &["config", "committer.name", "Committer User"]);
    git(
        path,
        &["config", "committer.email", "committer@example.test"],
    );
}

#[test]
fn both_accept_commit_paths_use_separate_git_author_and_committer() {
    let folder = committed_repo();
    configure_separate_identity(folder.path());
    let base = exact_head(folder.path());
    let managed = allocate_at_head(folder.path(), "identity-both-paths");
    fs::write(managed.path.join("README.md"), "changed\n").expect("edit workspace");
    let session = test_session();

    let basis = session
        .prepare_accept_commit_effect(&managed.path, &base, MESSAGE)
        .expect("prepare worktree commit");
    let committed = session
        .apply_accept_commit_effect(&managed.path, &basis)
        .expect("apply worktree commit");
    assert_eq!(committed, basis.commit);
    assert_eq!(
        commit_identity(&managed.path, &committed),
        "Author User <author@example.test>|Committer User <committer@example.test>"
    );
    assert_eq!(
        session
            .read()
            .commit_message(&managed.path, &committed)
            .expect("worktree message"),
        MESSAGE
    );

    let tree = session
        .resolve_ref(folder.path(), "HEAD^{tree}")
        .expect("target tree");
    let integrated = session
        .commit_accept_tree(folder.path(), &tree, &base, MESSAGE)
        .expect("prepare integrated commit");
    assert_eq!(
        commit_identity(folder.path(), &integrated),
        "Author User <author@example.test>|Committer User <committer@example.test>"
    );
    assert_eq!(
        session
            .read()
            .commit_message(folder.path(), &integrated)
            .expect("integrated message"),
        MESSAGE
    );

    assert_eq!(config(folder.path(), "user.name"), "Fixture User");
    assert_eq!(config(folder.path(), "user.email"), "fixture@example.test");
}

struct IsolatedGlobalConfiguration {
    native: Arc<dyn CommandExecutor>,
}

impl CommandExecutor for IsolatedGlobalConfiguration {
    fn output(
        &self,
        mut command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        command
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        self.native.output(command, input, timeout, lease)
    }
}

fn isolated_session() -> GitSession {
    test_session().with_executor(Arc::new(IsolatedGlobalConfiguration {
        native: crate::control_plane::process::command_executor(),
    }))
}

#[test]
fn strict_identity_failure_keeps_target_until_email_is_configured() {
    let folder = committed_repo();
    git(folder.path(), &["config", "--unset", "user.email"]);
    git(folder.path(), &["config", "user.useConfigOnly", "true"]);
    let base = exact_head(folder.path());
    let managed = allocate_at_head(folder.path(), "identity-strict");
    fs::write(managed.path.join("README.md"), "changed\n").expect("edit workspace");

    let error = isolated_session()
        .prepare_accept_commit_effect(&managed.path, &base, MESSAGE)
        .expect_err("Git must reject the missing identity");
    assert!(
        error.to_string().contains("no email was given"),
        "unexpected diagnostic: {error}"
    );
    assert_eq!(exact_head(&managed.path), base);
    assert_eq!(exact_head(folder.path()), base);

    git(
        folder.path(),
        &["config", "user.email", "fixed@example.test"],
    );
    let basis = isolated_session()
        .prepare_accept_commit_effect(&managed.path, &base, MESSAGE)
        .expect("prepare after fixing identity");
    let committed = isolated_session()
        .apply_accept_commit_effect(&managed.path, &basis)
        .expect("apply after fixing identity");
    assert_eq!(
        commit_identity(&managed.path, &committed),
        "Fixture User <fixed@example.test>|Fixture User <fixed@example.test>"
    );
    assert_eq!(exact_head(&managed.path), committed);
}

#[test]
fn prepared_commit_reuses_original_identity_after_configuration_changes() {
    let folder = committed_repo();
    configure_separate_identity(folder.path());
    let base = exact_head(folder.path());
    let managed = allocate_at_head(folder.path(), "identity-recovery");
    fs::write(managed.path.join("README.md"), "changed\n").expect("edit workspace");
    let session = test_session();
    let basis = session
        .prepare_accept_commit_effect(&managed.path, &base, MESSAGE)
        .expect("prepare worktree commit");
    assert!(
        basis
            .raw
            .contains("author Author User <author@example.test> ")
    );
    assert!(
        basis
            .raw
            .contains("committer Committer User <committer@example.test> ")
    );

    git(folder.path(), &["config", "author.name", "Changed Author"]);
    git(
        folder.path(),
        &["config", "author.email", "changed@example.test"],
    );
    git(
        folder.path(),
        &["config", "committer.name", "Changed Committer"],
    );
    git(
        folder.path(),
        &[
            "config",
            "committer.email",
            "changed-committer@example.test",
        ],
    );

    let committed = session
        .apply_accept_commit_effect(&managed.path, &basis)
        .expect("apply recorded commit");
    assert_eq!(committed, basis.commit);
    assert_eq!(
        commit_identity(&managed.path, &committed),
        "Author User <author@example.test>|Committer User <committer@example.test>"
    );
    assert_eq!(
        session
            .apply_accept_commit_effect(&managed.path, &basis)
            .expect("reapply recorded commit"),
        committed
    );
    assert_eq!(exact_head(&managed.path), committed);
}
