#![cfg(test)]
use super::*;

const SYSTEM: &[u8] = b"system\0filter.lfs.clean\ngit-lfs clean -- %f\0system\0filter.lfs.smudge\ngit-lfs smudge -- %f\0system\0filter.lfs.process\ngit-lfs filter-process\0system\0filter.lfs.required\ntrue\0";

#[test]
fn only_unmodified_system_lfs_is_reduced_to_a_required_filter() {
    let entries = scoped_configuration(SYSTEM).unwrap();
    assert_eq!(entries, vec![("filter.lfs.required".into(), "true".into())]);
    for extra in [
        b"local\0filter.lfs.required\nfalse\0".as_slice(),
        b"global\0filter.lfs.clean\ncustom\0",
        SYSTEM,
    ] {
        let entries = scoped_configuration(&[SYSTEM, extra].concat()).unwrap();
        assert!(entries.iter().any(|(key, _)| key == "filter.lfs.process"));
    }
    for edit in ["global", "local", "worktree"] {
        let input = std::str::from_utf8(SYSTEM)
            .unwrap()
            .replacen("system", edit, 1);
        assert_eq!(scoped_configuration(input.as_bytes()).unwrap().len(), 4);
    }
    assert!(scoped_configuration(b"local\0name\ninvalid").is_err());
    assert!(scoped_configuration(b"system\0").is_err());
}

#[test]
fn required_filter_rejects_matching_files_without_running_lfs() {
    let root = tempfile::tempdir().unwrap();
    let config = Configuration(scoped_configuration(SYSTEM).unwrap());
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        config.apply(&mut command);
        command
            .current_dir(root.path())
            .args(args)
            .output()
            .unwrap()
    };
    assert!(git(&["init"]).status.success());
    fs::write(root.path().join(".gitattributes"), "*.bin filter=lfs\n").unwrap();
    fs::write(root.path().join("regular"), "ordinary").unwrap();
    fs::write(root.path().join("sample.bin"), "filtered").unwrap();
    assert!(git(&["add", "regular"]).status.success());
    let failure = git(&["add", "sample.bin"]);
    assert!(!failure.status.success());
    assert!(String::from_utf8_lossy(&failure.stderr).contains("lfs"));
    assert!(git(&["ls-files", "sample.bin"]).stdout.is_empty());
}
