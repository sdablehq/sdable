#![cfg(test)]
use super::material_fixture::*;
use super::*;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

const EXTERNAL_TRACKED: &[u8] = b"external tracked bytes after publication\n";
const EXTERNAL_LEAF: &[u8] = b"external leaf obstruction\n";
const EXTERNAL_ANCESTOR: &[u8] = b"external ancestor obstruction\n";

#[derive(Clone, Copy, Debug)]
enum MaterialChange {
    Tracked,
    IndexOnly,
    HeadAdvanced,
    TargetObstructions,
}

#[derive(Debug)]
struct Captured {
    state: State,
    head: String,
    index_entries: String,
}

struct MaterialAfterReference {
    native: Arc<dyn CommandExecutor>,
    branch: String,
    change: MaterialChange,
    once: AtomicBool,
    resets: AtomicUsize,
    captured: Mutex<Option<Captured>>,
}

impl CommandExecutor for MaterialAfterReference {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        let arguments = command.get_args().collect::<Vec<_>>();
        let path = arguments
            .windows(2)
            .find(|args| args[0] == "-C")
            .map(|args| PathBuf::from(args[1]))
            .expect("production Git command has a fixed checkout");
        let reference_update = arguments
            .windows(2)
            .any(|args| args[0] == "update-ref" && args[1] == self.branch.as_str());
        if arguments
            .windows(2)
            .any(|args| args[0] == "reset" && args[1] == "--hard")
        {
            self.resets.fetch_add(1, Ordering::SeqCst);
        }
        let output = self.native.output(command, input, timeout, lease)?;
        if reference_update && output.status.success() && self.once.swap(false, Ordering::SeqCst) {
            match self.change {
                MaterialChange::Tracked => {
                    fs::write(path.join("tracked"), EXTERNAL_TRACKED).unwrap();
                }
                MaterialChange::IndexOnly => {
                    let blob = git(&path, &["rev-parse", "HEAD:deleted"]);
                    git(
                        &path,
                        &["update-index", "--cacheinfo", "100644", &blob, "tracked"],
                    );
                }
                MaterialChange::HeadAdvanced => {
                    let old = git(&path, &["rev-parse", "HEAD"]);
                    let tree = git(&path, &["rev-parse", "HEAD^{tree}"]);
                    let next = git(
                        &path,
                        &[
                            "commit-tree",
                            &tree,
                            "-p",
                            &old,
                            "-m",
                            "External commit after publication",
                        ],
                    );
                    git(&path, &["update-ref", &self.branch, &next, &old]);
                }
                MaterialChange::TargetObstructions => {
                    fs::write(path.join("new-leaf"), EXTERNAL_LEAF).unwrap();
                    fs::write(path.join("new-parent"), EXTERNAL_ANCESTOR).unwrap();
                }
            }
            *self.captured.lock().unwrap() = Some(Captured {
                state: state(&path),
                head: git(&path, &["rev-parse", "HEAD"]),
                index_entries: git(&path, &["ls-files", "--stage", "-z"]),
            });
        }
        Ok(output)
    }
}

fn private_git(fixture: &Fixture, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(&fixture.workspace)
        .args(arguments)
        .env("GIT_INDEX_FILE", &fixture.temporary_index)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .unwrap();
    assert!(output.status.success(), "{arguments:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn prepare_different_install_tree(fixture: &mut Fixture) {
    private_git(fixture, &["read-tree", &fixture.head]);
    let blob = git(&fixture.workspace, &["rev-parse", "HEAD:deleted"]);
    for path in ["new-leaf", "new-parent/child"] {
        private_git(
            fixture,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                "100644",
                &blob,
                path,
            ],
        );
    }
    let tree = private_git(fixture, &["write-tree"]);
    fs::remove_file(&fixture.temporary_index).unwrap();
    fixture.commit = test_session()
        .commit_accept_tree(
            &fixture.workspace,
            &tree,
            &fixture.head,
            "Install a different tree",
        )
        .unwrap();
}

fn prepare_dirty_seal(fixture: &mut Fixture) {
    fs::write(
        fixture.workspace.join("tracked"),
        "reviewed archive output\n",
    )
    .unwrap();
    fixture.fingerprint = test_session()
        .material_fingerprint(&fixture.workspace)
        .unwrap();
    fixture.commit = test_session()
        .snapshot_accept_material(
            &fixture.workspace,
            &fixture.fingerprint,
            &fixture.temporary_index,
        )
        .unwrap();
}

fn external_files_present(fixture: &Fixture, change: MaterialChange, recovered: bool) -> bool {
    let bytes = |path: &str| fs::read(fixture.workspace.join(path)).ok();
    match change {
        MaterialChange::Tracked => bytes("tracked").as_deref() == Some(EXTERNAL_TRACKED),
        MaterialChange::IndexOnly => {
            bytes("tracked").as_deref() == Some(b"base\n")
                && if recovered {
                    bytes("preserved-staged-tracked").as_deref() == Some(b"remove me")
                } else {
                    git(&fixture.workspace, &["show", ":tracked"]) == "remove me"
                }
        }
        MaterialChange::HeadAdvanced => true,
        MaterialChange::TargetObstructions => {
            bytes("new-leaf").as_deref() == Some(EXTERNAL_LEAF)
                && bytes("new-parent").as_deref() == Some(EXTERNAL_ANCESTOR)
                && !fixture.workspace.join("new-parent/child").exists()
        }
    }
}

#[derive(Debug)]
struct Recovery {
    head_before: String,
    basis_head: String,
    candidate: String,
    retained_files: bool,
}

fn recover_with_new_material(
    fixture: &Fixture,
    consumer: Consumer,
    change: MaterialChange,
    session: &GitSession,
) -> Result<Recovery, GitMaterialError> {
    let observed = session.observe(&fixture.workspace)?;
    let head_before = observed.head.expect("fixture has an actual commit");
    if matches!(change, MaterialChange::IndexOnly) {
        let staged = fixture_output(&fixture.workspace, &["show", ":tracked"])
            .expect("read real staged fixture blob");
        assert!(staged.status.success(), "{staged:?}");
        fs::write(
            fixture.workspace.join("preserved-staged-tracked"),
            staged.stdout,
        )
        .unwrap();
    }
    let retained = [
        "tracked",
        "deleted",
        "new-leaf",
        "new-parent",
        "preserved-staged-tracked",
    ]
    .into_iter()
    .filter_map(|path| {
        fs::read(fixture.workspace.join(path))
            .ok()
            .map(|bytes| (path, bytes))
    })
    .collect::<Vec<_>>();
    if matches!(change, MaterialChange::TargetObstructions) {
        git(
            &fixture.workspace,
            &["add", "--all", "--", ".", ":(exclude).sdable"],
        );
        git(
            &fixture.workspace,
            &[
                "commit",
                "--allow-empty",
                "-m",
                "Explicitly retain external obstruction files",
            ],
        );
    }
    let basis_head = session
        .observe(&fixture.workspace)?
        .head
        .expect("fresh recovery commit");
    let fingerprint = session.material_fingerprint(&fixture.workspace)?;
    let candidate = session.snapshot_accept_material(
        &fixture.workspace,
        &fingerprint,
        &fixture.temporary_index,
    )?;
    session.seal_accept_material(
        &fixture.workspace,
        &basis_head,
        &fingerprint,
        &candidate,
        &fixture.temporary_index,
    )?;
    if matches!(consumer, Consumer::Install) {
        session.install_accept_commit(&fixture.workspace, &candidate, &candidate)?;
    }
    Ok(Recovery {
        head_before,
        basis_head,
        candidate,
        retained_files: retained.iter().all(|(path, bytes)| {
            fs::read(fixture.workspace.join(path)).as_ref().ok() == Some(bytes)
        }),
    })
}

#[test]
fn install_and_seal_preserve_external_material_after_ref_update_and_recover_with_new_candidate() {
    let mut failures = Vec::new();
    for (consumer, change) in [
        (Consumer::Install, MaterialChange::Tracked),
        (Consumer::Seal, MaterialChange::Tracked),
        (Consumer::Install, MaterialChange::IndexOnly),
        (Consumer::Install, MaterialChange::HeadAdvanced),
        (Consumer::Install, MaterialChange::TargetObstructions),
    ] {
        let mut fixture = Fixture::new();
        if matches!(consumer, Consumer::Seal) {
            prepare_dirty_seal(&mut fixture);
        }
        if matches!(change, MaterialChange::TargetObstructions) {
            prepare_different_install_tree(&mut fixture);
        }
        git(
            &fixture.workspace,
            &["update-ref", "ORIG_HEAD", &fixture.head],
        );
        let source_before = state(&fixture.source);
        let executor = Arc::new(MaterialAfterReference {
            native: crate::control_plane::process::command_executor(),
            branch: git(&fixture.workspace, &["symbolic-ref", "HEAD"]),
            change,
            once: AtomicBool::new(true),
            resets: AtomicUsize::new(0),
            captured: Mutex::new(None),
        });
        let session = test_session().with_executor(executor.clone());
        let result = fixture.call(consumer, &session);
        let after = state(&fixture.workspace);
        let source_after = state(&fixture.source);
        let after_head = git(&fixture.workspace, &["rev-parse", "HEAD"]);
        let after_index = git(&fixture.workspace, &["ls-files", "--stage", "-z"]);
        let resets = executor.resets.load(Ordering::SeqCst);
        let private_clean = fixture.private_index_removed();
        let external_present = external_files_present(&fixture, change, false);
        let (preserved, injected_head) = {
            let captured = executor.captured.lock().unwrap();
            (
                captured.as_ref().is_some_and(|value| {
                    value.state == after
                        && value.head == after_head
                        && value.index_entries == after_index
                }),
                captured.as_ref().map(|value| value.head.clone()),
            )
        };
        let expected_effect = injected_head.as_ref().is_some_and(|head| {
            if matches!(change, MaterialChange::HeadAdvanced) {
                head != &fixture.commit
                    && git(&fixture.workspace, &["show", "-s", "--format=%P", head])
                        == fixture.commit
            } else {
                head == &fixture.commit
            }
        });
        let recovery = recover_with_new_material(&fixture, consumer, change, &session);
        let final_observation = test_session().observe(&fixture.workspace);
        let recovered = recovery.as_ref().is_ok_and(|recovery| {
            injected_head.as_ref() == Some(&recovery.head_before)
                && recovery.candidate != fixture.commit
                && recovery.retained_files
                && if matches!(change, MaterialChange::TargetObstructions) {
                    recovery.basis_head != recovery.head_before
                        && git(
                            &fixture.workspace,
                            &["show", "-s", "--format=%P", &recovery.basis_head],
                        ) == recovery.head_before
                } else {
                    recovery.basis_head == recovery.head_before
                }
                && git(
                    &fixture.workspace,
                    &["show", "-s", "--format=%P", &recovery.candidate],
                ) == recovery.basis_head
                && final_observation.as_ref().is_ok_and(|observation| {
                    observation.head.as_ref() == Some(&recovery.candidate) && !observation.dirty()
                })
                && external_files_present(&fixture, change, true)
        });
        if !(result.is_err()
            && !executor.once.load(Ordering::SeqCst)
            && preserved
            && expected_effect
            && external_present
            && resets == 0
            && private_clean
            && source_before == source_after
            && recovered
            && fixture.private_index_removed()
            && state(&fixture.source) == source_before)
        {
            failures.push(format!(
                "{consumer:?}/{change:?}: result={result:?}; preserved={preserved}; \
                 expected_effect={expected_effect}; external_present={external_present}; \
                 head={after_head}; injected_head={injected_head:?}; resets={resets}; \
                 private_clean={private_clean}; source_preserved={}; \
                 recovery={recovery:?}; final_observation={final_observation:?}",
                source_before == source_after,
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn install_accepts_different_target_tree_and_seal_accepts_original_dirty_material() {
    let mut failures = Vec::new();
    for consumer in [Consumer::Install, Consumer::Seal] {
        let mut fixture = Fixture::new();
        match consumer {
            Consumer::Install => prepare_different_install_tree(&mut fixture),
            Consumer::Seal => prepare_dirty_seal(&mut fixture),
            Consumer::Snapshot => unreachable!(),
        }
        let source_before = state(&fixture.source);
        let before = test_session().observe(&fixture.workspace).unwrap();
        let target_tree = git(
            &fixture.workspace,
            &["rev-parse", &format!("{}^{{tree}}", fixture.commit)],
        );
        let original_tree = git(&fixture.workspace, &["rev-parse", "HEAD^{tree}"]);
        let result = fixture.call(consumer, &test_session());
        let after = test_session().observe(&fixture.workspace);
        let expected_contents = match consumer {
            Consumer::Install => {
                !before.dirty()
                    && ["new-leaf", "new-parent/child"].iter().all(|path| {
                        fs::read(fixture.workspace.join(path)).ok().as_deref() == Some(b"remove me")
                    })
            }
            Consumer::Seal => {
                before.dirty()
                    && fs::read(fixture.workspace.join("tracked")).ok().as_deref()
                        == Some(b"reviewed archive output\n")
            }
            Consumer::Snapshot => unreachable!(),
        };
        if !(result.is_ok()
            && before.head.as_ref() == Some(&fixture.head)
            && target_tree != original_tree
            && expected_contents
            && after.as_ref().is_ok_and(|observation| {
                observation.head.as_ref() == Some(&fixture.commit) && !observation.dirty()
            })
            && git(&fixture.workspace, &["rev-parse", "HEAD^{tree}"]) == target_tree
            && fixture.private_index_removed()
            && state(&fixture.source) == source_before)
        {
            failures.push(format!(
                "{consumer:?}: result={result:?}; before={before:?}; after={after:?}; \
                 target_tree={target_tree}; original_tree={original_tree}; expected_contents={expected_contents}"
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
