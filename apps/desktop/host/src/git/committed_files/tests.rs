#![cfg(test)]
use super::*;
use crate::git::tests::{committed_repo, exact_head, git, test_session};

fn commit(source: &Path) -> String {
    git(
        source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "commit",
            "-m",
            "materials",
        ],
    );
    exact_head(source)
}

#[test]
fn reads_complete_original_blobs_with_repo_relative_keys_without_checkout_dependencies() {
    let repo = committed_repo();
    let directory = Path::new("materials[1]");
    let root = repo.path().join(directory);
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(root.join("proposal.md"), "confirmed\n").unwrap();
    let binary = vec![0, 255, 1, 128, 13, 10];
    fs::write(root.join("nested/binary\tdata\n.bin"), &binary).unwrap();
    fs::write(root.join("run"), "#!/bin/sh\n").unwrap();
    git(repo.path(), &["add", "--all"]);
    git(
        repo.path(),
        &["update-index", "--chmod=+x", "materials[1]/run"],
    );
    let original = commit(repo.path());
    fs::remove_dir_all(&root).unwrap();
    git(repo.path(), &["add", "--all"]);
    let current = commit(repo.path());
    fs::write(repo.path().join("README.md"), "local changes").unwrap();
    git(repo.path(), &["add", "README.md"]);
    let index = fs::read(repo.path().join(".git/index")).unwrap();
    let files = test_session()
        .read_commit_files(repo.path(), &original, directory)
        .unwrap();
    assert_eq!(
        files,
        BTreeMap::from([
            (directory.join("proposal.md"), b"confirmed\n".to_vec()),
            (directory.join("nested/binary\tdata\n.bin"), binary),
            (directory.join("run"), b"#!/bin/sh\n".to_vec()),
        ])
    );
    assert_eq!(exact_head(repo.path()), current);
    assert_eq!(fs::read(repo.path().join(".git/index")).unwrap(), index);
    assert_eq!(
        fs::read_to_string(repo.path().join("README.md")).unwrap(),
        "local changes"
    );
    assert!(!root.exists());
    let subdir = repo.path().join("local-subdirectory");
    fs::create_dir(&subdir).unwrap();
    assert_eq!(
        test_session()
            .read_commit_files(&subdir, &original, directory)
            .unwrap(),
        files
    );
    assert!(
        test_session()
            .read_commit_files(repo.path(), &original, Path::new("absent/nested"))
            .unwrap()
            .is_empty()
    );
    assert!(
        test_session()
            .read_commit_files(repo.path(), &original, Path::new("README.md/child"))
            .is_err()
    );
    for path in [
        "",
        ".",
        "../materials",
        "/materials",
        "materials/../../outside",
        ".git/objects",
    ] {
        assert!(
            test_session()
                .read_commit_files(repo.path(), &original, Path::new(path))
                .is_err(),
            "{path}"
        );
    }
    for commit in [
        "HEAD",
        UNBORN_HEAD,
        "1111111111111111111111111111111111111111",
    ] {
        assert!(
            test_session()
                .read_commit_files(repo.path(), commit, directory)
                .is_err()
        );
    }
}

#[test]
fn refuses_gitlinks_and_symlinks_in_directory_ancestors_or_descendants() {
    for kind in ["gitlink", "symlink"] {
        let repo = committed_repo();
        let first = exact_head(repo.path());
        fs::create_dir(repo.path().join("materials")).unwrap();
        fs::write(repo.path().join("materials/ordinary"), "safe").unwrap();
        git(repo.path(), &["add", "materials/ordinary"]);
        if kind == "gitlink" {
            git(
                repo.path(),
                &[
                    "update-index",
                    "--add",
                    "--cacheinfo",
                    &format!("160000,{first},materials/linked"),
                ],
            );
        } else {
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink("../README.md", repo.path().join("materials/linked"))
                    .unwrap();
                git(repo.path(), &["add", "materials/linked"]);
            }
            #[cfg(not(unix))]
            continue;
        }
        let head = commit(repo.path());
        let index = fs::read(repo.path().join(".git/index")).unwrap();
        for path in ["materials", "materials/linked", "materials/linked/child"] {
            assert!(
                test_session()
                    .read_commit_files(repo.path(), &head, Path::new(path))
                    .is_err(),
                "{kind}: {path}"
            );
        }
        assert_eq!(fs::read(repo.path().join(".git/index")).unwrap(), index);
        assert_eq!(exact_head(repo.path()), head);
    }
}

#[test]
fn selected_files_read_only_requested_blobs_and_keep_missing_paths_distinct_from_errors() {
    let repo = committed_repo();
    let source = repo.path();
    let fixture = source.join("materials");
    fs::create_dir_all(&fixture).unwrap();
    for name in ["a", "b", "unrelated"] {
        fs::write(fixture.join(name), name).unwrap();
    }
    git(source, &["add", "materials"]);
    let head = commit(source);
    let unrelated =
        crate::git::tests::fixture_output(source, &["rev-parse", "HEAD:materials/unrelated"])
            .unwrap();
    let unrelated = String::from_utf8(unrelated.stdout).unwrap();
    let unrelated = unrelated.trim();
    fs::remove_file(
        source
            .join(".git/objects")
            .join(&unrelated[..2])
            .join(&unrelated[2..]),
    )
    .unwrap();

    let git = test_session();
    let paths = ["materials/b", "missing/spec.md", "materials/a"].map(String::from);
    assert_eq!(
        git.read_selected_commit_files(source, &head, &paths)
            .unwrap(),
        BTreeMap::from([
            (PathBuf::from("materials/a"), b"a".to_vec()),
            (PathBuf::from("materials/b"), b"b".to_vec()),
        ])
    );
    for path in ["materials/unrelated", "materials/a/spec.md", "materials"] {
        assert!(
            git.read_selected_commit_files(source, &head, &[path.to_owned()])
                .is_err(),
            "{path}"
        );
    }
}
