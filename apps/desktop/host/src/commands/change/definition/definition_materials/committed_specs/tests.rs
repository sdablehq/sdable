#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use crate::git::{GitMaterialError, UNBORN_HEAD};
use std::fs;
use std::process::Command;

fn command(source: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new("git")
        .arg("-C")
        .arg(source)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn commit(source: &Path) -> String {
    command(source, &["add", "."]);
    command(source, &["commit", "-qm", "material"]);
    String::from_utf8(command(source, &["rev-parse", "HEAD"]))
        .unwrap()
        .trim()
        .into()
}

fn write(source: &Path, path: &str, bytes: impl AsRef<[u8]>) {
    let path = source.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn repository() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    command(root.path(), &["init", "-q"]);
    command(root.path(), &["config", "user.name", "Prepared Spec Test"]);
    command(
        root.path(),
        &["config", "user.email", "prepared@example.test"],
    );
    root
}

#[test]
fn fixed_commit_matches_catalog_despite_dirty_checkout_and_head_advance_without_workspace_effects()
{
    let root = repository();
    let source = root.path();
    for (path, bytes) in [
        ("openspec/specs/z/spec.md", "# Z\n固定材料\n".as_bytes()),
        (
            "openspec/specs/a/nested/spec.md",
            b"# A\nnested material\n".as_slice(),
        ),
        ("openspec/specs/a/nested/notes.md", b"notes\n".as_slice()),
        ("openspec/specs/a.md", b"top-level\n".as_slice()),
        (
            "openspec/specs/tab\tline\n/spec.md",
            b"unquoted path\n".as_slice(),
        ),
        (
            "openspec/specs/top/spec.md",
            b"# Top\ntop material\n".as_slice(),
        ),
        (
            "openspec/specs/中文/spec.md",
            b"# Native\nnative filename\n".as_slice(),
        ),
        (
            "openspec/specs/spec.md",
            b"# Root\nignored root material\n".as_slice(),
        ),
        ("openspec/specs/ignored.MD", &[0xff][..]),
        ("openspec/specs/not-markdown", &[0xff][..]),
        ("openspec/config.yaml", b"schema: spec-driven\n".as_slice()),
        (
            "openspec/schemas/custom/readme.md",
            b"not a Current spec\n".as_slice(),
        ),
        (
            "openspec/changes/proposal.md",
            b"not a Current spec\n".as_slice(),
        ),
    ] {
        write(source, path, bytes);
    }
    let prepared = commit(source);
    let expected: Vec<_> = sdable_core::openspec::OpenSpecCatalog::read_baseline(source)
        .unwrap()
        .specs
        .into_iter()
        .map(|document| ContextDocument {
            kind: "spec".into(),
            key: document.key,
            path: format!(
                "git:{prepared}:{}",
                document.path.strip_prefix(source).unwrap().display()
            ),
            content: fs::read_to_string(document.path).unwrap(),
        })
        .collect();
    assert_eq!(expected.len(), 5);
    write(source, "openspec/specs/z/spec.md", "new HEAD");
    let advanced = commit(source);
    assert_ne!(prepared, advanced);
    write(source, "openspec/specs/z/spec.md", "dirty content");
    write(source, "openspec/specs/new.md", "untracked content");
    let status = command(source, &["status", "--porcelain=v1", "-z"]);
    let index = fs::read(source.join(".git/index")).unwrap();
    let registrations = command(source, &["worktree", "list", "--porcelain", "-z"]);
    let config = fs::read(source.join(".git/config")).unwrap();
    let actual = read(&test_git(), source, &prepared).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(
        command(source, &["rev-parse", "HEAD"]),
        format!("{advanced}\n").as_bytes()
    );
    assert_eq!(command(source, &["status", "--porcelain=v1", "-z"]), status);
    assert_eq!(fs::read(source.join(".git/index")).unwrap(), index);
    assert_eq!(fs::read(source.join(".git/config")).unwrap(), config);
    assert_eq!(
        command(source, &["worktree", "list", "--porcelain", "-z"]),
        registrations
    );
    assert!(!source.join(".sdable").exists());
}

#[test]
fn empty_material_and_missing_specs_remain_empty_without_allocating_a_workspace() {
    let root = repository();
    assert!(
        read(&test_git(), root.path(), UNBORN_HEAD)
            .unwrap()
            .is_empty()
    );
    write(root.path(), "README.md", "no OpenSpec");
    let material = commit(root.path());
    assert!(
        read(&test_git(), root.path(), &material)
            .unwrap()
            .is_empty()
    );
    assert!(
        read(&test_git(), root.path(), UNBORN_HEAD)
            .unwrap()
            .is_empty()
    );
    assert!(!root.path().join(".sdable").exists());
}

#[test]
fn invalid_commit_and_invalid_utf8_fail_instead_of_reading_live_material() {
    let root = repository();
    let source = root.path();
    let spec = "openspec/specs/spec/spec.md";
    write(source, spec, [0xff]);
    let material = commit(source);
    write(source, spec, "valid live content");
    let error = read(&test_git(), source, &material).unwrap_err();
    assert!(
        error.as_error().is::<std::string::FromUtf8Error>(),
        "{error:?}"
    );
    for invalid in [
        "HEAD",
        "missing",
        "0000000000000000000000000000000000000001",
    ] {
        let error = read(&test_git(), source, invalid).unwrap_err();
        assert!(error.as_error().is::<GitMaterialError>(), "{error:?}");
    }
    let blob = String::from_utf8(command(
        source,
        &["rev-parse", &format!("{material}:{spec}")],
    ))
    .unwrap();
    assert!(read(&test_git(), source, blob.trim()).is_err());
    let registrations = command(source, &["worktree", "list", "--porcelain", "-z"]);
    write(source, spec, "repaired committed content");
    let repaired = commit(source);
    assert_eq!(
        read(&test_git(), source, &repaired).unwrap()[0].content,
        "repaired committed content"
    );
    assert_eq!(
        command(source, &["worktree", "list", "--porcelain", "-z"]),
        String::from_utf8(registrations)
            .unwrap()
            .replace(&material, &repaired)
            .as_bytes()
    );
    assert!(!source.join(".sdable").exists());
}

#[cfg(unix)]
#[test]
fn rejects_symlinks_in_spec_roots_and_spec_documents() {
    use std::os::unix::fs::symlink;
    for path in [
        "openspec",
        "openspec/specs",
        "openspec/specs/nested/spec.md",
    ] {
        let root = repository();
        let source = root.path();
        write(source, "outside/spec.md", "outside material");
        let link = source.join(path);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(source.join("outside"), &link).unwrap();
        let material = commit(source);
        let error = read(&test_git(), source, &material).unwrap_err();
        assert!(
            error.as_error().to_string().contains("symlink"),
            "{path}: {error:?}"
        );
        assert!(!source.join(".sdable").exists());
    }
}

#[cfg(unix)]
#[test]
fn prepared_specs_ignore_unrelated_context_and_schema_files() {
    let root = repository();
    let source = root.path();
    write(source, "openspec/specs/tools/spec.md", "# Tools\n");
    std::os::unix::fs::symlink("missing", source.join("openspec/specs/tools/context.yaml"))
        .unwrap();
    std::os::unix::fs::symlink("missing", source.join("openspec/schemas")).unwrap();
    let material = commit(source);
    let documents = read(&test_git(), source, &material).unwrap();
    assert_eq!(documents.len(), 1);
    assert_eq!(documents[0].key, "tools/spec");
}

#[test]
fn rejects_non_directory_openspec_and_gitlinks() {
    let root = repository();
    let source = root.path();
    write(source, "openspec", "not a directory");
    let material = commit(source);
    assert!(
        read(&test_git(), source, &material)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("directory must be regular")
    );
    fs::remove_file(source.join("openspec")).unwrap();
    command(source, &["add", "-u"]);
    command(
        source,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{material},openspec/specs/submodule"),
        ],
    );
    command(source, &["commit", "-qm", "gitlink material"]);
    let gitlink = String::from_utf8(command(source, &["rev-parse", "HEAD"])).unwrap();
    assert!(
        read(&test_git(), source, gitlink.trim())
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("non-regular")
    );
    assert!(!source.join(".sdable").exists());
}
