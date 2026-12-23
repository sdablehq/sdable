use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

static APP_CALLS: AtomicUsize = AtomicUsize::new(0);

pub(super) fn launch(root: &Path, phase: &str, resources: &Path) {
    let shell = root.join("shell");
    fs::write(
        &shell,
        r#"#!/bin/sh
cd "$(dirname "$0")"
echo batch >> calls
shift 3
echo "$*" >> targets
for command in "$@"; do
    path=
    if [ -f "./$command" ]; then path="$PWD/$command"; fi
    printf '\036SDABLE_EXECUTABLE=%s=%s\n' "$command" "$path"
done
"#,
    )
    .unwrap();
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
    if phase == "first-stop" {
        for (name, exit) in [("codex", 0), ("claude", 1)] {
            let path = root.join(name);
            fs::write(&path,format!("#!/bin/sh\necho {name} >> \"$(dirname \"$0\")/calls\"\necho 'fixture 1.0'\nexit {exit}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::write(root.parent().unwrap().join("held"), "").unwrap();
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--agent-upgrade", phase])
        .arg(root)
        .env("SDABLE_TEST_RESOURCES", resources)
        .env("SHELL", &shell)
        .status()
        .unwrap();
    if phase == "first-stop" {
        fs::remove_file(root.parent().unwrap().join("held")).unwrap();
        assert_eq!(status.code(), Some(73));
    } else {
        assert!(status.success(), "{phase}: {status}");
    }
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, phase: &str) {
    agents::TEST_CODEX_APP_LOOKUP
        .set(|| {
            APP_CALLS.fetch_add(1, Ordering::Relaxed);
            Ok(None)
        })
        .unwrap();
    let state = app.state::<RegistryState>();
    task_supervisor::install(app);
    let owner = task_supervisor::supervisor(app).unwrap();
    let configuration = || agent_connection::get_agent_configuration(state.clone()).unwrap();
    if phase == "first-stop" {
        let peer = root.join("local");
        fs::write(root.join("peer.mjs"), include_str!("sends/peer.mjs")).unwrap();
        fs::write(
            &peer,
            r#"#!/bin/sh
cd "$(dirname "$0")"
echo "$1:$REVISION" >> launch
exec "$SDABLE_TEST_NODE" peer.mjs "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(&peer, fs::Permissions::from_mode(0o755)).unwrap();
        agent_connection::set_custom_agents(
            state.clone(),
            vec![agents::CustomAgentDefinition {
                id: "local".into(),
                name: "Local".into(),
                program: peer,
                args: vec!["selected".into()],
                env: std::collections::BTreeMap::from([("REVISION".into(), "B".into())]),
            }],
            configuration().revision.unwrap(),
        )
        .unwrap();
    }
    let path = &state.agent_connection_first_discovery_path;
    let persisted = || serde_json::from_slice::<Value>(&fs::read(path).unwrap()).unwrap();
    let sdk = || {
        fs::read_to_string(root.parent().unwrap().join("cursor.calls"))
            .unwrap()
            .lines()
            .filter(|l| *l == "--version")
            .count()
    };
    let initial = sdk();
    let mounted = || {
        drive(
            app,
            agent_availability::discover_agent_connection_sources(app.clone(), state.clone()),
        )
        .unwrap()
    };
    if phase == "first-missing" {
        drive(
            app,
            crate::commands::node_runtime::select_node_runtime(
                app.clone(),
                state.clone(),
                Some(root.join("absent").display().to_string()),
            ),
        )
        .unwrap();
    }
    agent_availability::after_ready(app).unwrap();
    mounted();
    mounted();
    if phase == "first-stop" {
        drive(app, async {
            while sdk() == initial || persisted()["settled"].as_array().unwrap().len() < 4 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
    } else {
        assert!(
            drive(
                app,
                owner.wait_settled(Instant::now() + Duration::from_secs(15), false)
            )
            .unwrap()
        );
        mounted();
        assert!(
            drive(
                app,
                owner.wait_settled(Instant::now() + Duration::from_secs(15), false)
            )
            .unwrap()
        );
    }
    let schedule = persisted();
    let trace = fs::read_to_string(root.join("calls")).unwrap();
    let app_calls = APP_CALLS.load(Ordering::Relaxed);
    let layers = serde_json::to_value(
        drive(app, agent_connection::get_agent_catalog(state.clone())).unwrap(),
    )
    .unwrap();
    let option = |agent: &str| {
        layers["connectionLayers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["adapter"] == agent)
            .unwrap()["availability"]["options"][0]
            .clone()
    };
    let mixed = phase == "first-stop" || phase == "first-resume";
    let targets = fs::read_to_string(root.join("targets")).unwrap();
    let launch = || fs::read_to_string(root.join("launch")).unwrap_or_default();
    print_record(
        "sourceTargets",
        json!({"phase":phase,"shell":targets,"custom":configuration().custom_agents,"launch":launch(),"options":layers["connectionLayers"].as_array().unwrap().iter().map(|row|json!([row["adapter"],row["availability"]["options"]])).collect::<Vec<_>>() }),
    );
    assert!(launch().is_empty());
    assert_eq!(targets.lines().count(), 1);
    assert_eq!(
        targets
            .split_whitespace()
            .collect::<std::collections::BTreeSet<_>>(),
        ["claude", "codex", "opencode"].into()
    );
    print_record(
        "firstVisit",
        json!({"phase":phase,"settled":schedule["settled"],"completed":schedule["completed"],"commands":trace,"appLookups":app_calls,"sdkThisProcess":sdk()-initial,"claudeError":option("claude")["diagnostic"].is_object(),"codexFound":option("codex")["available"]}),
    );
    assert_eq!(trace.lines().filter(|v| *v == "batch").count(), 1);
    assert_eq!(trace.lines().count(), if mixed { 3 } else { 1 });
    assert_eq!(
        app_calls,
        usize::from(matches!(phase, "first-stop" | "first-missing"))
    );
    assert_eq!(sdk() - initial, usize::from(mixed));
    if phase == "first-stop" {
        assert_eq!(schedule["completed"], false);
        assert_eq!(option("codex")["available"], true);
        assert!(option("claude")["diagnostic"].is_object());
        assert_eq!(option("opencode")["available"], false);
        assert_eq!(schedule["settled"].as_array().unwrap().len(), 4);
        std::process::exit(73)
    }
    assert_eq!(schedule["completed"], true);
    assert_eq!(schedule["settled"].as_array().unwrap().len(), 5);
    if phase == "first-resume" {
        let check = |adapter: &str, option: &str| {
            drive(
                app,
                agent_availability::check_agent_runtime(
                    app.clone(),
                    state.clone(),
                    adapter.into(),
                    Some(option.into()),
                ),
            )
            .unwrap();
            revisions::settle(app);
        };
        check("codex", "codex-app");
        assert_eq!(APP_CALLS.load(Ordering::Relaxed), 1);
        assert_eq!(fs::read_to_string(root.join("calls")).unwrap(), trace);
        assert_eq!(
            configuration().runtime_selection("codex").unwrap(),
            "codex-cli"
        );
        check("codex", "codex-cli");
        let explicit = fs::read_to_string(root.join("calls")).unwrap();
        assert_eq!(&explicit[trace.len()..], "batch\ncodex\n");
        check("local", "custom-acp");
        assert!(launch().is_empty());
        drive(
            app,
            agent_connection::prepare_agent_target(app.clone(), state.clone(), "local".into()),
        )
        .unwrap();
        revisions::settle(app);
        assert!(launch().starts_with("selected:B\n"));
        assert_eq!(fs::read_to_string(root.join("calls")).unwrap(), explicit);
        print_record(
            "explicitChecks",
            json!({"selected":configuration().runtime_selection("codex"),"appLookups":APP_CALLS.load(Ordering::Relaxed),"commands":explicit,"targets":fs::read_to_string(root.join("targets")).unwrap(),"customLaunch":launch(),"wire":fs::read_to_string(root.join("wire")).unwrap()}),
        );
    }
    if !mixed {
        assert!(
            state
                .agent_availability_confirmations
                .verified()
                .unwrap()
                .entries
                .is_empty()
        );
    }
}
