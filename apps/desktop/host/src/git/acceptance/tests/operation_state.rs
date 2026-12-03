#![cfg(test)]
use super::material_fixture::*;
use super::*;
use crate::git::{checkout_snapshot, leave_clean_pending_pick};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

fn is_pending(result: &Result<String, GitMaterialError>) -> bool {
    matches!(result, Err(error) if matches!(
        error.root_failure(),
        GitMaterialError::WorkspaceOperationInProgress(operation)
            if *operation != GitWorktreeOperation::None
    ))
}

#[test]
fn accept_material_consumers_recheck_pending_after_upper_preflight_and_retry_after_quit() {
    let mut failures = Vec::new();
    for consumer in [Consumer::Snapshot, Consumer::Install, Consumer::Seal] {
        let fixture = Fixture::new();
        let source_before = checkout_snapshot(&fixture.source);
        leave_clean_pending_pick(&fixture.workspace);
        let before = state(&fixture.workspace);
        let same_head = git(&fixture.workspace, &["rev-parse", "HEAD"]) == fixture.head;
        let same_fingerprint = test_session()
            .material_fingerprint(&fixture.workspace)
            .is_ok_and(|fingerprint| fingerprint == fixture.fingerprint);

        let blocked = fixture.call(consumer, &test_session());
        let after = state(&fixture.workspace);
        let source_after = checkout_snapshot(&fixture.source);
        let cleaned_after_block = fixture.private_index_removed();
        let operation_after = test_session().read_material(&fixture.workspace);

        let quit = Command::new("git")
            .arg("-C")
            .arg(&fixture.workspace)
            .args(["cherry-pick", "--quit"])
            .env("GIT_OPTIONAL_LOCKS", "0")
            .output()
            .unwrap();
        let retry = fixture.call(consumer, &test_session());
        let recovered = test_session().verify_workspace_for(
            &fixture.source,
            WORKSPACE_ID,
            WorkspaceUse::SettledMaterial,
        );
        let recovered_material = test_session().observe(&fixture.workspace);
        let recovered_head = git(&fixture.workspace, &["rev-parse", "HEAD"]);
        let expected_recovered_head = match consumer {
            Consumer::Snapshot => &fixture.head,
            Consumer::Install | Consumer::Seal => &fixture.commit,
        };
        let succeeded = retry.as_ref().is_ok_and(|commit| match consumer {
            Consumer::Snapshot => {
                git(&fixture.workspace, &["show", "-s", "--format=%P", commit]) == fixture.head
                    && git(
                        &fixture.workspace,
                        &["rev-parse", &format!("{commit}^{{tree}}")],
                    ) == git(&fixture.workspace, &["rev-parse", "HEAD^{tree}"])
            }
            Consumer::Install | Consumer::Seal => commit == &fixture.commit,
        });
        if !(same_head
            && same_fingerprint
            && is_pending(&blocked)
            && before == after
            && source_before == source_after
            && cleaned_after_block
            && operation_after
                .as_ref()
                .is_ok_and(|material| material.operation != GitWorktreeOperation::None)
            && quit.status.success()
            && succeeded
            && recovered.is_ok()
            && recovered_material
                .as_ref()
                .is_ok_and(|material| !material.dirty())
            && &recovered_head == expected_recovered_head
            && fixture.private_index_removed())
        {
            failures.push(format!(
                "{consumer:?}: blocked={blocked:?}; preserved={}; source_preserved={}; \
                 same_head={same_head}; same_fingerprint={same_fingerprint}; \
                 private_clean={cleaned_after_block}; operation_after={operation_after:?}; \
                 quit={quit:?}; retry={retry:?}; recovered={recovered:?}; \
                 recovered_material={recovered_material:?}; recovered_head={recovered_head}",
                before == after,
                source_before == source_after,
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[derive(Clone, Copy, Debug)]
enum AfterNative {
    SnapshotCommit,
    InstallRef,
    InstallReset,
    SealSnapshotReturned,
    SealRef,
    SealReset,
}

struct PendingAfterNative {
    native: Arc<dyn CommandExecutor>,
    point: AfterNative,
    once: AtomicBool,
    snapshot_commit: Mutex<Option<String>>,
    captured: Mutex<Option<State>>,
    resets: AtomicUsize,
}

impl CommandExecutor for PendingAfterNative {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        let arguments = command
            .get_args()
            .map(|arg| arg.to_os_string())
            .collect::<Vec<_>>();
        let path = arguments
            .windows(2)
            .find(|pair| pair[0] == "-C")
            .map(|pair| PathBuf::from(&pair[1]))
            .expect("production Git command has a fixed checkout");
        let snapshot_commit = arguments.iter().any(|arg| arg == "commit-tree")
            && arguments
                .windows(2)
                .any(|pair| pair[0] == "-F" && pair[1] == "-")
            && input.as_deref() == Some(b"Sdable Accept material snapshot\n");
        let reset = arguments
            .windows(2)
            .any(|pair| pair[0] == "reset" && pair[1] == "--hard");
        let reference_update = arguments.iter().any(|arg| arg == "update-ref");
        let returned_snapshot =
            self.snapshot_commit
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|commit| {
                    let exact_tree = format!("{commit}^{{tree}}");
                    arguments.windows(3).any(|args| {
                        args[0] == "rev-parse"
                            && args[1] == "--verify"
                            && args[2] == exact_tree.as_str()
                    })
                });
        if reset {
            self.resets.fetch_add(1, Ordering::SeqCst);
        }
        let output = self.native.output(command, input, timeout, lease)?;
        if snapshot_commit && output.status.success() {
            *self.snapshot_commit.lock().unwrap() = Some(
                String::from_utf8(output.stdout.clone())
                    .unwrap()
                    .trim()
                    .to_owned(),
            );
        }
        let inject = match self.point {
            AfterNative::SnapshotCommit => snapshot_commit,
            AfterNative::InstallRef | AfterNative::SealRef => reference_update,
            AfterNative::InstallReset | AfterNative::SealReset => reset,
            AfterNative::SealSnapshotReturned => returned_snapshot,
        };
        if inject && output.status.success() && self.once.swap(false, Ordering::SeqCst) {
            leave_clean_pending_pick(&path);
            *self.captured.lock().unwrap() = Some(state(&path));
        }
        Ok(output)
    }
}

#[test]
fn accept_material_consumers_reject_pending_after_successful_native_stage_without_clearing_it() {
    let mut failures = Vec::new();
    for (consumer, point) in [
        (Consumer::Snapshot, AfterNative::SnapshotCommit),
        (Consumer::Install, AfterNative::InstallRef),
        (Consumer::Install, AfterNative::InstallReset),
        (Consumer::Seal, AfterNative::SealSnapshotReturned),
        (Consumer::Seal, AfterNative::SealRef),
        (Consumer::Seal, AfterNative::SealReset),
    ] {
        let fixture = Fixture::new();
        let source_before = checkout_snapshot(&fixture.source);
        let executor = Arc::new(PendingAfterNative {
            native: crate::control_plane::process::command_executor(),
            point,
            once: AtomicBool::new(true),
            snapshot_commit: Mutex::new(None),
            captured: Mutex::new(None),
            resets: AtomicUsize::new(0),
        });
        let session = test_session().with_executor(executor.clone());
        let result = fixture.call(consumer, &session);
        let after = state(&fixture.workspace);
        let source_after = checkout_snapshot(&fixture.source);
        let material = test_session().read_material(&fixture.workspace);
        let observation = test_session().observe(&fixture.workspace);
        let head = git(&fixture.workspace, &["rev-parse", "HEAD"]);
        let expected_head = match point {
            AfterNative::SnapshotCommit | AfterNative::SealSnapshotReturned => &fixture.head,
            AfterNative::InstallRef
            | AfterNative::InstallReset
            | AfterNative::SealRef
            | AfterNative::SealReset => &fixture.commit,
        };
        let captured = executor.captured.lock().unwrap();
        let reset_count = executor.resets.load(Ordering::SeqCst);
        let cleaned_after_call = fixture.private_index_removed();
        let ref_boundary = matches!(point, AfterNative::InstallRef | AfterNative::SealRef);
        let retry_after_quit = if ref_boundary {
            let quit = Command::new("git")
                .arg("-C")
                .arg(&fixture.workspace)
                .args(["cherry-pick", "--quit"])
                .env("GIT_OPTIONAL_LOCKS", "0")
                .output()
                .unwrap();
            let before_retry = state(&fixture.workspace);
            let retry = fixture.call(consumer, &session);
            let after_retry = state(&fixture.workspace);
            let retry_material = test_session().read_material(&fixture.workspace);
            let refused_old_head = matches!(&retry, Err(error)
                if matches!(error.root_failure(), GitMaterialError::ReadFailed(_)));
            Some((
                quit.status.success()
                    && refused_old_head
                    && before_retry == after_retry
                    && retry_material.as_ref().is_ok_and(|material| {
                        material.operation == GitWorktreeOperation::None
                            && material.head.as_deref() == Some(fixture.commit.as_str())
                    })
                    && executor.resets.load(Ordering::SeqCst) == 0
                    && fixture.private_index_removed(),
                format!(
                    "quit={quit:?}; retry={retry:?}; preserved={}; material={retry_material:?}; resets={}",
                    before_retry == after_retry,
                    executor.resets.load(Ordering::SeqCst),
                ),
            ))
        } else {
            None
        };
        if !(is_pending(&result)
            && !executor.once.load(Ordering::SeqCst)
            && captured.as_ref() == Some(&after)
            && source_before == source_after
            && material
                .as_ref()
                .is_ok_and(|material| material.operation != GitWorktreeOperation::None)
            && observation
                .as_ref()
                .is_ok_and(|observation| !observation.dirty())
            && &head == expected_head
            && cleaned_after_call
            && (!ref_boundary || reset_count == 0)
            && retry_after_quit.as_ref().is_none_or(|(passed, _)| *passed)
            && fixture.private_index_removed())
        {
            failures.push(format!(
                "{consumer:?}/{point:?}: result={result:?}; injected={}; preserved={}; \
                 source_preserved={}; material={material:?}; observation={observation:?}; \
                 head={head}; private_clean={}; resets={reset_count}; retry_after_quit={retry_after_quit:?}",
                captured.is_some(),
                captured.as_ref() == Some(&after),
                source_before == source_after,
                fixture.private_index_removed(),
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[derive(Clone, Copy, Debug)]
enum BindingChange {
    AliasAfterEntryStatus,
    DetachedAfterReference,
    AliasAfterReset,
}

fn optional_native_value(path: &Path, arguments: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(arguments)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .unwrap();
    match output.status.code() {
        Some(0) => Some(String::from_utf8(output.stdout).unwrap().trim().to_owned()),
        Some(1) => None,
        _ => panic!("cannot observe fixture binding {arguments:?}: {output:?}"),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct BindingState {
    material: State,
    symbolic_head: Option<String>,
    original_ref: Option<String>,
    alias_ref: Option<String>,
}

fn binding_state(path: &Path, original: &str, alias: &str) -> BindingState {
    let refs = git(path, &["show-ref", "--heads"]);
    let ref_value = |expected: &str| {
        refs.lines().find_map(|line| {
            let (oid, name) = line.split_once(' ')?;
            (name == expected).then(|| oid.to_owned())
        })
    };
    BindingState {
        material: state(path),
        symbolic_head: optional_native_value(path, &["symbolic-ref", "--quiet", "HEAD"]),
        original_ref: ref_value(original),
        alias_ref: ref_value(alias),
    }
}

struct BindingAfterNative {
    native: Arc<dyn CommandExecutor>,
    change: BindingChange,
    original: String,
    alias: String,
    once: AtomicBool,
    resets: AtomicUsize,
    reference_updates: AtomicUsize,
    captured: Mutex<Option<BindingState>>,
}

impl CommandExecutor for BindingAfterNative {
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
            .any(|args| args[0] == "update-ref" && args[1] == self.original.as_str());
        let entry_status = arguments.windows(3).any(|args| {
            args[0] == "status" && args[1] == "--porcelain=v2" && args[2] == "--branch"
        });
        let reset = arguments
            .windows(2)
            .any(|args| args[0] == "reset" && args[1] == "--hard");
        if reset {
            self.resets.fetch_add(1, Ordering::SeqCst);
        }
        if arguments.iter().any(|arg| *arg == "update-ref") {
            self.reference_updates.fetch_add(1, Ordering::SeqCst);
        }
        let inject = match self.change {
            BindingChange::AliasAfterEntryStatus => entry_status,
            BindingChange::DetachedAfterReference => reference_update,
            BindingChange::AliasAfterReset => reset,
        };
        let output = self.native.output(command, input, timeout, lease)?;
        if inject && output.status.success() && self.once.swap(false, Ordering::SeqCst) {
            let oid = git(&path, &["rev-parse", "HEAD"]);
            match self.change {
                BindingChange::DetachedAfterReference => {
                    git(&path, &["update-ref", "--no-deref", "HEAD", &oid]);
                }
                BindingChange::AliasAfterEntryStatus | BindingChange::AliasAfterReset => {
                    git(&path, &["update-ref", &self.alias, &oid]);
                    git(&path, &["symbolic-ref", "HEAD", &self.alias]);
                }
            }
            *self.captured.lock().unwrap() =
                Some(binding_state(&path, &self.original, &self.alias));
        }
        Ok(output)
    }
}

fn is_binding_failure(result: &Result<String, GitMaterialError>) -> bool {
    match result {
        Err(error) => match error.root_failure() {
            GitMaterialError::WorkspaceIdentityMismatch(detail)
            | GitMaterialError::ReadFailed(detail)
            | GitMaterialError::BasisChanged(detail) => !detail.trim().is_empty(),
            _ => false,
        },
        Ok(_) => false,
    }
}

#[test]
fn install_and_seal_reject_same_oid_binding_changes_and_recover_only_with_explicit_new_basis() {
    let mut failures = Vec::new();
    for (consumer, change) in [
        (Consumer::Install, BindingChange::AliasAfterEntryStatus),
        (Consumer::Seal, BindingChange::AliasAfterEntryStatus),
        (Consumer::Install, BindingChange::DetachedAfterReference),
        (Consumer::Seal, BindingChange::DetachedAfterReference),
        (Consumer::Install, BindingChange::AliasAfterReset),
        (Consumer::Seal, BindingChange::AliasAfterReset),
    ] {
        let fixture = Fixture::new();
        let source_before = checkout_snapshot(&fixture.source);
        let original = git(&fixture.workspace, &["symbolic-ref", "HEAD"]);
        let alias = format!("{original}-same-oid-alias");
        let executor = Arc::new(BindingAfterNative {
            native: crate::control_plane::process::command_executor(),
            change,
            original: original.clone(),
            alias: alias.clone(),
            once: AtomicBool::new(true),
            resets: AtomicUsize::new(0),
            reference_updates: AtomicUsize::new(0),
            captured: Mutex::new(None),
        });
        let session = test_session().with_executor(executor.clone());
        let result = fixture.call(consumer, &session);
        let after = binding_state(&fixture.workspace, &original, &alias);
        let source_after = checkout_snapshot(&fixture.source);
        let material_after = test_session().read_material(&fixture.workspace);
        let observation_after = test_session().observe(&fixture.workspace);
        let preserved = executor.captured.lock().unwrap().as_ref() == Some(&after);
        let injected = !executor.once.load(Ordering::SeqCst);
        let resets = executor.resets.load(Ordering::SeqCst);
        let reference_updates = executor.reference_updates.load(Ordering::SeqCst);
        let private_clean = fixture.private_index_removed();
        let entry_drift = matches!(change, BindingChange::AliasAfterEntryStatus);
        let expected_effect_head = if entry_drift {
            &fixture.head
        } else {
            &fixture.commit
        };
        let (expected_binding, expected_alias, expected_resets) = match change {
            BindingChange::AliasAfterEntryStatus => (Some(&alias), Some(&fixture.head), 0),
            BindingChange::DetachedAfterReference => (None, None, 0),
            BindingChange::AliasAfterReset => (Some(&alias), Some(&fixture.commit), 1),
        };
        let observed_binding = after.symbolic_head.as_ref() == expected_binding
            && after.alias_ref.as_ref() == expected_alias
            && after.original_ref.as_ref() == Some(expected_effect_head);

        git(&fixture.workspace, &["symbolic-ref", "HEAD", &original]);
        let restored = binding_state(&fixture.workspace, &original, &alias);
        let reobserved = test_session().verify_workspace_for(
            &fixture.source,
            WORKSPACE_ID,
            WorkspaceUse::SettledMaterial,
        );
        let old_request = fixture.call(consumer, &session);
        let after_old_request = binding_state(&fixture.workspace, &original, &alias);
        let old_resets = executor.resets.load(Ordering::SeqCst);
        let original_request_semantics = if entry_drift {
            old_request
                .as_ref()
                .is_ok_and(|commit| commit == &fixture.commit)
                && after_old_request.symbolic_head.as_ref() == Some(&original)
                && after_old_request.original_ref.as_ref() == Some(&fixture.commit)
                && after_old_request.alias_ref.as_ref() == expected_alias
                && old_resets == resets + 1
        } else {
            is_binding_failure(&old_request)
                && restored == after_old_request
                && old_resets == resets
        };
        let fresh_head = git(&fixture.workspace, &["rev-parse", "HEAD"]);
        let fresh_fingerprint = test_session().material_fingerprint(&fixture.workspace);
        let explicit_new_request = || {
            let fingerprint = fresh_fingerprint.as_ref().map_err(|error| error.clone())?;
            match consumer {
                Consumer::Install => {
                    session.install_accept_commit(&fixture.workspace, &fresh_head, &fixture.commit)
                }
                Consumer::Seal => session.seal_accept_material(
                    &fixture.workspace,
                    &fresh_head,
                    fingerprint,
                    &fixture.commit,
                    &fixture.temporary_index,
                ),
                Consumer::Snapshot => unreachable!("only install and seal bind a managed ref"),
            }
        };
        let new_request = explicit_new_request();
        let repeated_request = explicit_new_request();
        let final_state = binding_state(&fixture.workspace, &original, &alias);
        let final_material = test_session().read_material(&fixture.workspace);
        let final_observation = test_session().observe(&fixture.workspace);
        let final_fingerprint = test_session().material_fingerprint(&fixture.workspace);
        if !(is_binding_failure(&result)
            && injected
            && preserved
            && observed_binding
            && resets == expected_resets
            && (!entry_drift || reference_updates == 0)
            && private_clean
            && source_before == source_after
            && material_after.as_ref().is_ok_and(|material| {
                material.head.as_deref() == Some(expected_effect_head.as_str())
                    && material.operation == GitWorktreeOperation::None
            })
            && observation_after
                .as_ref()
                .is_ok_and(|observation| !observation.dirty())
            && reobserved.is_ok()
            && original_request_semantics
            && fresh_head == fixture.commit
            && new_request.is_ok()
            && repeated_request.is_ok()
            && final_state.symbolic_head.as_ref() == Some(&original)
            && final_state.original_ref.as_ref() == Some(&fixture.commit)
            && final_state.alias_ref.as_ref() == expected_alias
            && final_material.as_ref().is_ok_and(|material| {
                material.head.as_deref() == Some(fixture.commit.as_str())
                    && material.operation == GitWorktreeOperation::None
            })
            && final_observation
                .as_ref()
                .is_ok_and(|observation| !observation.dirty())
            && fresh_fingerprint.as_ref().ok() == final_fingerprint.as_ref().ok()
            && fixture.private_index_removed()
            && checkout_snapshot(&fixture.source) == source_before)
        {
            failures.push(format!(
                "{consumer:?}/{change:?}: result={result:?}; injected={injected}; \
                 preserved={preserved}; state={after:?}; source_preserved={}; \
                 material={material_after:?}; resets={resets}; reference_updates={reference_updates}; private_clean={private_clean}; \
                 reobserved={reobserved:?}; old_request={old_request:?}; old_preserved={}; \
                 old_resets={old_resets}; fresh_head={fresh_head}; fresh_fingerprint={fresh_fingerprint:?}; \
                 new_request={new_request:?}; repeated={repeated_request:?}; final={final_state:?}; \
                 final_material={final_material:?}; final_fingerprint={final_fingerprint:?}",
                source_before == source_after,
                restored == after_old_request,
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
