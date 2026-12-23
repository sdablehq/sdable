use super::*;

fn check_warning<'a>(
    catalog: &'a Value,
    root: &Path,
    adapter: &str,
    method: &str,
    detail: &str,
) -> &'a str {
    let issue = warning(catalog, adapter);
    let data = &issue["diagnostic"]["data"];
    let id = data["errorId"].as_str().unwrap();
    let context = &data["context"];
    let acp = &context["acp"];
    assert_eq!(catalog["modelDiscovery"][adapter]["state"], "failed");
    assert_eq!(
        catalog["modelDiscoveryDiagnostics"][adapter]["data"]["errorId"],
        id
    );
    assert_eq!(issue["stage"], "protocol");
    assert!(issue["detail"].as_str().unwrap().contains(detail));
    assert_eq!(context["agent"], adapter);
    assert_eq!(context["runtime"], "custom-acp");
    assert_eq!(context["agentConnectionStage"], "protocol");
    assert_eq!(acp["method"], method);
    assert_eq!(acp["provider"], "Custom");
    assert_eq!(acp["phase"], "response");
    assert_eq!(acp["providerSessionId"], "catalog");
    let request = fs::read_to_string(root.join("catalog.requests"))
        .unwrap()
        .lines()
        .rev()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|frame| frame["method"] == method)
        .unwrap();
    assert!(request["id"].is_number());
    assert_eq!(acp["requestId"], request["id"]);
    if root.join("switch").exists() {
        assert_eq!(acp["rpcError"]["code"], -32042);
        assert_eq!(acp["rpcError"]["message"], detail);
    }
    let raw = crate::runtime_log::host_diagnostics::read(None);
    assert!(raw.error.is_none() && !raw.has_more);
    let entries = raw
        .content
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|entry| entry["data"]["errorId"] == id)
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0]["kind"], "agentConnectionObservation");
    assert_eq!(entries[0]["component"], "agentModelDiscovery");
    assert_eq!(entries[0]["data"]["context"]["acp"], *acp);
    id
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, step: &str) {
    let (detail, export) = match step {
        "bad-options" => ("select.options", Some("SDABLE_TEST_MALFORMED_LAYER")),
        "missing" => ("catalog omitted model options", None),
        "empty" => (
            "catalog returned no models",
            Some("SDABLE_TEST_EMPTY_LAYER"),
        ),
        "switch" => (
            "catalog model switch refused",
            Some("SDABLE_TEST_SWITCH_LAYER"),
        ),
        "invalid" => (
            "session/set_config_option did not return configOptions",
            None,
        ),
        _ => panic!("unknown catalog step {step}"),
    };
    let switching = matches!(step, "switch" | "invalid");
    let method = if switching {
        "session/set_config_option"
    } else {
        "session/new"
    };
    let malformed = step == "bad-options";
    let (adapter, name) = if malformed {
        ("malformed", "Malformed")
    } else {
        ("catalog-local", "Catalog Local")
    };
    let events = observe_diagnostics(app);
    let state = app.state::<RegistryState>();
    seed_catalog(&state, root, adapter, name);
    let bad = root.join(step);
    fs::write(&bad, "").unwrap();
    let projects = || {
        projections_and_capture::list_projects(state.clone())
            .unwrap()
            .len()
    };
    let before = projects();
    let calls = |name: &str| fs::read_to_string(root.join(format!("{name}.calls"))).unwrap();
    let refresh =
        || agent_model_discovery::refresh_agent_models(app.clone(), state.clone(), adapter.into());
    agent_model_discovery::start_connections(app.clone());
    let failed = settled_catalog(app);
    if let Some(path) = export.and_then(std::env::var_os) {
        fs::write(path, serde_json::to_vec(&failed).unwrap()).unwrap();
    }
    let healthy = calls("opencode");
    let isolated = |snapshot: &Value, id: &str| {
        assert_eq!(calls("opencode"), healthy);
        assert_eq!(snapshot["modelDiscovery"]["opencode"]["state"], "ready");
        assert_eq!(snapshot["conversationAvailable"]["opencode"], true);
        assert!(warning(snapshot, "opencode").is_null());
        assert_eq!(projects(), before);
        assert!(projections_and_capture::get_startup_diagnostics(app.state()).is_empty());
        assert!(events.lock().unwrap().is_empty());
        let display = projections_and_capture::read_host_diagnostics(None).unwrap();
        assert!(display.error.is_none() && !display.has_more);
        assert!(!display.content.contains(id) && !display.content.contains(detail));
    };
    assert_eq!(
        healthy,
        "initialize\ninitialize\nsession/new\nsession/close\nmodels\n"
    );
    assert_eq!(
        calls(adapter),
        if switching {
            "initialize\ninitialize\nsession/new\nsession/set_config_option\nsession/close\n"
        } else {
            "initialize\ninitialize\nsession/new\nsession/close\n"
        }
    );
    let id = check_warning(&failed, root, adapter, method, detail);
    isolated(&failed, id);
    print_record(
        if malformed {
            "catalogMalformedOptions"
        } else {
            "catalogLocalOptions"
        },
        json!({"step":step,
            "warning":warning(&failed,adapter),"id":id,"calls":calls(adapter),
            "openCode":healthy,"projects":before,"global":0
        }),
    );
    let crate::response::CommandError::Failure(retry) = drive(app, refresh()).unwrap_err() else {
        panic!("expected catalog failure for {step}")
    };
    let refused = settled_catalog(app);
    let retry_id = check_warning(&refused, root, adapter, method, detail);
    assert_ne!(id, retry_id);
    assert_eq!(retry.error_id(), Some(retry_id));
    assert_eq!(retry.context["agentConnectionStage"], "protocol");
    assert_eq!(
        retry.context["acp"],
        warning(&refused, adapter)["diagnostic"]["data"]["context"]["acp"]
    );
    isolated(&refused, retry_id);
    fs::remove_file(&bad).unwrap();
    drive(app, refresh()).unwrap();
    let ready = settled_catalog(app);
    assert_eq!(ready["modelDiscovery"][adapter]["state"], "ready");
    assert_eq!(ready["entries"][adapter]["models"][0]["name"], "Base");
    if !malformed {
        assert_eq!(ready["entries"][adapter]["models"][1]["name"], "Second");
    }
    assert_eq!(ready["conversationAvailable"][adapter], true);
    assert!(warning(&ready, adapter).is_null());
    assert!(ready["modelDiscoveryDiagnostics"][adapter].is_null());
    isolated(&ready, retry_id);
    print_record(
        if malformed {
            "catalogMalformedRetry"
        } else {
            "catalogLocalRetry"
        },
        json!({"step":step,
            "retryId":retry_id,"models":ready["modelDiscovery"],"calls":calls(adapter),"global":0
        }),
    );
    fs::write(&bad, "").unwrap();
    fs::write(root.join("refuse-close"), "").unwrap();
    let crate::response::CommandError::Failure(error) = drive(app, refresh()).unwrap_err() else {
        panic!("expected independent cleanup failure")
    };
    let combined = settled_catalog(app);
    let global = error.error_id().unwrap();
    let data = error.diagnostic_data();
    let cleanup = &data["handlingErrors"][0]["data"];
    assert_eq!(error.context["acp"]["method"], method);
    assert!(error.technical_detail.contains(detail), "{error:?}");
    assert_eq!(error.context["agent"], adapter);
    assert_eq!(error.context["runtime"], "custom-acp");
    assert_eq!(cleanup["context"]["acp"]["method"], "session/close");
    assert!(
        cleanup["technicalDetail"]
            .as_str()
            .unwrap()
            .contains("catalog close refused")
    );
    assert_ne!(cleanup["errorId"].as_str().unwrap(), global);
    assert_eq!(
        combined["modelDiscoveryDiagnostics"][adapter]["data"]["errorId"],
        global
    );
    assert!(warning(&combined, adapter).is_null());
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|event| event.contains(global))
    );
    assert!(
        projections_and_capture::get_startup_diagnostics(app.state())
            .iter()
            .any(|d| d.id == global)
    );
    assert!(
        projections_and_capture::read_host_diagnostics(None)
            .unwrap()
            .content
            .contains(global)
    );
    assert_eq!(calls("opencode"), healthy);
    print_record(
        if malformed {
            "catalogMalformedCleanup"
        } else {
            "catalogLocalCleanup"
        },
        json!({"step":step,
            "global":global,"context":error.context,"cleanup":cleanup,"calls":calls(adapter)
        }),
    );
}
