#![cfg(test)]
use super::super::{GitMaterialError, tests::*};
use std::{collections::BTreeMap, fs, path::Path, process::Command};

fn object_files(root: &Path) -> BTreeMap<std::path::PathBuf, Vec<u8>> {
    fn visit(root: &Path, path: &Path, files: &mut BTreeMap<std::path::PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(path).expect("object directory") {
            let entry = entry.expect("object entry");
            let path = entry.path();
            if entry.file_type().expect("object type").is_dir() {
                visit(root, &path, files);
            } else {
                files.insert(
                    path.strip_prefix(root).unwrap().to_path_buf(),
                    fs::read(path).expect("object bytes"),
                );
            }
        }
    }
    let mut files = BTreeMap::new();
    visit(root, root, &mut files);
    files
}

#[cfg(unix)]
#[test]
fn partial_clone_reads_reject_implicit_fetch_and_recover_after_explicit_materialization() {
    use std::os::unix::fs::PermissionsExt;

    let source = committed_repo();
    git(source.path(), &["config", "uploadpack.allowFilter", "true"]);
    let object = String::from_utf8(
        fixture_output(source.path(), &["rev-parse", "HEAD:README.md"])
            .unwrap()
            .stdout,
    )
    .unwrap()
    .trim()
    .to_owned();
    assert_eq!(
        test_session().read_blob(source.path(), &object).unwrap(),
        b"clean\n",
        "ordinary complete-repository reads remain available"
    );

    let root = tempfile::tempdir().unwrap();
    let partial = root.path().join("partial");
    let remote = format!("file://{}", source.path().display());
    git(
        root.path(),
        &[
            "clone",
            "--filter=blob:none",
            "--no-checkout",
            &remote,
            "partial",
        ],
    );
    assert_eq!(
        fixture_output(&partial, &["config", "--get", "remote.origin.promisor"])
            .unwrap()
            .stdout,
        b"true\n"
    );
    assert!(fixture_output(&partial, &["--no-lazy-fetch", "cat-file", "-e", &object]).is_err());

    let transport = partial.join("transport.sh");
    let marker = partial.join("transport-ran");
    fs::write(
        &transport,
        "#!/bin/sh\nprintf 'invoked\\n' >> \"$(dirname \"$0\")/transport-ran\"\nexec git upload-pack \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&transport, fs::Permissions::from_mode(0o755)).unwrap();
    git(
        &partial,
        &[
            "config",
            "remote.origin.uploadpack",
            transport.to_str().unwrap(),
        ],
    );

    let objects = partial.join(".git/objects");
    let before = object_files(&objects);
    let result = test_session().read_blob(&partial, &object);
    let transport_executed = marker.exists();
    let objects_unchanged = object_files(&objects) == before;
    assert!(
        result.is_err() && !transport_executed && objects_unchanged,
        "Host read must remain local: result={result:?}, transport_executed={transport_executed}, objects_unchanged={objects_unchanged}"
    );
    let error = result.unwrap_err();
    let GitMaterialError::CommandFailed(diagnostic) = error.root_failure() else {
        panic!("missing objects must retain the Git command failure: {error}");
    };
    let native_failure = Command::new("git")
        .arg("--no-lazy-fetch")
        .arg("-C")
        .arg(&partial)
        .args(["cat-file", "blob", &object])
        .output()
        .unwrap();
    assert!(!native_failure.status.success());
    let native_diagnostic = String::from_utf8_lossy(&native_failure.stderr);
    assert!(!native_diagnostic.trim().is_empty());
    assert_eq!(diagnostic, native_diagnostic.trim());
    assert!(fixture_output(&partial, &["--no-lazy-fetch", "cat-file", "-e", &object]).is_err());

    let fetched = Command::new("git")
        .env("GIT_NO_LAZY_FETCH", "0")
        .arg("-C")
        .arg(&partial)
        .args(["cat-file", "blob", &object])
        .output()
        .unwrap();
    assert!(fetched.status.success(), "{fetched:?}");
    assert_eq!(fetched.stdout, b"clean\n");
    assert!(marker.exists(), "fixture transport must be reachable");
    assert_ne!(object_files(&objects), before);
    let materialized = object_files(&objects);
    let calls = fs::read(&marker).unwrap();
    assert_eq!(
        test_session().read_blob(&partial, &object).unwrap(),
        b"clean\n"
    );
    assert_eq!(object_files(&objects), materialized);
    assert_eq!(fs::read(marker).unwrap(), calls);
}
