#![cfg(test)]
#![cfg(unix)]
use super::super::tests::{committed_repo, exact_head};
use super::*;
use sdable_core::command_execution::CommandExecutor;
use std::{
    ffi::OsString,
    os::unix::fs::PermissionsExt,
    sync::{Arc, Mutex},
};

const WRAPPER: &[u8] = b"#!/bin/sh\nunset GIT_EXEC_PATH GIT_TEMPLATE_DIR\nexec git \"$@\"\n";

struct Recorded {
    program: PathBuf,
    exec_path: Option<OsString>,
    templates: Option<OsString>,
}

struct RecordingExecutor {
    inner: Arc<dyn CommandExecutor>,
    recorded: Arc<Mutex<Vec<Recorded>>>,
}

impl CommandExecutor for RecordingExecutor {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        let environment = |name: &str| {
            command
                .get_envs()
                .find(|(key, _)| *key == name)
                .and_then(|(_, value)| value.map(|value| value.to_os_string()))
        };
        self.recorded.lock().unwrap().push(Recorded {
            program: PathBuf::from(command.get_program()),
            exec_path: environment("GIT_EXEC_PATH"),
            templates: environment("GIT_TEMPLATE_DIR"),
        });
        self.inner.output(command, input, timeout, lease)
    }
}

fn write_runtime(root: &Path) -> PathBuf {
    let git = root.join("git");
    for directory in ["bin", "libexec/git-core", "share/git-core/templates", "etc"] {
        fs::create_dir_all(git.join(directory)).unwrap();
    }
    write_executable(&git.join("bin/git"), WRAPPER);
    write_executable(&git.join("libexec/git-core/git"), WRAPPER);
    for name in ["git-add", "git-commit", "git-rev-parse", "git-worktree"] {
        std::os::unix::fs::symlink("git", git.join("libexec/git-core").join(name)).unwrap();
    }
    fs::write(
        git.join("share/git-core/templates/description"),
        "fixture\n",
    )
    .unwrap();
    fs::write(git.join("etc/gitconfig"), "[core]\n").unwrap();
    git.canonicalize().unwrap()
}

fn write_executable(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn application(resource_root: &Path) -> (Arc<Git>, Arc<Mutex<Vec<Recorded>>>) {
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let executor = Arc::new(RecordingExecutor {
        inner: crate::control_plane::process::command_executor(),
        recorded: recorded.clone(),
    });
    (
        Git::application(executor, resource_root.to_path_buf()),
        recorded,
    )
}

#[test]
fn every_host_command_starts_from_the_delivered_entry_and_companion_paths() {
    let repository = committed_repo();
    let runtime = tempfile::tempdir().unwrap();
    let root = write_runtime(runtime.path());
    let expected = exact_head(repository.path());
    let (git, recorded) = application(runtime.path());

    let resolved = git
        .session()
        .resolve_ref(repository.path(), "HEAD")
        .unwrap();
    assert_eq!(resolved, expected);

    let entry = root.join("bin/git");
    let exec_path = root.join("libexec/git-core");
    let templates = root.join("share/git-core/templates");
    let recorded = recorded.lock().unwrap();
    assert!(!recorded.is_empty(), "Git inspection must run commands");
    for command in recorded.iter() {
        assert_eq!(command.program, entry, "Host started outside the delivery");
        assert_eq!(command.exec_path.as_deref(), Some(exec_path.as_os_str()));
        assert_eq!(command.templates.as_deref(), Some(templates.as_os_str()));
    }
}

#[test]
fn unavailable_delivery_reports_its_reason_and_retries_after_repair() {
    let repository = committed_repo();
    let expected = exact_head(repository.path());
    let runtime = tempfile::tempdir().unwrap();
    let root = write_runtime(runtime.path());
    let (git, recorded) = application(runtime.path());
    let session = git.session();

    fs::remove_file(root.join("bin/git")).unwrap();
    let error = session
        .resolve_ref(repository.path(), "HEAD")
        .expect_err("an unavailable delivery cannot execute Git");
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::RuntimeUnavailable(_)
    ));
    let text = error.to_string();
    assert!(text.contains("2.56.1"), "{text}");
    assert!(
        text.contains(&root.join("bin/git").display().to_string()),
        "{text}"
    );
    assert!(
        recorded.lock().unwrap().is_empty(),
        "no process may start without the managed entry"
    );

    write_executable(&root.join("bin/git"), WRAPPER);
    assert_eq!(
        session.resolve_ref(repository.path(), "HEAD").unwrap(),
        expected
    );
}

#[test]
fn an_unstartable_delivery_reports_its_entry_instead_of_falling_back() {
    let repository = committed_repo();
    let runtime = tempfile::tempdir().unwrap();
    let root = write_runtime(runtime.path());
    let entry = root.join("bin/git");
    let (git, recorded) = application(runtime.path());

    write_executable(&entry, b"not a runnable program");
    let error = git
        .session()
        .resolve_ref(repository.path(), "HEAD")
        .expect_err("a corrupt delivery must not execute system Git");
    let text = error.to_string();
    assert!(text.contains(&entry.display().to_string()), "{text}");
    let recorded = recorded.lock().unwrap();
    assert_eq!(recorded.len(), 1, "only the delivered entry may be started");
    assert_eq!(recorded[0].program, entry);
}

#[test]
fn partial_clone_reads_do_not_fetch_and_recover_after_explicit_backfill() {
    exercise_partial_clone(Path::new("git"), &test_session());
}

fn exercise_partial_clone(git: &Path, session: &GitSession) {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path();
    let remote = root.join("remote.git");
    let remote_text = remote.to_string_lossy().into_owned();
    git_ok(git, root, &["init", "--bare", "--quiet", &remote_text]);
    git_ok(git, &remote, &["config", "uploadpack.allowFilter", "true"]);
    let seed = root.join("seed");
    let seed_text = seed.to_string_lossy().into_owned();
    git_ok(git, root, &["clone", "--quiet", &remote_text, &seed_text]);
    git_ok(git, &seed, &["config", "user.name", "Partial Test"]);
    git_ok(
        git,
        &seed,
        &["config", "user.email", "partial@example.test"],
    );
    fs::create_dir_all(seed.join("materials")).unwrap();
    fs::write(seed.join("materials/spec.md"), "confirmed\n").unwrap();
    git_ok(git, &seed, &["add", "materials"]);
    git_ok(git, &seed, &["commit", "--quiet", "-m", "materials"]);
    git_ok(git, &seed, &["push", "--quiet", "origin", "HEAD:main"]);

    let partial = root.join("partial");
    let partial_text = partial.to_string_lossy().into_owned();
    git_ok(
        git,
        root,
        &[
            "clone",
            "--quiet",
            "--filter=blob:none",
            "--no-checkout",
            &format!("file://{remote_text}"),
            &partial_text,
        ],
    );
    let head = git_text(git, &partial, &["rev-parse", "HEAD"]);
    let object = git_text(git, &partial, &["rev-parse", "HEAD:materials/spec.md"]);

    let trip = root.join("transport-calls");
    let upload_pack = root.join("git-upload-pack-witness");
    let real = PathBuf::from(git_text(git, &partial, &["--exec-path"])).join("git-upload-pack");
    fs::write(
        &upload_pack,
        format!(
            "#!/bin/sh\necho \"$@\" >> {}\nexec {} \"$@\"\n",
            trip.display(),
            real.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&upload_pack, fs::Permissions::from_mode(0o755)).unwrap();
    git_ok(
        git,
        &partial,
        &[
            "config",
            "remote.origin.uploadpack",
            upload_pack.to_string_lossy().as_ref(),
        ],
    );
    let objects_before = objects(&partial);

    let error = session
        .read_commit_files(&partial, &head, Path::new("materials"))
        .expect_err("a missing blob cannot be read from the local store");
    assert!(error.to_string().contains(&object), "{error}");
    assert!(
        !trip.exists(),
        "reading committed material transferred objects"
    );
    assert_eq!(objects(&partial), objects_before, "object store changed");

    git_ok(
        git,
        &partial,
        &[
            "fetch",
            "--quiet",
            "--refetch",
            "--filter=blob:limit=1m",
            "origin",
        ],
    );
    assert!(trip.exists(), "explicit backfill must use the remote");
    assert_eq!(
        session
            .read_commit_files(&partial, &head, Path::new("materials"))
            .expect("repaired local store"),
        std::collections::BTreeMap::from([(
            PathBuf::from("materials/spec.md"),
            b"confirmed\n".to_vec()
        )])
    );
}

#[test]
#[ignore = "requires SDABLE_MANAGED_GIT_RUNTIME pointing at a staged application resource root"]
fn live_delivered_runtime_registers_and_interoperates_with_external_git() {
    let resources = PathBuf::from(
        std::env::var_os("SDABLE_MANAGED_GIT_RUNTIME")
            .expect("SDABLE_MANAGED_GIT_RUNTIME must point at the staged resources"),
    );
    let external = PathBuf::from(
        std::env::var_os("SDABLE_EXTERNAL_GIT").unwrap_or_else(|| "/usr/bin/git".into()),
    );
    println!("delivered runtime root: {}", resources.display());
    println!(
        "external Git: {}",
        String::from_utf8(
            Command::new(&external)
                .arg("--version")
                .output()
                .expect("external Git")
                .stdout
        )
        .unwrap()
        .trim()
    );
    let git = Git::application(crate::control_plane::process::command_executor(), resources);
    let session = git.session();
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    fs::create_dir(&source).unwrap();
    let management = root.path().join("management");

    let project = crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(
        &session, &source, &management, true, true,
    )
    .unwrap();
    assert!(source.join(".git").is_dir());
    let reopened = crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(
        &session, &source, &management, true, false,
    )
    .unwrap();
    assert_eq!(project.id, reopened.id);
    assert_eq!(project.source_path, reopened.source_path);

    git_ok(&external, &source, &["config", "user.name", "Live User"]);
    git_ok(
        &external,
        &source,
        &["config", "user.email", "live@example.test"],
    );
    fs::write(source.join("README.md"), "baseline\n").unwrap();
    git_ok(&external, &source, &["add", "README.md"]);
    git_ok(&external, &source, &["commit", "-m", "baseline"]);
    let base = git_text(&external, &source, &["rev-parse", "HEAD"]);

    let id = "live-external-interop";
    let managed = session
        .allocate_worktree_at_commit(&source, id, &base, None)
        .unwrap();
    fs::write(managed.path.join("external.txt"), "external\n").unwrap();
    git_ok(&external, &managed.path, &["add", "external.txt"]);
    git_ok(
        &external,
        &managed.path,
        &[
            "-c",
            "user.name=External Git",
            "-c",
            "user.email=external@example.test",
            "commit",
            "-m",
            "external change",
        ],
    );
    let external_head = git_text(&external, &managed.path, &["rev-parse", "HEAD"]);
    let reference = format!("refs/heads/{}", workspace_branch(id).unwrap());
    assert_eq!(
        session.resolve_ref(&source, &reference).unwrap(),
        external_head
    );

    let message = "feat(live): accept\n\nSdable-Accept: change:live\n";
    let basis = session
        .prepare_accept_commit_effect(&managed.path, &base, message)
        .unwrap();
    let accepted = session
        .apply_accept_commit_effect(&managed.path, &basis)
        .unwrap();
    assert_eq!(session.resolve_ref(&source, &reference).unwrap(), accepted);
    session
        .remove_temporary_workspace(&source, id, &accepted)
        .unwrap();
    assert!(!managed.path.exists());
    assert!(session.resolve_ref(&source, &reference).is_err());
    let listed = git_text(&external, &source, &["worktree", "list", "--porcelain"]);
    assert!(!listed.contains(&managed.path.display().to_string()));
    exercise_partial_clone(&external, &session);
    println!("registration, external worktree commit, accept and cleanup: OK");
    println!("partial clone read, zero transport and explicit backfill: OK");
}

fn git_ok(git: &Path, directory: &Path, args: &[&str]) {
    let output = Command::new(git)
        .arg("-C")
        .arg(directory)
        .args(args)
        .output()
        .expect("fixture Git");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn git_text(git: &Path, directory: &Path, args: &[&str]) -> String {
    let output = Command::new(git)
        .arg("-C")
        .arg(directory)
        .args(args)
        .output()
        .expect("fixture Git");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn objects(repository: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    fn collect(
        directory: &Path,
        root: &Path,
        files: &mut std::collections::BTreeMap<PathBuf, Vec<u8>>,
    ) {
        for entry in fs::read_dir(directory).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                collect(&path, root, files);
            } else {
                files.insert(
                    path.strip_prefix(root).unwrap().to_path_buf(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let root = repository.join(".git/objects");
    let mut files = std::collections::BTreeMap::new();
    collect(&root, &root, &mut files);
    files
}
