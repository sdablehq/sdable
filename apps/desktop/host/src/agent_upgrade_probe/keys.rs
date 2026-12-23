use super::*;
use crate::commands::agent_authentication as auth;

pub(super) fn run(app: &tauri::AppHandle, root: &Path, step: &str) {
    let security = root.join("test-security");
    fs::write(
        &security,
        r#"#!/bin/sh
cd "$(dirname "$0")" || exit 3
echo "$1" >> key-calls
case "$1" in
find-generic-password) [ -f stored ] || exit 44; cat stored; exit 0;;
add-generic-password) cat > stored;;
delete-generic-password) rm -f stored;;
*) exit 2;;
esac
if [ -f hold ]; then
    touch changed
    while [ -f hold ] && kill -0 "$PPID" 2>/dev/null && [ "$PPID" != 1 ]; do sleep .03; done
fi
if [ -f reject ]; then echo "controlled credential refusal $(cat stored 2>/dev/null)" >&2; exit 5; fi
"#,
    )
    .unwrap();
    fs::set_permissions(&security, fs::Permissions::from_mode(0o755)).unwrap();
    TEST_SECURITY.set(security).unwrap();
    task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let key = root.join("stored");
    let save =
        |value: &str| auth::save_agent_api_key(state.clone(), "codex".into(), value.to_owned());
    let remove = || auth::remove_agent_api_key(state.clone(), "codex".into());
    let ready = || {
        state
            .agent_metadata
            .lock()
            .unwrap()
            .configured_entry("codex")
            .is_ok()
    };
    let durable = || {
        agents::AgentMetadataCache::load(&state.agent_metadata_path)
            .unwrap()
            .configured_entry("codex")
            .is_ok()
    };
    let observed = || {
        let inventory =
            auth::get_agent_authentication_inventory(state.clone(), "codex".into()).unwrap();
        format!(
            "{:?}",
            inventory
                .iter()
                .find(|option| option.authentication_id == "api-key")
                .unwrap()
                .state
        )
    };
    let verify = || {
        let config = state.agent_configuration.verified().unwrap();
        let mut metadata = state.agent_metadata.lock().unwrap();
        metadata
            .record_initialized_runtime(
                "codex",
                &config,
                agents::AgentRuntimeIdentity {
                    executable_path: root.join("codex"),
                    version: "1.0.0".into(),
                    version_major: Some(1),
                },
            )
            .unwrap();
        metadata.persist(&state.agent_metadata_path).unwrap();
        assert!(metadata.configured_entry("codex").is_ok());
    };
    if step == "restart" {
        assert!(fs::read_to_string(&key).unwrap().trim() == "fixture-B");
        let _ = fs::remove_file(root.join("hold"));
        agent_model_discovery::start_connections(app.clone());
        revisions::settle(app);
        drive(app, agent_connection::get_agent_catalog(app.state())).unwrap();
        print_record(
            "credentialRestart",
            json!({"verified":ready(),"connected":state.sessions.is_connected("codex"),"presence":observed()}),
        );
        assert!(!ready() && !durable() && !state.sessions.is_connected("codex"));
        assert_eq!(observed(), "Ready");
        verify();
        fs::write(root.join("reject"), "").unwrap();
        let error = drive(app, remove()).unwrap_err();
        assert!(!ready() && !durable() && !key.exists());
        assert_eq!(observed(), "Missing");
        let failure = |error| {
            let crate::response::CommandError::Failure(error) = error else {
                panic!("expected failure")
            };
            assert!(
                error
                    .technical_detail
                    .contains("controlled credential refusal")
            );
            assert!(!error.diagnostic_data().to_string().contains("fixture-"));
            json!({"errorId":error.error_id(),"detail":error.technical_detail,"presence":observed()})
        };
        let deletion = failure(error);
        let replacement = failure(drive(app, save("fixture-C")).unwrap_err());
        assert_eq!(observed(), "Ready");
        fs::remove_file(root.join("reject")).unwrap();
        drive(app, remove()).unwrap();
        assert_eq!(observed(), "Missing");
        drive(app, save("fixture-D")).unwrap();
        assert_eq!(observed(), "Ready");
        assert!(!ready() && !durable());
        assert!(
            !fs::read_to_string(&state.agent_metadata_path)
                .unwrap()
                .contains("fixture-")
        );
        print_record(
            "credentialReadback",
            json!({"delete":deletion,"save":replacement,"retry":observed(),"verified":ready()}),
        );
        verify();
        fs::remove_file(root.join("changed")).unwrap();
        fs::write(root.join("hold"), "").unwrap();
        let path = &state.agent_metadata_path;
        let backup = root.join("revoked");
        let result = drive(app, async {
            let pending = remove();
            tokio::pin!(pending);
            while !root.join("changed").exists() {
                tokio::select! {_=&mut pending=>panic!("expected pending removal"),_=tokio::time::sleep(Duration::from_millis(10))=>{}}
            }
            assert!(!durable() && !ready() && !key.exists());
            assert!(save("fixture-concurrent").await.is_err());
            fs::rename(path, &backup).unwrap();
            fs::create_dir(path).unwrap();
            fs::remove_file(root.join("hold")).unwrap();
            pending.await
        });
        fs::remove_dir(path).unwrap();
        fs::rename(backup, path).unwrap();
        let Err(crate::response::CommandError::Failure(error)) = result else {
            panic!("expected refused metadata publication")
        };
        assert_eq!(observed(), "Missing");
        assert!(!durable() && !key.exists());
        print_record(
            "credentialPostWriteFailure",
            json!({"id":error.error_id(),"presence":observed(),"verified":durable(),"stored":key.exists()}),
        );
        return;
    }
    auth::set_agent_authentication_selection(state.clone(), "codex".into(), "api-key".into())
        .unwrap();
    state.agent_availability_confirmations.verified().unwrap().commit(serde_json::from_value(json!({"entries":{"codex:codex-cli":{"command":root.join("codex"),"version":"1.0.0"}}})).unwrap()).unwrap();
    drive(app, save("fixture-A")).unwrap();
    verify();
    if step == "refuse" {
        let before = agent_connection::get_agent_configuration(state.clone()).unwrap();
        let selected = auth::set_agent_authentication_selection(
            state.clone(),
            "codex".into(),
            "api-key".into(),
        )
        .unwrap();
        assert_eq!(before.revision, selected.revision);
        assert!(ready() && durable());
        let snapshot = || {
            let entry = state
                .agent_availability_confirmations
                .verified()
                .unwrap()
                .runtime_identity(&selected, "codex")
                .unwrap();
            let node = state
                .node_runtime_configuration
                .verified()
                .unwrap()
                .selected_command()
                .unwrap()
                .to_owned();
            json!({"entry":entry.executable_path,"node":node,"verified":ready(),"durable":durable(),"key":observed(),"calls":fs::read_to_string(root.join("key-calls")).unwrap()})
        };
        let same = snapshot();
        drive(app, save("fixture-replaced")).unwrap();
        let replaced = snapshot();
        assert!(!ready() && !durable());
        verify();
        drive(app, remove()).unwrap();
        let removed = snapshot();
        assert!(!ready() && !durable());
        for next in [&replaced, &removed] {
            assert_eq!(next["entry"], same["entry"]);
            assert_eq!(next["node"], same["node"]);
        }
        print_record(
            "credentialChanges",
            json!({"repeatSelection":same,"replaced":replaced,"removed":removed}),
        );
        drive(app, save("fixture-A")).unwrap();
        verify();
        let path = &state.agent_metadata_path;
        let backup = root.join("original");
        fs::rename(path, &backup).unwrap();
        fs::create_dir(path).unwrap();
        let before = fs::read_to_string(root.join("key-calls")).unwrap();
        let errors = [
            drive(app, save("fixture-B")).unwrap_err(),
            drive(app, remove()).unwrap_err(),
        ]
        .map(|error| {
            let crate::response::CommandError::Failure(error) = error else {
                panic!("expected failure")
            };
            error.error_id().unwrap().to_string()
        });
        fs::remove_dir(path).unwrap();
        fs::rename(backup, path).unwrap();
        let unchanged = fs::read_to_string(root.join("key-calls")).unwrap() == before;
        print_record(
            "credentialRefusal",
            json!({"errors":errors,"noKeychainCalls":unchanged,"verified":ready(),"durable":durable()}),
        );
        assert!(unchanged && ready() && durable());
        assert!(fs::read_to_string(&key).unwrap().trim() == "fixture-A");
        return;
    }
    fs::write(root.join("hold"), "").unwrap();
    drive(app, async {
        let attempt = save("fixture-B");
        tokio::pin!(attempt);
        while !root.join("changed").exists() {
            tokio::select! {_=&mut attempt=>panic!("expected pending write"),_=tokio::time::sleep(Duration::from_millis(10))=>{}}
        }
        let Err(crate::response::CommandError::Failure(error)) =
            agent_connection::prepare_agent_target(app.clone(), state.clone(), "codex".into())
                .await
        else {
            panic!("expected credential operation refusal")
        };
        let blocked = error
            .technical_detail
            .contains("API key change is still in progress");
        print_record(
            "credentialInterrupted",
            json!({"verified":ready(),"durable":durable(),"concurrentBlocked":blocked}),
        );
        assert!(!durable() && !ready() && blocked);
        std::process::exit(74);
    });
}
