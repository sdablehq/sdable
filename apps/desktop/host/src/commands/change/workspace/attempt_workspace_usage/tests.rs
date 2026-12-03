#![cfg(test)]
use super::*;

#[test]
fn measures_source_dependencies_hidden_files_and_arbitrary_outputs_without_git_rules() {
    let workspace = tempfile::tempdir().unwrap();
    let entries = [
        ("src/main.txt", "source"),
        ("node_modules/package/index.js", "dependency"),
        ("dist/app.js", "web output"),
        ("nested/target/binary", "native output"),
        (".runtime/cache", "cache"),
        ("uncommitted.txt", "new work"),
    ];
    for (path, contents) in entries {
        let path = workspace.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    let usage = inspect(workspace.path()).unwrap();
    assert_eq!(usage.workspace_path, workspace.path());
    assert_eq!(usage.files, entries.len() as u64);
    assert_eq!(
        usage.bytes,
        entries
            .iter()
            .map(|(_, content)| content.len() as u64)
            .sum::<u64>()
    );
    for (path, contents) in entries {
        assert_eq!(
            std::fs::read_to_string(workspace.path().join(path)).unwrap(),
            contents
        );
    }
}

#[test]
fn empty_workspace_and_zero_length_files_report_real_zero() {
    let workspace = tempfile::tempdir().unwrap();
    let empty = inspect(workspace.path()).unwrap();
    assert_eq!((empty.bytes, empty.files), (0, 0));
    std::fs::write(workspace.path().join("empty"), "").unwrap();
    let usage = inspect(workspace.path()).unwrap();
    assert_eq!((usage.bytes, usage.files), (0, 1));
}

#[cfg(unix)]
#[test]
fn does_not_follow_links_git_pointers_or_special_files() {
    use std::os::unix::{fs::symlink, net::UnixListener};
    let workspace = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("shared"), "external payload").unwrap();
    std::fs::write(workspace.path().join("local"), "local").unwrap();
    let git_pointer = format!("gitdir: {}\n", outside.path().display());
    std::fs::write(workspace.path().join(".git"), &git_pointer).unwrap();
    symlink(outside.path(), workspace.path().join("external")).unwrap();
    symlink(
        workspace.path().join("local"),
        workspace.path().join("internal"),
    )
    .unwrap();
    symlink(workspace.path(), workspace.path().join("cycle")).unwrap();
    symlink(
        outside.path().join("missing"),
        workspace.path().join("broken"),
    )
    .unwrap();
    let _socket = UnixListener::bind(workspace.path().join("service.sock")).unwrap();
    let usage = inspect(workspace.path()).unwrap();
    assert_eq!(
        (usage.bytes, usage.files),
        (5 + git_pointer.len() as u64, 2)
    );
    assert_eq!(
        std::fs::read_to_string(outside.path().join("shared")).unwrap(),
        "external payload"
    );
}

#[test]
fn disappearing_descendants_are_observations_but_other_read_errors_fail() {
    let workspace = tempfile::tempdir().unwrap();
    let file = workspace.path().join("temporary");
    std::fs::write(&file, "temporary output").unwrap();
    let entry = std::fs::read_dir(workspace.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    std::fs::remove_file(&file).unwrap();
    let mut usage = WorkspaceUsage {
        workspace_path: workspace.path().into(),
        bytes: 0,
        files: 0,
    };
    measure_entry(&entry.path(), &mut usage).unwrap();
    assert_eq!((usage.bytes, usage.files), (0, 0));
    let error = present::<()>(Err(io::Error::from(io::ErrorKind::PermissionDenied))).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn root_failure_keeps_identity_through_command_transport_and_can_be_retried() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("workspace");
    let error = inspect(&root).unwrap_err();
    assert_eq!(error.code, SCOPE.descriptor().code);
    let diagnostic = error.diagnostic_data();
    let transported = crate::response::transport_error(SCOPE, ErrorInput::source(error));
    assert_eq!(transported.code, SCOPE.descriptor().code);
    assert_eq!(transported.diagnostic_data(), diagnostic);
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("source"), "retained").unwrap();
    assert_eq!(inspect(&root).unwrap().bytes, 8);
    assert_eq!(
        std::fs::read_to_string(root.join("source")).unwrap(),
        "retained"
    );
}
