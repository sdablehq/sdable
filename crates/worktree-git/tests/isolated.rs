#![cfg(test)]
#![cfg(unix)]

use std::{
    cell::Cell,
    fs, io,
    os::unix::fs::{MetadataExt, symlink},
    path::Path,
    process::Command,
};
use worktree_git::{Baseline, Basis, Cleanup, Error, Git, Receipt, Target, registrations};

#[derive(Default)]
struct LocalGit {
    interrupt_ref: Cell<bool>,
    interrupt_add: Cell<bool>,
    unavailable_source: Option<std::path::PathBuf>,
    deletions: Cell<usize>,
}

impl Git for LocalGit {
    type Error = io::Error;
    fn check_checkout(&self, source: &Path, _: &str) -> io::Result<()> {
        if self.unavailable_source.as_deref() == Some(source) {
            return Err(io::Error::other("object missing only in source storage"));
        }
        Ok(())
    }
    fn run(&self, cwd: &Path, args: &[&str]) -> io::Result<Vec<u8>> {
        if args.starts_with(&["update-ref", "--no-deref", "-d"])
            && self.interrupt_ref.replace(false)
        {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "stopped before removing branch",
            ));
        }
        let out = Command::new("git")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.test",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .arg("-C")
            .arg(cwd)
            .args(args)
            .output()?;
        if !out.status.success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ));
        }
        if args.starts_with(&["worktree", "add"]) && self.interrupt_add.replace(false) {
            return Err(io::Error::other("checkout hook failed after registration"));
        }
        Ok(out.stdout)
    }
}

impl Cleanup for LocalGit {
    fn remove_contents(&self, path: &Path, metadata: &fs::Metadata) -> io::Result<()> {
        self.deletions.set(self.deletions.get() + 1);
        worktree_git::remove_contents(path, metadata.dev(), metadata.ino(), &mut io::sink())
    }
}

fn repository(git: &LocalGit) -> (tempfile::TempDir, String) {
    let repo = tempfile::tempdir().unwrap();
    let source = repo.path();
    git.run(source, &["init", "-b", "main"]).unwrap();
    fs::write(source.join("file"), "baseline").unwrap();
    git.run(source, &["add", "file"]).unwrap();
    git.run(source, &["commit", "-m", "initial"]).unwrap();
    let oid = String::from_utf8(git.run(source, &["rev-parse", "HEAD"]).unwrap()).unwrap();
    (repo, oid.trim().into())
}

fn target(git: &LocalGit, source: &Path, id: &str) -> Target {
    Target::bind(
        git,
        source,
        Path::new("scratch/versions"),
        id,
        &format!("versions/{id}"),
    )
    .unwrap()
}

#[test]
fn isolated_edits_survive_retry_and_peer_cleanup_after_restart() {
    let git = LocalGit::default();
    let (repo, oid) = repository(&git);
    let source = repo.path();
    fs::write(source.join("file"), "staged").unwrap();
    git.run(source, &["add", "file"]).unwrap();
    fs::write(source.join("file"), "source").unwrap();
    fs::write(source.join("private"), "external").unwrap();
    let index = fs::read(source.join(".git/index")).unwrap();
    let base = Baseline::Commit(&oid);
    let a = target(&git, source, "a");
    let b = target(&git, source, "b");
    let first = a.ensure(&git, base).unwrap();
    let second = b.ensure(&git, base).unwrap();
    let receipt = a.receipt(&git, &first).unwrap();
    let saved = serde_json::to_vec(&receipt).unwrap();
    a.reopen(&git, &oid, &receipt).unwrap();
    for (checkout, contents) in [(&first, "A"), (&second, "B")] {
        assert_eq!(
            fs::read_to_string(checkout.path.join("file")).unwrap(),
            "baseline"
        );
        assert!(!checkout.path.join("private").exists());
        fs::write(checkout.path.join("file"), contents).unwrap();
    }
    let again = a.ensure(&git, base).unwrap();
    assert!(again.dirty);
    assert_eq!(first.git_dir, again.git_dir);
    assert_eq!(registrations(&git, source).unwrap().len(), 3);
    assert_eq!(fs::read_to_string(first.path.join("file")).unwrap(), "A");
    assert!(b.release(&git, Basis::Pinned(&receipt), || Ok(())).is_err());
    symlink(source.join("private"), first.path.join("link")).unwrap();
    git.interrupt_ref.set(true);
    let result = a.release(&git, Basis::Pinned(&receipt), || Ok(()));
    assert!(
        matches!(result,Err(Error::Command(ref e)) if e.kind()==io::ErrorKind::Interrupted),
        "{result:?}"
    );
    assert!(!first.path.exists());
    assert_eq!(git.deletions.get(), 1);
    assert!(a.verify_removed(&git).is_err());
    let restarted = LocalGit::default();
    let restored: Receipt = serde_json::from_slice(&saved).unwrap();
    let a = target(&restarted, source, "a");
    for _ in 0..2 {
        a.release(&restarted, Basis::Pinned(&restored), || Ok(()))
            .unwrap();
        a.verify_removed(&restarted).unwrap();
    }
    assert_eq!(restarted.deletions.get(), 0);
    assert_eq!(registrations(&restarted, source).unwrap().len(), 2);
    assert!(b.verify(&restarted, base).unwrap().dirty);
    assert_eq!(fs::read_to_string(second.path.join("file")).unwrap(), "B");
    assert_eq!(fs::read_to_string(source.join("file")).unwrap(), "source");
    assert_eq!(
        fs::read_to_string(source.join("private")).unwrap(),
        "external"
    );
    assert_eq!(fs::read(source.join(".git/index")).unwrap(), index);
}

#[test]
fn busy_unknown_locked_and_replaced_targets_are_retained() {
    let git = LocalGit::default();
    let (repo, oid) = repository(&git);
    let a = target(&git, repo.path(), "a");
    let checkout = a.ensure(&git, Baseline::Commit(&oid)).unwrap();
    let receipt = a.receipt(&git, &checkout).unwrap();
    let basis = Basis::Pinned(&receipt);
    assert!(
        a.release(&git, basis, || Err(io::Error::other("active reader")))
            .is_err()
    );
    fs::write(a.path().join("unknown"), "user").unwrap();
    assert!(
        a.release(&git, basis, || {
            if a.path().join("unknown").exists() {
                return Err(io::Error::other("unapproved content"));
            }
            Ok(())
        })
        .is_err()
    );
    assert_eq!(
        fs::read_to_string(a.path().join("unknown")).unwrap(),
        "user"
    );
    let lock = checkout.git_dir.join("locked");
    fs::write(&lock, "busy").unwrap();
    assert!(a.release(&git, basis, || Ok(())).is_err());
    fs::remove_file(lock).unwrap();
    let original = repo.path().join("original");
    fs::rename(a.path(), &original).unwrap();
    fs::create_dir(a.path()).unwrap();
    fs::copy(original.join(".git"), a.path().join(".git")).unwrap();
    fs::write(a.path().join("keep"), "replacement").unwrap();
    assert!(a.release(&git, basis, || Ok(())).is_err());
    assert_eq!(git.deletions.get(), 0);
    assert!(a.reopen(&git, &oid, &receipt).is_err());
    assert_eq!(
        fs::read_to_string(a.path().join("keep")).unwrap(),
        "replacement"
    );
    assert_eq!(
        fs::read_to_string(original.join("unknown")).unwrap(),
        "user"
    );
}

#[test]
fn invalid_baselines_and_moved_head_never_reset_material() {
    let git = LocalGit::default();
    let (repo, oid) = repository(&git);
    let a = target(&git, repo.path(), "a");
    for invalid in ["HEAD", &oid[..9], &"a".repeat(40)] {
        assert!(a.ensure(&git, Baseline::Commit(invalid)).is_err());
        assert!(!a.path().exists());
    }
    let checkout = a.create(&git, Baseline::Commit(&oid)).unwrap();
    let receipt = a.receipt(&git, &checkout).unwrap();
    git.run(a.path(), &["commit", "--allow-empty", "-m", "advance"])
        .unwrap();
    assert!(a.ensure(&git, Baseline::Commit(&oid)).is_err());
    assert!(a.release(&git, Basis::Pinned(&receipt), || Ok(())).is_err());
    assert!(a.path().join("file").exists());
}

#[test]
fn unsafe_roots_and_conflicting_registrations_do_not_allocate() {
    let git = LocalGit::default();
    let (repo, oid) = repository(&git);
    let outside = tempfile::tempdir().unwrap();
    let source = repo.path();
    for (root, id) in [
        ("../outside", "a"),
        (".git", "a"),
        ("ok", "../a"),
        ("ok", "a/b"),
        ("ok", ".git"),
    ] {
        assert!(Target::bind(&git, source, Path::new(root), id, "versions/a").is_err());
    }
    let a = target(&git, source, "a");
    symlink(outside.path(), source.join("scratch")).unwrap();
    assert!(a.ensure(&git, Baseline::Commit(&oid)).is_err());
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    fs::remove_file(source.join("scratch")).unwrap();
    let peer = Target::bind(&git, source, Path::new("other"), "x", "versions/a").unwrap();
    peer.ensure(&git, Baseline::Commit(&oid)).unwrap();
    assert!(a.ensure(&git, Baseline::Commit(&oid)).is_err());
    assert!(peer.path().join("file").exists());
}

#[test]
fn unborn_requires_the_requested_source_branch() {
    let git = LocalGit::default();
    let repo = tempfile::tempdir().unwrap();
    git.run(repo.path(), &["init", "-b", "main"]).unwrap();
    let a = target(&git, repo.path(), "a");
    assert!(a.create(&git, Baseline::Unborn("wrong")).is_err());
    let checkout = a.create(&git, Baseline::Unborn("main")).unwrap();
    assert_eq!(checkout.head, None);
    let receipt = a.receipt(&git, &checkout).unwrap();
    a.release(&git, Basis::Pinned(&receipt), || Ok(())).unwrap();
}

#[test]
fn missing_directory_recovery_never_prunes_a_second_registration() {
    let git = LocalGit::default();
    let (repo, oid) = repository(&git);
    let a = target(&git, repo.path(), "a");
    let b = target(&git, repo.path(), "b");
    let base = Baseline::Commit(&oid);
    let first = a.ensure(&git, base).unwrap();
    let peer = b.ensure(&git, base).unwrap();
    let peer_receipt = b.receipt(&git, &peer).unwrap();
    fs::remove_dir_all(&first.path).unwrap();
    fs::remove_dir_all(&peer.path).unwrap();
    let restored = a.ensure(&git, base).unwrap();
    assert_eq!(
        fs::read_to_string(restored.path.join("file")).unwrap(),
        "baseline"
    );
    assert!(peer.git_dir.join("HEAD").is_file());
    assert_eq!(registrations(&git, repo.path()).unwrap().len(), 3);
    b.release(&git, Basis::Pinned(&peer_receipt), || Ok(()))
        .unwrap();
    assert_eq!(git.deletions.get(), 0);
    assert_eq!(a.verify(&git, base).unwrap(), restored);
}

#[test]
fn copied_registration_and_pending_operation_block_release() {
    let git = LocalGit::default();
    let (repo, oid) = repository(&git);
    let a = target(&git, repo.path(), "a");
    let checkout = a.ensure(&git, Baseline::Commit(&oid)).unwrap();
    let receipt = a.receipt(&git, &checkout).unwrap();
    let marker = checkout.git_dir.join("MERGE_HEAD");
    fs::write(&marker, format!("{oid}\n")).unwrap();
    assert!(matches!(
        a.release(&git, Basis::Pinned(&receipt), || Ok(())),
        Err(Error::WorkspaceOperationInProgress(
            worktree_git::GitWorktreeOperation::Merge
        ))
    ));
    fs::remove_file(marker).unwrap();
    let saved = repo.path().join("original-registration");
    fs::rename(&checkout.git_dir, &saved).unwrap();
    fs::create_dir(&checkout.git_dir).unwrap();
    for name in ["gitdir", "commondir", "HEAD", "index"] {
        fs::copy(saved.join(name), checkout.git_dir.join(name)).unwrap();
    }
    assert!(a.release(&git, Basis::Pinned(&receipt), || Ok(())).is_err());
    assert_eq!(git.deletions.get(), 0);
    assert!(checkout.path.join("file").exists());
}

#[test]
fn same_leaf_different_generations_do_not_share_an_initialization_record() {
    let git = LocalGit::default();
    let (repo, oid) = repository(&git);
    let base = Baseline::Commit(&oid);
    let bind = |generation: &str| {
        Target::bind(
            &git,
            repo.path(),
            &Path::new("definition").join(generation),
            "workspace",
            &format!("definition/{generation}"),
        )
        .unwrap()
    };
    let failed = bind("a");
    let peer = bind("b");
    git.interrupt_add.set(true);
    assert!(matches!(failed.ensure(&git, base), Err(Error::Command(_))));
    assert!(failed.verify(&git, base).is_err());
    peer.ensure(&git, base).unwrap();
    peer.release(&git, Basis::Exact(Some(&oid)), || Ok(()))
        .unwrap();
    assert!(failed.ensure(&git, base).is_err());
    failed
        .release(&git, Basis::Exact(Some(&oid)), || Ok(()))
        .unwrap();
    failed.ensure(&git, base).unwrap();
}

#[test]
fn reuse_checks_material_in_the_registered_worktree() {
    let mut git = LocalGit::default();
    let (repo, oid) = repository(&git);
    let base = Baseline::Commit(&oid);
    let t = target(&git, repo.path(), "independent-store");
    let first = t.ensure(&git, base).unwrap();
    git.unavailable_source = Some(repo.path().canonicalize().unwrap());
    assert_eq!(t.ensure(&git, base).unwrap(), first);
    git.unavailable_source = Some(first.path);
    assert!(matches!(t.ensure(&git, base), Err(Error::Command(_))));
}
