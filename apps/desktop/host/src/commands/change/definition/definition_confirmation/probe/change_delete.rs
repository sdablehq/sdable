use super::*;
use crate::response::AppResponse;
use sdable_core::authority::{
    ChangeRecord,
    cleanup::{CleanupKind, CleanupProgress},
};

#[derive(Serialize, Deserialize)]
struct Retry {
    id: ChangeId,
    revision: u64,
    path: PathBuf,
    hook: PathBuf,
    branch: String,
    key: String,
}

fn create_running(state: &RegistryState, fixture: &Fixture, tag: &str) -> ChangeRecord {
    super::work_round_start::running_with_preparation(state, fixture, tag, None, true)
}

fn invoke(
    app: &tauri::AppHandle,
    project: &ProjectId,
    id: &ChangeId,
    revision: u64,
) -> crate::response::ResponseEnvelope {
    match tauri::async_runtime::block_on(crate::commands::change_draft::delete_change(
        app.clone(),
        project.as_str().into(),
        id.as_str().into(),
        revision,
        OutputLocale::EnUs,
    )) {
        AppResponse::Completed(response) => response,
        response => panic!("unexpected Delete response: {response:?}"),
    }
}

fn change_and_progress(
    state: &RegistryState,
    project: &ProjectId,
    id: &ChangeId,
    key: &str,
) -> (ChangeRecord, CleanupProgress) {
    let record = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.change(project, id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    let registered = state
        .registry
        .lock()
        .unwrap()
        .projects()
        .iter()
        .find(|record| &record.id == project)
        .unwrap()
        .clone();
    let database = sdable_core::project_storage::ProjectDataPaths::for_project(&registered)
        .unwrap()
        .database;
    let progress =
        sdable_core::authority_storage::AuthorityReader::open_project(&database, project)
            .unwrap()
            .cleanup_request(key)
            .unwrap()
            .expect("durable Delete request");
    (record, progress)
}

fn workspace(state: &RegistryState, fixture: &Fixture, change: &ChangeRecord) -> PathBuf {
    state
        .git
        .execute_sync(|git| {
            git.execution_workspace_directory(
                &fixture.project.source_path,
                change.workspace.id.as_ref().unwrap().as_str(),
            )
            .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap()
}

fn outdated_preview(state: &RegistryState, change: &ChangeRecord, path: &Path) -> PathBuf {
    let project = &change.project_id;
    let attempt = change.attempt_id.as_ref().unwrap();
    let (service, basis) = state.runtime.update_store(project, |store| {
        use sdable_core::runtime::{ChangeRuntimeSelection, ProjectServiceConfiguration};
        let config: ProjectServiceConfiguration = serde_json::from_value(json!({
            "formatVersion":1, "name":"Old Preview", "bundle":{"id":"web","version":"0.0.1","digest":"a".repeat(64)},
            "configuration":{"legacyField":true}, "presentation":"embeddedWeb", "timeoutSeconds":120
        }))?;
        let service = store.create_service(project.clone(), config)?;
        store.set_selection(ChangeRuntimeSelection {
            project_id: project.clone(), change_id: change.id.clone(),
            inherit_project_defaults: false, selected_service_ids: vec![service.id.clone()],
            revision: 1, updated_at_ms: 1,
        })?;
        let basis = store.create_runtime_basis(project, &change.id, attempt.clone(), Some("old-node".into()), 1)?;
        let mut current = service.configuration.clone();
        current.bundle.version = "0.0.2".into();
        current.bundle.digest = "b".repeat(64);
        current.configuration = json!({"currentField":true});
        let newer = store.update_service_configuration(project.clone(), service.id.clone(), current, service.revision)?;
        assert!(newer.revision > service.revision);
        assert_eq!(basis.effective_services[0].revision, service.revision);
        Ok((service, basis))
    }).unwrap();
    let mut binding: sdable_core::runtime::AttemptServiceBinding = serde_json::from_value(json!({
        "projectId":project, "changeId":change.id, "attemptId":attempt,
        "serviceId":service.id, "runtimeRevision":basis.runtime_revision, "runtimeBasisDigest":basis.digest,
        "runtimeInstanceName":"delete-preview", "worktreePath":path, "state":"ready",
        "preview":{"capabilities":{"expand":false},"kind":"web","state":"ready","presentation":"embeddedWeb"}
    })).unwrap();
    let root = state.project_preview_runtime(&change.project_id).unwrap();
    binding.orchestration_directory = Some(root.join("retired-configuration"));
    let scope = crate::service_bundle::resource_scope(&root, &binding);
    let ticket = crate::resource_owner::prepare(scope.clone()).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .arg("--sdable-resource-cli")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    serde_json::to_writer(
        child.stdin.take().unwrap(),
        &json!({
            "protocolVersion": 1, "action": "spawnProcess", "ticket": ticket,
            "command": "exec /bin/sleep 120", "cwd": path,
            "env": [["PATH","/usr/bin:/bin"]], "logPath": scope.run_directory.join("service.log")
        }),
    )
    .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        crate::resource_owner::observe(&ticket)
            .unwrap()
            .process
            .is_some()
    );
    state
        .runtime
        .update_store(&change.project_id, |store| {
            store.put_binding(binding);
            Ok(())
        })
        .unwrap();
    scope.run_directory
}

fn confirm_membership(
    fixture: &Fixture,
    target: &ChangeId,
    successor: &ChangeId,
) -> sdable_core::initiative_plan::Initiative {
    use sdable_core::initiative_plan::{
        InitiativeConfirmation, InitiativeConfirmationMember, InitiativeMemberInput,
        InitiativeMemberRequest, InitiativePlanCreate, InitiativePlanRepository,
        InitiativePlanTarget,
    };
    let repository =
        InitiativePlanRepository::open(&fixture.database, &fixture.project.id).unwrap();
    let member = |id: &ChangeId, depends_on| InitiativeMemberRequest {
        member: InitiativeMemberInput::Change {
            change_id: id.as_str().to_owned(),
        },
        depends_on,
    };
    let draft = repository
        .create_draft(InitiativePlanCreate {
            request_id: "delete-membership:draft",
            title: "Delete membership probe",
            description: "The remaining member depends directly on the deleted member",
            target: &InitiativePlanTarget::Create,
            destination_ref: "main",
            base_commit: &fixture.commit,
            members: &[
                member(target, vec![]),
                member(successor, vec![target.as_str().to_owned()]),
            ],
            source_session: None,
        })
        .unwrap();
    let version = draft.current.as_ref().unwrap();
    repository
        .confirm_initiative(InitiativeConfirmation {
            command_id: "delete-membership:confirm",
            initiative_plan_id: &draft.initiative_id,
            version_id: &version.version_id,
            fingerprint: &version.fingerprint,
            resolved: &[target, successor].map(|id| InitiativeConfirmationMember {
                member_key: id.as_str().to_owned(),
                change_id: id.as_str().to_owned(),
            }),
            skipped: &[],
        })
        .unwrap()
}

pub(super) fn membership(app: &tauri::AppHandle, root: &Path, _node: &Path) {
    crate::control_plane::task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, root);
    let project = &fixture.project.id;
    let change = create_running(&state, &fixture, "Delete initiative member");
    let peer = create_running(&state, &fixture, "Retain successor");
    let initiative = confirm_membership(&fixture, &change.id, &peer.id);
    let response = invoke(app, project, &change.id, change.revision);
    assert_eq!(response.code, crate::i18n::CODE_OK, "{response:?}");
    let key =
        CleanupProgress::request_key(project, &change.id, change.revision, CleanupKind::Delete);
    let (retired, progress) = change_and_progress(&state, project, &change.id, &key);
    assert_eq!(retired.stage, Stage::Cancelled);
    assert!(progress.result.is_some());
    let initiatives =
        sdable_core::initiative_plan::InitiativePlanRepository::open(&fixture.database, project)
            .unwrap();
    let after = initiatives
        .read_initiative(&initiative.initiative_id)
        .unwrap();
    assert_eq!(after.members.len(), 1);
    assert_eq!(after.members[0].change_id, peer.id.as_str());
    assert!(after.members[0].depends_on.is_empty());
    assert_eq!(after.versions, initiative.versions);
    assert_eq!(after.current_version, initiative.current_version);
    let membership = initiatives
        .initiative_for_change(change.id.as_str())
        .unwrap();
    assert_eq!(membership, None);
    print_record(
        "delete_unlinked_initiative",
        json!({"stage":retired.stage,"membership":membership,"members":after.members,
            "retainedVersion":after.current_version}),
    );

    let independent = create_running(&state, &fixture, "Delete without initiative");
    assert_eq!(
        initiatives
            .initiative_for_change(independent.id.as_str())
            .unwrap(),
        None
    );
    let response = invoke(app, project, &independent.id, independent.revision);
    assert_eq!(response.code, crate::i18n::CODE_OK, "{response:?}");
    let key = CleanupProgress::request_key(
        project,
        &independent.id,
        independent.revision,
        CleanupKind::Delete,
    );
    let (retired, progress) = change_and_progress(&state, project, &independent.id, &key);
    assert_eq!(retired.stage, Stage::Cancelled);
    assert!(progress.result.is_some());
    assert_eq!(
        initiatives
            .read_initiative(&initiative.initiative_id)
            .unwrap(),
        after
    );
    print_record("delete_without_initiative", json!({"stage":retired.stage}));
}

pub(super) fn delete(app: &tauri::AppHandle, root: &Path, _node: &Path) {
    crate::control_plane::task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, root);
    let project = &fixture.project.id;
    let source = &fixture.project.source_path;
    let change = create_running(&state, &fixture, "Delete with rebase and expired Preview");
    let peer = create_running(&state, &fixture, "Unrelated working directory");
    let peer_path = workspace(&state, &fixture, &peer);
    let path = workspace(&state, &fixture, &change);
    let directory = outdated_preview(&state, &change, &path);

    fs::write(path.join("conflict"), "from worktree").unwrap();
    git(&path, &["add", "conflict"]);
    git(&path, &["commit", "-m", "worktree content"]);
    fs::write(source.join("conflict"), "from main").unwrap();
    git(source, &["add", "conflict"]);
    git(source, &["commit", "-m", "source content"]);
    let source_commit = git(source, &["rev-parse", "HEAD"]);
    let rebase = Command::new("git")
        .arg("-C")
        .arg(&path)
        .args(["rebase", "main"])
        .output()
        .unwrap();
    assert!(
        !rebase.status.success(),
        "fixture must leave an unfinished rebase"
    );
    let git_dir = PathBuf::from(git(&path, &["rev-parse", "--absolute-git-dir"]));
    assert!(git_dir.join("rebase-merge").is_dir() || git_dir.join("rebase-apply").is_dir());

    let response = invoke(app, project, &change.id, change.revision);
    assert_eq!(response.code, crate::i18n::CODE_OK, "{response:?}");
    let key =
        CleanupProgress::request_key(project, &change.id, change.revision, CleanupKind::Delete);
    let (retired, progress) = change_and_progress(&state, project, &change.id, &key);
    assert_eq!(retired.stage, Stage::Cancelled);
    assert_eq!(retired.title, change.title);
    assert!(progress.result.is_some());
    assert!(!path.exists());
    assert!(!directory.exists());
    assert!(peer_path.is_dir());
    assert_eq!(git(source, &["rev-parse", "HEAD"]), source_commit);
    print_record(
        "delete_rebase_and_retired_preview",
        json!({"stage":retired.stage, "previewDirectoryRemoved":!directory.exists()}),
    );

    let retry = create_running(
        &state,
        &fixture,
        "Delete recovery after ref finalization failure",
    );
    let path = workspace(&state, &fixture, &retry);
    let branch = git(&path, &["symbolic-ref", "HEAD"]);
    let hook = source.join(".git/hooks/reference-transaction");
    fs::write(&hook, format!(
        "#!/bin/sh\n[ \"$1\" = prepared ] || exit 0\nwhile read -r old new ref; do\n  [ \"$ref\" = '{branch}' ] && exit 1\ndone\nexit 0\n"
    )).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let response = invoke(app, project, &retry.id, retry.revision);
    assert_eq!(response.code, crate::i18n::CODE_OK, "{response:?}");
    assert!(
        response.data["remainingWorkspaceFailure"]["code"].is_number(),
        "{response:?}"
    );
    let key = CleanupProgress::request_key(project, &retry.id, retry.revision, CleanupKind::Delete);
    let (retired, progress) = change_and_progress(&state, project, &retry.id, &key);
    assert_eq!(retired.stage, Stage::Cancelled);
    assert!(progress.result.is_some());
    assert!(
        progress.remaining_workspace_failure().is_some(),
        "{progress:?}"
    );
    assert!(progress.workspace_cleanup.is_some());
    assert!(
        !path.exists(),
        "worktree files and registration were already removed"
    );
    assert!(!git(source, &["rev-parse", &branch]).is_empty());
    fs::write(
        root.join("delete-retry.json"),
        serde_json::to_vec(&Retry {
            id: retry.id,
            revision: retry.revision,
            path,
            hook,
            branch,
            key,
        })
        .unwrap(),
    )
    .unwrap();
}

pub(super) fn reopen(app: &tauri::AppHandle, root: &Path, _node: &Path) {
    crate::control_plane::task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let retry: Retry =
        serde_json::from_slice(&fs::read(root.join("delete-retry.json")).unwrap()).unwrap();
    let project = state.registry.lock().unwrap().projects()[0].clone();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    let opened = crate::project_data::open(&project).unwrap();
    crate::project_data::activate_after_preparation(&state, &project, &lifecycle, opened).unwrap();
    lifecycle.set("Active");
    let (_, before) = change_and_progress(&state, &project.id, &retry.id, &retry.key);
    assert!(before.result.is_some());
    assert!(before.remaining_workspace_failure().is_some());
    fs::remove_file(&retry.hook).unwrap();
    let response = invoke(app, &project.id, &retry.id, retry.revision);
    assert_eq!(response.code, crate::i18n::CODE_OK, "{response:?}");
    let (retired, after) = change_and_progress(&state, &project.id, &retry.id, &retry.key);
    assert_eq!(retired.stage, Stage::Cancelled);
    assert!(after.result.is_some());
    assert!(!retry.path.exists());
    assert_eq!(after.key(), before.key());
    assert!(after.remaining_workspace_failure().is_none());
    assert_eq!(after.result, before.result);
    let result = Command::new("git")
        .arg("-C")
        .arg(&project.source_path)
        .args(["show-ref", "--verify", "--quiet", &retry.branch])
        .status()
        .unwrap();
    assert_eq!(result.code(), Some(1));
    print_record(
        "delete_replayed_after_host_restart",
        json!({"request":after.key(), "stage":retired.stage}),
    );
}
