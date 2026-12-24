#![cfg(test)]
#![cfg(unix)]
use super::*;
use sdable_core::error::ScopedError;
use std::os::unix::fs::PermissionsExt;

fn fixture(root: &Path) {
    let git = root.join("git");
    for directory in ["bin", "libexec/git-core", "share/git-core/templates", "etc"] {
        fs::create_dir_all(git.join(directory)).unwrap();
    }
    write_executable(&git.join("bin/git"), b"fixture git");
    write_executable(&git.join("libexec/git-core/git"), b"fixture git");
    for name in ["git-add", "git-commit", "git-rev-parse", "git-worktree"] {
        std::os::unix::fs::symlink("git", git.join("libexec/git-core").join(name)).unwrap();
    }
    fs::write(
        git.join("share/git-core/templates/description"),
        "fixture\n",
    )
    .unwrap();
    fs::write(git.join("etc/gitconfig"), "[core]\n").unwrap();
}

fn write_executable(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn error_text(error: ErrorInput) -> String {
    error.as_error().to_string()
}

#[test]
fn locate_resolves_the_delivered_layout() {
    let temporary = tempfile::tempdir().unwrap();
    fixture(temporary.path());
    let descriptor = GitRuntimeDescriptor::locate(temporary.path()).unwrap();
    assert_eq!(descriptor.version(), "2.56.1");
    assert_eq!(descriptor.platform(), "darwin-arm64");
    assert!(descriptor.entry().ends_with("git/bin/git"));
    assert!(descriptor.exec_path().ends_with("git/libexec/git-core"));
    assert!(
        descriptor
            .templates()
            .ends_with("git/share/git-core/templates")
    );
    assert!(descriptor.system_config().ends_with("git/etc/gitconfig"));
    assert!(descriptor.entry().starts_with(descriptor.root()));
    assert!(descriptor.entry().is_absolute());
}

#[test]
fn locate_reports_missing_entry_with_identity_and_location() {
    let temporary = tempfile::tempdir().unwrap();
    fixture(temporary.path());
    fs::remove_file(temporary.path().join("git/libexec/git-core/git-worktree")).unwrap();
    let error = GitRuntimeDescriptor::locate(temporary.path()).unwrap_err();
    let text = error_text(error.clone());
    assert!(text.contains("2.56.1"), "{text}");
    assert!(text.contains("git-worktree"), "{text}");
    let typed = error
        .find_source::<ScopedError>()
        .expect("typed runtime failure");
    assert_eq!(typed.code.get(), 90522);
}

#[test]
fn locate_rejects_a_link_outside_the_runtime() {
    let temporary = tempfile::tempdir().unwrap();
    fixture(temporary.path());
    let link = temporary.path().join("git/libexec/git-core/git-add");
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("/bin/sh", &link).unwrap();
    let text = error_text(GitRuntimeDescriptor::locate(temporary.path()).unwrap_err());
    assert!(text.contains("links outside"), "{text}");
}

#[test]
fn locate_rejects_a_non_executable_entry() {
    let temporary = tempfile::tempdir().unwrap();
    fixture(temporary.path());
    fs::set_permissions(
        temporary.path().join("git/bin/git"),
        fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    let text = error_text(GitRuntimeDescriptor::locate(temporary.path()).unwrap_err());
    assert!(text.contains("not executable"), "{text}");
}

#[test]
#[ignore = "requires SDABLE_MANAGED_GIT_APP_BUNDLE from a signed packaged application"]
fn live_signed_application_runtime_runs_git_worktrees() {
    let source = PathBuf::from(
        std::env::var_os("SDABLE_MANAGED_GIT_APP_BUNDLE")
            .expect("SDABLE_MANAGED_GIT_APP_BUNDLE must point at a signed packaged application"),
    );
    let temporary = tempfile::tempdir().unwrap();
    let installed = source.canonicalize().unwrap();
    verify_application_signature(&installed);
    let relocated = temporary.path().join("Relocated.app");
    copy_tree(&installed, &relocated).unwrap();
    verify_application_signature(&relocated);
    let mut versions = Vec::new();
    for (index, app) in [installed, relocated].into_iter().enumerate() {
        let resources = app.join("Contents").join("Resources");
        let runtime = GitRuntimeDescriptor::locate(&resources).unwrap();
        assert!(runtime.entry().starts_with(runtime.root()));
        assert!(runtime.exec_path().starts_with(runtime.root()));
        assert!(runtime.templates().starts_with(runtime.root()));
        println!(
            "application={} version={} platform={} entry={}",
            app.display(),
            runtime.version(),
            runtime.platform(),
            runtime.entry().display()
        );
        run_git_scenario(&runtime, &temporary.path().join(format!("work-{index}")));
        versions.push(runtime.version().to_string());
    }
    assert_eq!(versions, ["2.56.1", "2.56.1"]);
}

fn verify_application_signature(app: &Path) {
    let output = std::process::Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app)
        .output()
        .expect("run codesign verification");
    assert!(
        output.status.success(),
        "application signature is invalid: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    println!("codesign --verify --deep --strict {}: OK", app.display());
}

fn run_git_scenario(runtime: &GitRuntimeDescriptor, work: &Path) {
    fs::create_dir_all(work).unwrap();
    let home = work.join("home");
    fs::create_dir_all(&home).unwrap();
    let empty_path = work.join("empty-path");
    fs::create_dir_all(&empty_path).unwrap();
    let repository = work.join("repository");
    let worktree = work.join("feature");
    let version = git_ok(runtime, &home, &empty_path, &["--version"], work);
    assert!(
        version.starts_with("git version 2.56.1"),
        "unexpected version: {version}"
    );
    let exec_path = git_ok(runtime, &home, &empty_path, &["--exec-path"], work);
    assert_eq!(
        PathBuf::from(exec_path.trim()),
        runtime.exec_path(),
        "Git resolved its helpers outside the delivered runtime"
    );
    println!("git version: {}", version.trim());
    println!("git exec-path: {}", exec_path.trim());
    git_ok(
        runtime,
        &home,
        &empty_path,
        &["--no-lazy-fetch", "init", path(&repository)],
        work,
    );
    fs::write(repository.join("baseline.txt"), "baseline\n").unwrap();
    git_ok(
        runtime,
        &home,
        &empty_path,
        &["-C", path(&repository), "add", "--all"],
        work,
    );
    git_ok(
        runtime,
        &home,
        &empty_path,
        &[
            "-C",
            path(&repository),
            "-c",
            "user.name=Sdable",
            "-c",
            "user.email=sdable@example.invalid",
            "commit",
            "-m",
            "baseline",
        ],
        work,
    );
    git_ok(
        runtime,
        &home,
        &empty_path,
        &[
            "-C",
            path(&repository),
            "worktree",
            "add",
            "-b",
            "feature",
            path(&worktree),
        ],
        work,
    );
    let listed = git_ok(
        runtime,
        &home,
        &empty_path,
        &["-C", path(&repository), "worktree", "list", "--porcelain"],
        work,
    );
    let canonical_worktree = worktree.canonicalize().unwrap();
    assert!(
        listed.contains(&canonical_worktree.display().to_string()),
        "worktree list did not contain the feature worktree: {listed}"
    );
    git_ok(
        runtime,
        &home,
        &empty_path,
        &[
            "-C",
            path(&repository),
            "worktree",
            "remove",
            path(&worktree),
        ],
        work,
    );
    assert!(!worktree.exists(), "worktree removal left its directory");
    let after = git_ok(
        runtime,
        &home,
        &empty_path,
        &["-C", path(&repository), "worktree", "list", "--porcelain"],
        work,
    );
    assert!(
        !after.contains(&canonical_worktree.display().to_string()),
        "worktree list retained the removed worktree: {after}"
    );
    let top = git_ok(
        runtime,
        &home,
        &empty_path,
        &["-C", path(&repository), "rev-parse", "--show-toplevel"],
        work,
    );
    assert_eq!(
        PathBuf::from(top.trim()),
        repository.canonicalize().unwrap(),
        "resolved top-level differed from the initialized repository"
    );
    println!("init, baseline commit, worktree add/list/remove: OK");
}

fn git_ok(
    runtime: &GitRuntimeDescriptor,
    home: &Path,
    empty_path: &Path,
    args: &[&str],
    cwd: &Path,
) -> String {
    let output = std::process::Command::new(runtime.entry())
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .env("HOME", home)
        .env("PATH", empty_path)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EXEC_PATH", runtime.exec_path())
        .env("GIT_TEMPLATE_DIR", runtime.templates())
        .env("GIT_CONFIG_SYSTEM", runtime.system_config())
        .output()
        .expect("run delivered Git");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn path(value: &Path) -> &str {
    value.to_str().expect("fixture path is valid UTF-8")
}

fn copy_tree(source: &Path, destination: &Path) -> Result<(), std::io::Error> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(entry.path())?, target)?;
        } else if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
            fs::set_permissions(&target, entry.metadata()?.permissions())?;
        }
    }
    Ok(())
}
