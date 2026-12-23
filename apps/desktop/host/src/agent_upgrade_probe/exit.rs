use super::*;
use crate::commands::{app_exit, node_runtime};
use crate::control_plane::process;
use crate::startup_preparation::StartupPreparation;

fn executable(path: &Path, source: &str) {
    fs::write(path, source).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

pub(super) fn launch(root: &Path, resources: &Path) {
    let mut failures = Vec::new();
    for step in ["shell", "shell-reopen", "version", "version-reopen", "node"] {
        let dir = root.join(format!("exit-{}", step.trim_end_matches("-reopen")));
        fs::create_dir_all(&dir).unwrap();
        let shell = dir.join("shell");
        executable(
            &shell,
            r#"#!/bin/sh
cd "$(dirname "$0")"
shift 3
echo "shell $*" >> calls
if [ -f hold-shell ]; then echo $$ > pid; exec /bin/sleep 30; fi
if [ -f delay ]; then
  echo $$ > resolving
  while [ -f delay ]; do sleep 0.02; done
fi
if [ -f fail ]; then echo 'fixture shell failed' >&2; exit 17; fi
for name in "$@"; do
  path=
  if [ -f "$name" ]; then path="$PWD/$name"; fi
  printf '\036SDABLE_EXECUTABLE=%s=%s\n' "$name" "$path"
done
"#,
        );
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--agent-upgrade", &format!("exit:{step}")])
            .arg(&dir)
            .env("SDABLE_TEST_RESOURCES", resources)
            .env("SHELL", shell)
            .status()
            .unwrap();
        if !status.success() {
            failures.push((step, status));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

fn settle(app: &tauri::AppHandle) {
    let owner = task_supervisor::supervisor(app).unwrap();
    assert!(
        drive(
            app,
            owner.wait_settled(Instant::now() + Duration::from_secs(15), false)
        )
        .unwrap()
    );
}

fn option(app: &tauri::AppHandle, adapter: &str) -> Value {
    let catalog =
        serde_json::to_value(drive(app, agent_connection::get_agent_catalog(app.state())).unwrap())
            .unwrap();
    let row = catalog["connectionLayers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["adapter"] == adapter)
        .unwrap();
    row["availability"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["id"] == format!("{adapter}-cli"))
        .cloned()
        .unwrap_or(Value::Null)
}

fn change_node(app: &tauri::AppHandle, root: &Path) {
    drive(
        app,
        node_runtime::select_node_runtime(
            app.clone(),
            app.state(),
            Some(root.join("absent").display().to_string()),
        ),
    )
    .unwrap();
}

fn node_change(app: &tauri::AppHandle, root: &Path) {
    let start = |adapter: &str| {
        drive(
            app,
            agent_availability::check_agent_runtime(
                app.clone(),
                app.state(),
                adapter.into(),
                Some(format!("{adapter}-cli")),
            ),
        )
        .unwrap();
    };
    let check = |adapter: &str| {
        start(adapter);
        settle(app);
        option(app, adapter)
    };
    let program = root.join("opencode");
    executable(&program, "#!/bin/sh\necho '1.0.0'\n");
    assert_eq!(check("opencode")["available"], true);
    fs::remove_file(&program).unwrap();
    let missing = check("opencode");
    assert_eq!(missing["available"], false);
    assert_eq!(missing["checked"], true);
    assert!(missing["diagnostic"].is_null());
    fs::write(root.join("fail"), "").unwrap();
    let failure = check("claude");
    assert!(failure["diagnostic"].is_object());
    fs::remove_file(root.join("fail")).unwrap();
    fs::write(root.join("delay"), "").unwrap();
    start("codex");
    drive(app, async {
        let deadline = Instant::now() + Duration::from_secs(4);
        while !root.join("resolving").exists() {
            assert!(Instant::now() < deadline);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    let before = fs::read_to_string(root.join("calls")).unwrap();
    change_node(app, root);
    fs::remove_file(root.join("delay")).unwrap();
    settle(app);
    let after = [option(app, "opencode"), option(app, "claude")];
    let late = option(app, "codex");
    let calls = fs::read_to_string(root.join("calls")).unwrap();
    print_record(
        "shellAfterNodeChange",
        json!({"missing":missing,"failure":failure,"after":after,"lateShell":late,"beforeCalls":before,"afterCalls":calls}),
    );
    assert_eq!(calls, before);
    assert_eq!(after, [missing, failure]);
    assert_eq!(late["available"], false);
    assert_eq!(late["checked"], true);
    assert!(late["diagnostic"].is_null());
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, step: &str) {
    agents::TEST_CODEX_APP_LOOKUP.set(|| Ok(None)).unwrap();
    task_supervisor::install(app);
    assert!(app.manage(StartupPreparation::default()));
    if step == "node" {
        return node_change(app, root);
    }
    let state = app.state::<RegistryState>();
    let schedule = || {
        serde_json::from_slice::<Value>(
            &fs::read(&state.agent_connection_first_discovery_path).unwrap(),
        )
        .unwrap()
    };
    let calls = || fs::read_to_string(root.join("calls")).unwrap();
    let version = step.starts_with("version");
    let hold = root.join(if version {
        "hold-version"
    } else {
        "hold-shell"
    });
    if step.ends_with("-reopen") {
        fs::remove_file(hold).unwrap();
        let previous = calls();
        agent_availability::after_ready(app).unwrap();
        settle(app);
        let trace = calls();
        let resumed = trace.strip_prefix(&previous).unwrap();
        let persisted = schedule();
        let failure = option(app, "claude");
        print_record(
            "sourceRestart",
            json!({"step":step,"resumed":resumed,"schedule":persisted,"failedVersion":failure,"successfulVersion":option(app,"codex")}),
        );
        assert_eq!(persisted["completed"], true);
        assert_eq!(persisted["settled"].as_array().unwrap().len(), 5);
        assert_eq!(
            resumed.lines().next(),
            Some(if version {
                "shell claude"
            } else {
                "shell claude codex opencode"
            })
        );
        assert_eq!(trace.lines().filter(|line| *line == "codex").count(), 1);
        assert_eq!(
            trace.lines().filter(|line| *line == "claude").count(),
            if version { 2 } else { 1 }
        );
        assert!(failure["diagnostic"].is_object());
        assert_eq!(option(app, "codex")["available"], true);
        agent_availability::after_ready(app).unwrap();
        settle(app);
        assert_eq!(calls(), trace);
        return;
    }
    change_node(app, root);
    executable(
        &root.join("codex"),
        "#!/bin/sh\ncd \"$(dirname \"$0\")\"\necho codex >> calls\necho '1.0.0'\n",
    );
    executable(
        &root.join("claude"),
        r#"#!/bin/sh
cd "$(dirname "$0")"
echo claude >> calls
if [ -f hold-version ]; then echo $$ > pid; exec /bin/sleep 30; fi
echo 'real version failure' >&2
exit 17
"#,
    );
    fs::write(hold, "").unwrap();
    drive(
        app,
        agent_availability::discover_agent_connection_sources(app.clone(), state.clone()),
    )
    .unwrap();
    let pid = drive(app, async {
        let deadline = Instant::now() + Duration::from_secs(4);
        loop {
            if let Some(pid) = fs::read_to_string(root.join("pid"))
                .ok()
                .and_then(|s| s.trim().parse::<u32>().ok())
                && (!version || schedule()["settled"].as_array().unwrap().len() == 4)
            {
                break pid;
            }
            assert!(Instant::now() < deadline, "{step}: {}", schedule());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    assert!(process::active_process_ids().unwrap().contains(&pid));
    let request = state.exit_coordinator.review_exit().unwrap().0.unwrap();
    let result = drive(
        app,
        app_exit::stop_app_work_for_request(app, true, &request.request_id, false),
    )
    .unwrap();
    settle(app);
    let remaining = process::active_process_ids().unwrap();
    let persisted = schedule();
    let log = crate::runtime_log::host_diagnostics::read(None);
    let interrupted = option(app, "claude");
    let entries = state
        .agent_availability_confirmations
        .verified()
        .unwrap()
        .entries
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    print_record(
        "sourceNormalExit",
        json!({"step":step,"pid":pid,"remaining":remaining,"exit":result,"schedule":persisted,"entries":entries,"interrupted":interrupted,"calls":calls(),"sourceDiagnostics":log.content.matches("agentSourceDiscovery").count()}),
    );
    assert!(result.failures.is_empty() && result.notices.is_empty());
    assert!(remaining.is_empty());
    assert_eq!(persisted["completed"], false);
    assert_eq!(
        persisted["settled"],
        if version {
            json!([
                "codex:codex-app",
                "codex:codex-cli",
                "cursor:cursor-sdk",
                "opencode:opencode-cli"
            ])
        } else {
            json!(["codex:codex-app", "cursor:cursor-sdk"])
        }
    );
    assert_eq!(
        entries,
        if version {
            vec!["codex:codex-cli"]
        } else {
            vec![]
        }
    );
    assert!(interrupted.is_null());
    assert!(log.error.is_none() && !log.content.contains("agentSourceDiscovery"));
}
