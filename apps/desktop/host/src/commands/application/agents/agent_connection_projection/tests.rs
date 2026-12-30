#![cfg(test)]
use super::*;

pub(super) fn ready_node() -> super::super::agent_availability::AgentNodeAvailability {
    super::super::agent_availability::AgentNodeAvailability {
        diagnostic: None,
        ready: true,
        version: Some("v22.18.0".into()),
        command: Some("/fixture/node".into()),
        detail: None,
    }
}

pub(super) fn runtime_option(id: &str, available: bool) -> agents::AgentRuntimeOptionProbe {
    agents::AgentRuntimeOptionProbe {
        executable_path: Some("/fixture/agent".into()),
        id: id.into(),
        label: id.into(),
        available,
        checked: true,
        version: available.then(|| "v1.0.0".into()),
        detail: (!available).then(|| "not found through the login shell".into()),
        diagnostic: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn project_connection_layers(
    adapter: &str,
    managed: bool,
    connector: crate::agent_connectors::AgentConnectorStatus,
    probe: Option<&agents::AgentProbe>,
    connection: AgentConnectionState,
    connection_detail: Option<String>,
    methods: Vec<crate::agent_runtime::AgentAdvertisedAuthMethod>,
) -> AgentConnectionLayers {
    super::project_connection_layers(
        adapter,
        managed,
        connector,
        probe,
        connection,
        connection_detail,
        methods,
        &ready_node(),
        vec![],
        vec![runtime_option(
            &agents::AgentConfiguration::default()
                .runtime_selection(adapter)
                .unwrap(),
            true,
        )],
        agents::authentication_inventory(adapter, probe).unwrap_or_default(),
        "account",
        &agents::AgentConfiguration::default()
            .runtime_selection(adapter)
            .unwrap(),
    )
}

pub(super) fn connector(state: &str) -> crate::agent_connectors::AgentConnectorStatus {
    crate::agent_connectors::AgentConnectorStatus {
        adapter: "codex".into(),
        state: state.into(),
        version: (state == "ready").then(|| "1.6.0".to_string()),
        detail: (state != "ready").then(|| "not usable".to_string()),
        diagnostic: None,
        support_source: None,
    }
}

fn probe(authenticated: bool, checked: bool, chat_capable: bool) -> agents::AgentProbe {
    agents::AgentProbe {
        id: "codex".into(),
        name: "Codex".into(),
        runtime_contract: "codex-app-server-acp".into(),
        state: agents::AgentProbeState::Ready,
        executable_path: Some("/fixture/codex".into()),
        version: Some("codex-cli 0.153.4".into()),
        account: None,
        account_signed_in: authenticated,
        account_authentication_checked: checked,
        account_authentication_detail: None,
        api_key_stored: false,
        authenticated,
        auth_method: Some("cli".into()),
        chat_capable,
        custom_path: false,
        detail: None,
    }
}

#[test]
fn install_layer_separates_managed_missing_from_not_required() {
    let layers = project_connection_layers(
        "codex",
        true,
        connector("notRequired"),
        None,
        AgentConnectionState::Disconnected,
        None,
        Vec::new(),
    );
    assert_eq!(layers.install.state, "missing");

    let layers = project_connection_layers(
        "cursor",
        false,
        connector("notRequired"),
        None,
        AgentConnectionState::Disconnected,
        None,
        Vec::new(),
    );
    assert_eq!(layers.install.state, "notRequired");

    for state in ["ready", "repairRequired", "missing"] {
        let layers = project_connection_layers(
            "codex",
            true,
            connector(state),
            None,
            AgentConnectionState::Disconnected,
            None,
            Vec::new(),
        );
        assert_eq!(layers.install.state, state);
    }
}

#[test]
fn authentication_layer_projects_negotiated_methods_and_recorded_state() {
    let methods = vec![crate::agent_runtime::AgentAdvertisedAuthMethod {
        id: "agent-login".into(),
        name: "Agent login".into(),
        kind: Some("agent".into()),
        requires_terminal: false,
    }];
    let layers = project_connection_layers(
        "codex",
        true,
        connector("ready"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Connected,
        None,
        methods.clone(),
    );
    assert_eq!(layers.authentication.state, "ready");
    assert_eq!(layers.authentication.methods, methods);

    let layers = project_connection_layers(
        "codex",
        true,
        connector("ready"),
        Some(&probe(false, true, true)),
        AgentConnectionState::Disconnected,
        None,
        Vec::new(),
    );
    assert_eq!(layers.authentication.state, "missing");

    let layers = project_connection_layers(
        "codex",
        true,
        connector("ready"),
        None,
        AgentConnectionState::Disconnected,
        None,
        Vec::new(),
    );
    assert_eq!(layers.authentication.state, "unknown");
    assert_eq!(layers.capability.state, "unknown");
}

#[test]
fn only_the_connection_layer_decides_connected_and_capability_stays_separate() {
    let layers = project_connection_layers(
        "codex",
        true,
        connector("ready"),
        Some(&probe(true, true, false)),
        AgentConnectionState::Connected,
        None,
        Vec::new(),
    );
    assert_eq!(layers.connection.state, "connected");
    assert_eq!(layers.capability.state, "incomplete");

    let layers = project_connection_layers(
        "codex",
        true,
        connector("repairRequired"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Failed,
        Some("initialize failed".into()),
        Vec::new(),
    );
    assert_eq!(layers.connection.state, "failed");
    assert_eq!(
        layers.connection.detail.as_deref(),
        Some("initialize failed")
    );
    assert_eq!(layers.install.state, "repairRequired");
}

#[test]
fn next_action_follows_install_then_authentication_then_connection() {
    let action = |connector_state: &str, authenticated: bool, connected: bool| {
        project_connection_layers(
            "codex",
            true,
            connector(connector_state),
            Some(&probe(authenticated, true, true)),
            if connected {
                AgentConnectionState::Connected
            } else {
                AgentConnectionState::Disconnected
            },
            None,
            Vec::new(),
        )
        .next_action
    };
    assert_eq!(
        action("missing", true, false),
        AgentConnectionNextAction::Install
    );
    assert_eq!(
        action("repairRequired", true, false),
        AgentConnectionNextAction::Repair
    );
    assert_eq!(
        action("ready", false, false),
        AgentConnectionNextAction::Authenticate
    );
    assert_eq!(
        action("ready", true, false),
        AgentConnectionNextAction::Connect
    );
    assert_eq!(action("ready", true, true), AgentConnectionNextAction::None);
    assert_eq!(
        action("ready", false, true),
        AgentConnectionNextAction::Authenticate
    );
    let unknown_connected = project_connection_layers(
        "codex",
        true,
        connector("ready"),
        Some(&probe(false, false, true)),
        AgentConnectionState::Connected,
        None,
        Vec::new(),
    );
    assert_eq!(
        unknown_connected.next_action,
        AgentConnectionNextAction::None
    );

    let layers = project_connection_layers(
        "codex",
        true,
        connector("ready"),
        Some(&probe(true, true, false)),
        AgentConnectionState::Disconnected,
        None,
        Vec::new(),
    );
    assert_eq!(layers.capability.state, "incomplete");
    assert_eq!(layers.next_action, AgentConnectionNextAction::None);

    let layers = project_connection_layers(
        "codex",
        true,
        connector("updateAvailable"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Disconnected,
        None,
        Vec::new(),
    );
    assert_eq!(layers.install.state, "updateAvailable");
    assert_eq!(layers.next_action, AgentConnectionNextAction::Connect);
    assert_eq!(
        layers.maintenance.action,
        Some(AgentConnectionMaintenanceAction::Update)
    );

    let layers = project_connection_layers(
        "codex",
        true,
        connector("updateAvailable"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Connected,
        None,
        Vec::new(),
    );
    assert_eq!(layers.next_action, AgentConnectionNextAction::None);
    assert_eq!(
        layers.maintenance.action,
        Some(AgentConnectionMaintenanceAction::Update)
    );
}

#[test]
fn unverified_or_failed_capability_observations_preserve_connect_and_retry() {
    for state in [
        agents::AgentProbeState::Detected,
        agents::AgentProbeState::Error,
        agents::AgentProbeState::Missing,
    ] {
        let mut observed = probe(true, true, false);
        observed.state = state;
        for connection in [
            AgentConnectionState::Disconnected,
            AgentConnectionState::Failed,
        ] {
            let layers = project_connection_layers(
                "codex",
                true,
                connector("ready"),
                Some(&observed),
                connection,
                None,
                Vec::new(),
            );
            assert_eq!(layers.capability.state, "unknown");
            assert_eq!(layers.next_action, AgentConnectionNextAction::Connect);
        }
    }
}

#[test]
fn an_integration_without_a_conversational_protocol_does_not_offer_connect() {
    for adapter in ["deepseek", "pi"] {
        let definition = agents::integration_definition(adapter).unwrap();
        let runtime = &definition.runtime_options[0].id;
        let authentication = &definition.authentication_options[0].id;
        let layers = super::project_connection_layers(
            adapter,
            false,
            connector("notRequired"),
            None,
            AgentConnectionState::Disconnected,
            None,
            vec![],
            &ready_node(),
            vec![],
            vec![runtime_option(runtime, true)],
            vec![agents::AgentAuthenticationOptionStatus {
                diagnostic: None,
                authentication_id: authentication.clone(),
                state: agents::AgentAuthenticationPreparationState::Ready,
                account: None,
                detail: None,
            }],
            authentication,
            runtime,
        );
        assert_eq!(layers.capability.state, "incomplete");
        assert_eq!(layers.next_action, AgentConnectionNextAction::None);
    }
}

#[test]
fn a_failed_managed_connector_offers_the_catalog_refresh_before_updating() {
    let layers = project_connection_layers(
        "codex",
        true,
        connector("ready"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Failed,
        Some("initialize failed".into()),
        Vec::new(),
    );
    assert_eq!(
        layers.maintenance.action,
        Some(AgentConnectionMaintenanceAction::RefreshUpdate)
    );
    assert_eq!(
        layers.maintenance.detail.as_deref(),
        Some("initialize failed")
    );

    let layers = project_connection_layers(
        "cursor",
        false,
        connector("notRequired"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Failed,
        Some("initialize failed".into()),
        Vec::new(),
    );
    assert_eq!(layers.maintenance.action, None);

    let layers = project_connection_layers(
        "codex",
        true,
        connector("missing"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Failed,
        None,
        Vec::new(),
    );
    assert_eq!(layers.maintenance.action, None);
    assert_eq!(layers.next_action, AgentConnectionNextAction::Install);
}

fn unavailable_node() -> super::super::agent_availability::AgentNodeAvailability {
    super::super::agent_availability::AgentNodeAvailability {
        diagnostic: None,
        ready: false,
        version: Some("v22.19.9".into()),
        command: Some("/fixture/node".into()),
        detail: Some("Node v22.19.9 is older than the required 22.20.0".into()),
    }
}

#[test]
fn an_agent_that_is_not_on_this_machine_never_offers_login_or_connection() {
    for options in [vec![], vec![runtime_option("cursor-sdk", false)]] {
        for (node, action) in [
            (unavailable_node(), AgentConnectionNextAction::Node),
            (ready_node(), AgentConnectionNextAction::Runtime),
        ] {
            let layers = super::project_connection_layers(
                "cursor",
                false,
                connector("notRequired"),
                None,
                AgentConnectionState::Disconnected,
                None,
                Vec::new(),
                &node,
                vec![],
                options.clone(),
                Vec::new(),
                "account",
                "cursor-sdk",
            );
            assert_eq!(
                layers.availability.state,
                if options.is_empty() {
                    "unknown"
                } else {
                    "missing"
                }
            );
            assert_eq!(layers.next_action, action);
            assert!(layers.availability.repair.is_none());
            assert_eq!(layers.connection.state, "disconnected");
        }
    }
}

#[test]
fn a_node_runtime_below_the_requirement_blocks_every_agent_action() {
    let layers = super::project_connection_layers(
        "codex",
        true,
        connector("ready"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Disconnected,
        None,
        Vec::new(),
        &unavailable_node(),
        vec![],
        vec![runtime_option("codex-cli", true)],
        Vec::new(),
        "account",
        "codex-cli",
    );
    assert_eq!(layers.node.state, "missing");
    assert_eq!(layers.next_action, AgentConnectionNextAction::Node);
}

#[test]
fn availability_lists_every_declared_runtime_option() {
    let layers = super::project_connection_layers(
        "codex",
        true,
        connector("ready"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Disconnected,
        None,
        Vec::new(),
        &ready_node(),
        vec![],
        vec![
            runtime_option("codex-cli", true),
            runtime_option("codex-app", false),
        ],
        agents::authentication_inventory("codex", Some(&probe(true, true, true))).unwrap(),
        "account",
        "codex-cli",
    );
    assert_eq!(layers.availability.state, "available");
    let unavailable = layers
        .availability
        .options
        .iter()
        .filter(|option| !option.available)
        .map(|option| option.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(unavailable, vec!["codex-app"]);
    assert_eq!(layers.next_action, AgentConnectionNextAction::Connect);
}

#[test]
fn login_observation_advances_the_selected_method_without_rewriting_other_methods() {
    let old = probe(false, true, true);
    let mut metadata = agents::AgentMetadataCache::default();
    metadata.record_authentication(
        "codex",
        agents::AgentAuthenticationOptionStatus {
            diagnostic: None,
            authentication_id: "account".into(),
            state: agents::AgentAuthenticationPreparationState::Ready,
            account: Some("fixture".into()),
            detail: None,
        },
    );
    let project = |method: &str| {
        super::project_connection_layers(
            "codex",
            true,
            connector("ready"),
            Some(&old),
            AgentConnectionState::Disconnected,
            None,
            Vec::new(),
            &ready_node(),
            vec![],
            vec![runtime_option("codex-cli", true)],
            metadata.authentication_inventory("codex").unwrap(),
            method,
            "codex-cli",
        )
    };
    let account = project("account");
    assert_eq!(account.authentication.state, "ready");
    assert_eq!(account.next_action, AgentConnectionNextAction::Connect);
    assert_eq!(
        account.authentication.options[0].state,
        agents::AgentAuthenticationPreparationState::Ready
    );
    let api_key = project("api-key");
    assert_ne!(api_key.authentication.state, "ready");
    assert_eq!(api_key.next_action, AgentConnectionNextAction::Authenticate);
}

#[test]
fn installed_managed_connector_offers_check_even_while_connected() {
    let layers = project_connection_layers(
        "codex",
        true,
        connector("ready"),
        Some(&probe(true, true, true)),
        AgentConnectionState::Connected,
        None,
        Vec::new(),
    );
    assert_eq!(
        layers.maintenance.action,
        Some(AgentConnectionMaintenanceAction::RefreshUpdate)
    );
    assert_eq!(layers.next_action, AgentConnectionNextAction::None);
}

#[test]
fn recovery_follows_the_selected_source_and_allows_explicit_alternatives() {
    let project = |adapter: &str, selection: &str, options| {
        super::project_connection_layers(
            adapter,
            false,
            connector("ready"),
            Some(&probe(true, true, true)),
            AgentConnectionState::Disconnected,
            None,
            Vec::new(),
            &ready_node(),
            vec![],
            options,
            agents::authentication_inventory("codex", Some(&probe(true, true, true))).unwrap(),
            "account",
            selection,
        )
    };
    let options = vec![
        runtime_option("codex-cli", true),
        runtime_option("codex-app", false),
    ];
    let blocked = project("codex", "codex-app", options.clone());
    assert_eq!(blocked.next_action, AgentConnectionNextAction::Runtime);
    assert_eq!(blocked.availability.state, "unavailable");
    assert_eq!(
        blocked.availability.repair,
        Some(AgentRuntimeRepair::Application)
    );
    assert!(blocked.availability.detail.is_some());
    assert_eq!(blocked.connection.state, "disconnected");
    assert!(blocked.availability.options[0].available);

    let switched = project("codex", "codex-cli", options.clone());
    assert_eq!(switched.next_action, AgentConnectionNextAction::Connect);
    assert!(switched.availability.repair.is_none());
    let unknown = project("codex", "retired-runtime", options);
    assert_eq!(unknown.next_action, AgentConnectionNextAction::Runtime);
    assert_eq!(
        unknown.availability.repair,
        Some(AgentRuntimeRepair::Selection)
    );

    for adapter in agents::agent_ids() {
        let definition = agents::integration_definition(adapter).unwrap();
        let source = &definition.runtime_options[0];
        let absent = project(adapter, &source.id, vec![runtime_option(&source.id, false)]);
        let (action, repair) = if source.runtime_contract == "cursor-sdk" {
            (AgentConnectionNextAction::Runtime, None)
        } else {
            (
                AgentConnectionNextAction::Download,
                Some(AgentRuntimeRepair::LoginShell),
            )
        };
        assert_eq!(absent.next_action, action, "{adapter}");
        assert_eq!(absent.availability.repair, repair, "{adapter}");
    }
    let custom = project(
        "fixture",
        "custom-acp",
        vec![runtime_option("custom-acp", false)],
    );
    assert_eq!(
        custom.availability.repair,
        Some(AgentRuntimeRepair::ConfiguredProgram)
    );
    let repaired = project(
        "codex",
        "codex-app",
        vec![runtime_option("codex-app", true)],
    );
    assert_eq!(repaired.next_action, AgentConnectionNextAction::Connect);
    assert!(repaired.availability.detail.is_none());
    assert!(repaired.availability.repair.is_none());
}

#[test]
fn unchecked_runtime_response_offers_settings_recovery_before_authentication_or_connection() {
    for authenticated in [false, true] {
        let old = probe(true, authenticated, true);
        let layers = super::project_connection_layers(
            "opencode",
            false,
            connector("notRequired"),
            Some(&old),
            AgentConnectionState::Disconnected,
            None,
            Vec::new(),
            &ready_node(),
            vec![],
            Vec::new(),
            Vec::new(),
            "provider",
            "opencode-cli",
        );
        let response = serde_json::to_value(layers).unwrap();
        assert_eq!(response["availability"]["state"], "unknown");
        assert_eq!(response["nextAction"], "runtime");
        assert!(
            response["availability"]["detail"]
                .as_str()
                .unwrap()
                .contains("Settings")
        );
    }
}

#[test]
fn launch_source_uses_the_runtime_binding_without_arguments_or_environment() {
    let mut configuration = agents::AgentConfiguration::default();
    let entries = super::super::agent_availability::RuntimeEntries::default();
    assert!(launch_source(&entries, &configuration, "codex").is_none());
    configuration
        .custom_agents
        .push(agents::CustomAgentDefinition {
            id: "private-agent".into(),
            name: "Local".into(),
            program: "/opt/Agent Tool/bin".into(),
            args: vec!["private-argument".into()],
            env: [("KEY".into(), "private-value".into())].into(),
        });
    let source = launch_source(&entries, &configuration, "private-agent").unwrap();
    assert_eq!(
        source.program,
        entries
            .runtime_identity(&configuration, "private-agent")
            .unwrap()
            .executable_path
    );
    let json = serde_json::to_string(&source).unwrap();
    assert!(!json.contains("private-argument") && !json.contains("private-value"));
}
