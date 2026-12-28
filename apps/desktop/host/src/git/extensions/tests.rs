#![cfg(test)]
use super::*;
use std::process::Command;

struct Repository(tempfile::TempDir);

impl Repository {
    fn new() -> Self {
        let repository = Self(tempfile::Builder::new().prefix("sdable-extension-").tempdir().unwrap());
        repository.git(&["init", "-b", "main"]);
        repository.git(&["config", "user.name", "Extension test"]);
        repository.git(&["config", "user.email", "extensions@example.invalid"]);
        fs::write(repository.0.path().join("selected.txt"), "selected\n").unwrap();
        fs::write(repository.0.path().join("other.bin"), "other\n").unwrap();
        repository
    }

    fn output(&self, args: &[&str]) -> Output {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(&self.0.path())
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_OPTIONAL_LOCKS", "0");
        for name in [
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_PARAMETERS",
            "GIT_DIR",
            "GIT_COMMON_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
        ] {
            command.env_remove(name);
        }
        command.output().unwrap()
    }

    fn git(&self, args: &[&str]) -> Vec<u8> {
        let output = self.output(args);
        assert!(
            output.status.success(),
            "{:?}: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    fn check(&self, args: &[&str]) -> Result<(), GitMaterialError> {
        let operation = Invocation::parse(args)?;
        check(&self.0.path(), &operation, |query| {
            let mut args = operation.overrides.clone();
            args.extend_from_slice(query);
            Ok(self.output(&args))
        }).map(|_| ())
    }

    fn executable(&self, relative: &str) {
        let path = self.0.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "#!/bin/sh\necho should-not-run > forbidden-effect\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
}

fn rejected(result: Result<(), GitMaterialError>, detail: &str) {
    match result {
        Err(GitMaterialError::UnsupportedExtension { extension, .. }) => {
            assert!(extension.contains(detail), "{extension}")
        }
        other => panic!("Expected unsupported {detail}: {other:?}"),
    }
}

#[test]
fn active_hooks_reject_before_effect_and_dormant_hooks_do_not_block() {
    let repository = Repository::new();
    repository.executable(".git/hooks/pre-commit.sample");
    fs::write(repository.0.path().join(".git/hooks/pre-commit"), "not executable").unwrap();
    repository.check(&["commit", "-m", "selected"]).unwrap();
    repository.executable(".git/hooks/pre-commit");
    let index_before = repository.output(&["ls-files", "--stage"]).stdout;
    rejected(
        repository.check(&["commit", "-m", "selected"]),
        "pre-commit",
    );
    assert_eq!(
        repository.output(&["ls-files", "--stage"]).stdout,
        index_before
    );
    assert!(!repository.0.path().join("forbidden-effect").exists());
    repository.check(&["status", "--porcelain"]).unwrap();
}

#[cfg(unix)]
#[test]
fn dormant_hook_symlink_into_mutable_source_is_not_a_stable_admission() {
    let repository = Repository::new();
    fs::write(repository.0.path().join("source-hook"), "not executable yet").unwrap();
    std::os::unix::fs::symlink(
        repository.0.path().join("source-hook"),
        repository.0.path().join(".git/hooks/pre-commit"),
    )
    .unwrap();
    rejected(
        repository.check(&["commit", "-m", "selected"]),
        "hook target outside",
    );
    assert_eq!(
        fs::read_to_string(repository.0.path().join("source-hook")).unwrap(),
        "not executable yet"
    );
}

#[test]
fn unprotected_hook_directory_is_rejected_even_before_a_hook_exists() {
    let repository = Repository::new();
    repository.git(&["config", "core.hooksPath", "project-hooks"]);
    rejected(
        repository.check(&["update-ref", "refs/heads/test", "HEAD"]),
        "core.hooksPath",
    );
    repository
        .check(&["worktree", "list", "--porcelain"])
        .unwrap();
    repository
        .check(&["symbolic-ref", "--quiet", "HEAD"])
        .unwrap();
    assert!(!repository.0.path().join("forbidden-effect").exists());
}

#[test]
fn configured_filter_rejects_mutable_attributes_even_when_current_path_is_unmatched() {
    let repository = Repository::new();
    repository.executable("filter-check");
    fs::write(
        repository.0.path().join(".gitattributes"),
        "*.txt filter=protected\n",
    )
    .unwrap();
    repository.git(&["config", "filter.protected.clean", "./filter-check"]);
    repository.git(&["config", "filter.protected.required", "true"]);
    rejected(
        repository.check(&["add", "--", "selected.txt"]),
        "filter driver protected",
    );
    rejected(
        repository.check(&["add", "--", "other.bin"]),
        "filter driver protected",
    );
    repository.git(&["config", "filter.protected.required", "false"]);
    rejected(
        repository.check(&["add", "--", "selected.txt"]),
        "filter driver protected",
    );
    assert!(!repository.0.path().join("forbidden-effect").exists());
    assert!(repository.git(&["ls-files"]).is_empty());
}

#[test]
fn effective_include_and_command_configuration_are_used_without_recursive_admission() {
    let repository = Repository::new();
    repository.git(&["add", "."]);
    repository.git(&["commit", "-m", "baseline"]);
    let include = repository.0.path().join("extension-config");
    fs::write(&include, "[commit]\n gpgSign = true\n").unwrap();
    repository.git(&["config", "include.path", include.to_str().unwrap()]);
    rejected(
        repository.check(&["-c", "user.name=Other", "commit", "-m", "selected"]),
        "signing",
    );
    repository
        .check(&["show", "-s", "--format=%s", "HEAD"])
        .unwrap();
    repository.check(&["merge", "--ff-only", "HEAD"]).unwrap();
    repository
        .check(&["commit-tree", "HEAD^{tree}", "-m", "material object"])
        .unwrap();
    rejected(
        repository.check(&["commit-tree", "-S", "HEAD^{tree}", "-m", "signed object"]),
        "signing",
    );
    repository.git(&["config", "commit.gpgSign", "false"]);
    repository.check(&["commit", "-m", "selected"]).unwrap();
    rejected(
        repository.check(&["commit", "-S", "-m", "selected"]),
        "signing",
    );
}

#[test]
fn checkout_rejects_configured_smudge_even_when_current_attributes_are_absent() {
    let repository = Repository::new();
    fs::write(repository.0.path().join(".gitattributes"), "*.txt filter=target\n").unwrap();
    repository.git(&["add", "."]);
    repository.git(&["commit", "-m", "target attributes"]);
    fs::remove_file(repository.0.path().join(".gitattributes")).unwrap();
    repository.git(&["config", "filter.target.smudge", "./must-not-run"]);
    rejected(
        repository.check(&["reset", "--hard", "HEAD"]),
        "filter driver target",
    );
    assert!(!repository.0.path().join(".gitattributes").exists());
}

#[test]
fn worktree_allocation_rejects_configured_drivers_without_consuming_dirty_source() {
    let repository = Repository::new();
    fs::write(
        repository.0.path().join(".gitattributes"),
        "*.txt filter=source-only\n",
    )
    .unwrap();
    repository.git(&["config", "filter.source-only.smudge", "./must-not-run"]);
    rejected(
        repository.check(&[
            "worktree",
            "add",
            "--orphan",
            "-b",
            "isolated",
            "/unused-fixture-destination",
        ]),
        "filter driver source-only",
    );
    fs::remove_file(repository.0.path().join(".gitattributes")).unwrap();
    repository.git(&["add", "."]);
    repository.git(&["commit", "-m", "exact clean target"]);
    fs::write(
        repository.0.path().join(".gitattributes"),
        "*.txt filter=source-only\n",
    )
    .unwrap();
    rejected(
        repository.check(&[
            "worktree",
            "add",
            "--detach",
            "/unused-fixture-destination",
            "HEAD",
        ]),
        "filter driver source-only",
    );
    assert_eq!(
        fs::read_to_string(repository.0.path().join(".gitattributes")).unwrap(),
        "*.txt filter=source-only\n"
    );
}

#[test]
fn custom_merge_driver_is_rejected_but_builtin_merge_remains_available() {
    let repository = Repository::new();
    fs::write(repository.0.path().join(".gitattributes"), "*.txt merge=custom\n").unwrap();
    repository.git(&["config", "merge.custom.driver", "./must-not-run %O %A %B"]);
    rejected(
        repository.check(&["merge-tree", "HEAD", "HEAD"]),
        "merge driver custom",
    );
    fs::write(repository.0.path().join(".gitattributes"), "*.txt merge=union\n").unwrap();
    rejected(
        repository.check(&["merge-tree", "--write-tree"]),
        "merge driver custom",
    );
    repository.git(&["config", "--unset", "merge.custom.driver"]);
    repository.check(&["merge-tree", "--write-tree"]).unwrap();
    fs::write(
        repository.0.path().join(".gitattributes"),
        "*.txt filter=dormant\n",
    )
    .unwrap();
    repository.git(&["config", "filter.dormant.clean", "./must-not-run"]);
    repository.git(&["config", "filter.dormant.process", "./must-not-run-process"]);
    rejected(
        repository.check(&["merge-tree", "--write-tree"]),
        "filter driver dormant",
    );
    repository.git(&["config", "merge.renormalize", "true"]);
    rejected(
        repository.check(&["merge-tree", "--write-tree"]),
        "filter driver dormant",
    );
}

#[test]
fn required_signature_verification_and_explicit_bypass_are_refused() {
    let repository = Repository::new();
    repository.git(&["config", "merge.verifySignatures", "true"]);
    rejected(
        repository.check(&["merge", "--ff-only", "HEAD"]),
        "signature verification",
    );
    rejected(
        repository.check(&["commit", "--no-verify", "-m", "selected"]),
        "bypassing",
    );
    rejected(
        repository.check(&["commit", "--no-gpg-sign", "-m", "selected"]),
        "bypassing",
    );
}

#[test]
fn existing_rebase_exec_remains_untouched_and_unreadable_configuration_is_not_clean() {
    let repository = Repository::new();
    let todo = repository.0.path().join(".git/rebase-merge/git-rebase-todo");
    fs::create_dir_all(todo.parent().unwrap()).unwrap();
    fs::write(&todo, "exec ./must-not-run\n").unwrap();
    rejected(
        repository.check(&["rebase", "--continue"]),
        "existing rebase plan",
    );
    assert_eq!(fs::read_to_string(&todo).unwrap(), "exec ./must-not-run\n");
    fs::write(repository.0.path().join(".git/config"), "[broken config\n").unwrap();
    assert!(matches!(
        repository.check(&["add", "."]),
        Err(GitMaterialError::ReadFailed(_))
    ));
}
