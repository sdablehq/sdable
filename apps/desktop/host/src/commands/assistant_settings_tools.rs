use super::*;
use sdable_core::error::ErrorInput;

pub(super) fn project_service_configuration_schema() -> serde_json::Value {
    serde_json::json!({"type":"object","additionalProperties":false,
    "required":["name","bundleId","configuration"],
    "properties":{
        "name":{"type":"string","minLength":1},
        "bundleId":{"type":"string","description":"Installed Bundle identity; Host resolves its current material"},
        "configuration":{"type":"object","description":"Opaque configuration validated by the selected installed Bundle"}
    }})
}

#[cfg(test)]
mod assistant_settings_tool_tests;
mod guides;
mod principles;

pub(super) fn list_project_services_schema() -> serde_json::Value {
    serde_json::json!({ "type": "object", "additionalProperties": false, "required": [], "properties": {"serviceId":{"type":"string","minLength":1},"bundleId":{"type":"string","minLength":1}} })
}

pub(super) fn create_project_service_schema() -> serde_json::Value {
    serde_json::json!({ "type": "object", "additionalProperties": false, "required": ["service"], "properties": {
        "service": project_service_configuration_schema()
    } })
}

pub(super) fn update_project_service_schema() -> serde_json::Value {
    serde_json::json!({ "type": "object", "additionalProperties": false, "required": ["serviceId", "expectedRevision", "service"], "properties": {
        "serviceId": { "type": "string", "minLength": 1 },
        "expectedRevision": {"type":"integer","minimum":1},
        "service": project_service_configuration_schema()
    } })
}

pub(super) fn delete_project_service_schema() -> serde_json::Value {
    serde_json::json!({ "type": "object", "additionalProperties": false, "required": ["serviceId"], "properties": {
        "serviceId": { "type": "string", "minLength": 1 }
    } })
}

pub(crate) fn service_catalog_bundle(
    id: crate::preview_bundle::PreviewBundleId,
    reference: Result<sdable_core::runtime::ServiceBundleReference, ErrorInput>,
    fetch: impl Fn(
        &sdable_core::runtime::ServiceBundleReference,
        &str,
    ) -> Result<serde_json::Value, ErrorInput>,
) -> serde_json::Value {
    let result: Result<_, ErrorInput> = (|| {
        let reference = reference?;
        let templates = fetch(&reference, "templates")?;
        let descriptor = fetch(&reference, "schema")?;
        if descriptor["schemaVersion"] != 1 || !descriptor["schema"].is_object() {
            return Err("Unsupported Service configuration schema".into());
        }
        Ok(
            serde_json::json!({"bundle":reference,"templates":templates,"configurationSchema":descriptor["schema"]}),
        )
    })();
    result.unwrap_or_else(|error: ErrorInput| serde_json::json!({"id":id.as_str(),"unavailable":error.as_error().to_string(),"diagnostic": crate::response::diagnostic("list_project_services",error)}))
}

fn service_catalog(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    service_id: Option<String>,
    bundle_id: Option<String>,
) -> Result<serde_json::Value, ErrorInput> {
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    project_service_catalog(
        || state.runtime.snapshot(project_id),
        project_id,
        service_id,
        bundle_id,
        |id| state.preview_providers.bundles().service_reference(id),
        |id, reference, action| {
            let node = node_execution_basis_blocking(&state)?.command;
            crate::service_bundle::call_blocking(
                state.preview_providers.bundles(),
                &node,
                reference,
                serde_json::json!({"protocolVersion":1,"bundleId":id.as_str(),"action":action}),
                std::time::Duration::from_secs(30),
            )
        },
    )
}

fn project_service_catalog(
    current: impl FnOnce() -> Result<sdable_core::runtime::RuntimeStore, ErrorInput>,
    project_id: &ProjectId,
    service_id: Option<String>,
    bundle_id: Option<String>,
    reference: impl Fn(
        crate::preview_bundle::PreviewBundleId,
    ) -> Result<sdable_core::runtime::ServiceBundleReference, ErrorInput>,
    fetch: impl Fn(
        crate::preview_bundle::PreviewBundleId,
        &sdable_core::runtime::ServiceBundleReference,
        &str,
    ) -> Result<serde_json::Value, ErrorInput>,
) -> Result<serde_json::Value, ErrorInput> {
    if service_id.is_some() && bundle_id.is_some() {
        return Err(agents::tool_rejection(
            "Choose only one serviceId or bundleId",
        ));
    }
    let current = current()?;
    let service = if let Some(id) = service_id {
        let id = sdable_core::runtime::ServiceId::parse(id).map_err(agents::tool_rejection)?;
        Some(
            current
                .service(project_id, &id)
                .ok_or_else(|| agents::tool_rejection("Service is not in this Project"))?,
        )
    } else {
        None
    };
    let selected = bundle_id.or_else(|| service.as_ref().map(|s| s.bundle.id.clone()));
    if let Some(id) = selected {
        let id = match crate::preview_bundle::PreviewBundleId::parse_input(&id) {
            Ok(id) => id,
            Err(error) if service.is_some() => {
                return Ok(
                    serde_json::json!({"service":service,"bundle":{"id":id,"unavailable":error.as_error().to_string(),"diagnostic":crate::response::diagnostic("list_project_services",error)}}),
                );
            }
            Err(error) => return Err(error),
        };
        let reference = reference(id);
        let bundle = service_catalog_bundle(id, reference, |reference, action| {
            fetch(id, reference, action)
        });
        return Ok(serde_json::json!({"service":service,"bundle":bundle}));
    }
    let services: Vec<_> = current.services(project_id).into_iter().map(|service| serde_json::json!({
        "id":service.id,"name":service.name,"revision":service.revision,"bundle":service.bundle,
        "dependsOnServiceIds":service.depends_on_service_ids
    })).collect();
    let bundles: Vec<_> = [crate::preview_bundle::PreviewBundleId::Web, crate::preview_bundle::PreviewBundleId::Tauri]
        .into_iter().map(|id| match reference(id) {
            Ok(reference) => serde_json::json!({"bundle":reference,"availability":"unknown"}),
            Err(error) => serde_json::json!({"id":id.as_str(),"availability":"unavailable","diagnostic":crate::response::diagnostic("list_project_services",error)})
        }).collect();
    Ok(serde_json::json!({"services":services,"bundles":bundles}))
}

pub(super) fn list_project_services_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Input {
        service_id: Option<String>,
        bundle_id: Option<String>,
    }
    let input: Input = serde_json::from_value(arguments)
        .map_err(|e| agents::tool_rejection(format!("invalid Service list: {e}")))?;
    service_catalog(app, project_id, input.service_id, input.bundle_id)
}

pub(super) fn create_project_service_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        service: super::service_configuration::ServiceConfigurationInput,
    }
    let input: Input = serde_json::from_value(arguments).map_err(|error| {
        let detail = format!("invalid Service create: {error}");
        agents::tool_rejection(detail)
    })?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    let service = super::service_configuration::save_service_configuration_blocking(
        &state,
        project_id,
        None,
        input.service,
        None,
    )?;
    emit_preview_projection_invalidation(&state, project_id);
    serde_json::to_value(service).map_err(ErrorInput::from)
}

pub(super) fn update_project_service_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Input {
        service_id: String,
        expected_revision: u64,
        service: super::service_configuration::ServiceConfigurationInput,
    }
    let input: Input = serde_json::from_value(arguments).map_err(|error| {
        let detail = format!("invalid Service update: {error}");
        agents::tool_rejection(detail)
    })?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    let service = super::service_configuration::save_service_configuration_blocking(
        &state,
        project_id,
        Some(input.service_id),
        input.service,
        Some(input.expected_revision),
    )?;
    emit_preview_projection_invalidation(&state, project_id);
    serde_json::to_value(service).map_err(ErrorInput::from)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ServiceDependencyInput {
    service_id: String,
    dependency_service_id: String,
    expected_revision: u64,
}

pub(super) fn project_service_dependency_schema() -> serde_json::Value {
    serde_json::json!({"type":"object","additionalProperties":false,
        "required":["serviceId","dependencyServiceId","expectedRevision"],"properties":{
        "serviceId":{"type":"string","minLength":1},
        "dependencyServiceId":{"type":"string","minLength":1},
        "expectedRevision":{"type":"integer","minimum":1}}})
}

fn change_service_dependency_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
    connect: bool,
) -> Result<serde_json::Value, ErrorInput> {
    let input: ServiceDependencyInput = serde_json::from_value(arguments).map_err(|error| {
        agents::tool_rejection(format!("Invalid Service dependency intent: {error}"))
    })?;
    let state = app.state::<RegistryState>();
    let service = super::service_configuration::change_service_dependency(
        &state,
        project_id,
        input.service_id,
        input.dependency_service_id,
        input.expected_revision,
        connect,
    )?;
    serde_json::to_value(service).map_err(ErrorInput::from)
}

pub(super) fn delete_project_service_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Input {
        service_id: String,
    }
    let input: Input = serde_json::from_value(arguments).map_err(|error| {
        let detail = format!("invalid Service delete: {error}");
        agents::tool_rejection(detail)
    })?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    let service_id =
        sdable_core::runtime::ServiceId::parse(input.service_id).map_err(agents::tool_rejection)?;
    let removed = state.runtime.update_store(project_id, |next| {
        next.remove_service(project_id, &service_id)
            .map_err(ErrorInput::source)
    })?;
    emit_preview_projection_invalidation(&state, project_id);
    Ok(serde_json::json!({"serviceId":service_id,"removed":removed}))
}

#[derive(Default)]
pub(super) struct SettingsReadBasis {
    connections: Option<sdable_core::managed_storage::Revision>,
    intents: Option<sdable_core::managed_storage::Revision>,
}

fn agent_settings_projection(
    state: &RegistryState,
    inspected: &mut SettingsReadBasis,
) -> Result<serde_json::Value, ErrorInput> {
    let configuration = state.agent_configuration.verified()?.view();
    let intents = super::agent_intents::projection(state)?;
    inspected.connections = configuration.revision.clone();
    let mut result = serde_json::json!({ "configuration": configuration, "intents": intents });
    inspected.intents = result["intents"]["configuration"]["revision"]
        .as_str()
        .map(|token| serde_json::from_value(serde_json::Value::String(token.into())))
        .transpose()
        .map_err(ErrorInput::from)?;
    result["configuration"]
        .as_object_mut()
        .expect("agent settings projection is an object")
        .remove("revision");
    result["intents"]["configuration"]
        .as_object_mut()
        .expect("agent intent projection is an object")
        .remove("revision");
    Ok(result)
}

pub(super) fn read_agent_settings_from_chat(
    app: &tauri::AppHandle,
    basis: &Mutex<SettingsReadBasis>,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {}
    serde_json::from_value::<Input>(arguments)
        .map_err(|error| agents::tool_rejection(format!("Invalid Agent settings read: {error}")))?;
    let state = app.state::<RegistryState>();
    let mut inspected = basis
        .lock()
        .map_err(|_| "Settings inspection lock poisoned")?;
    agent_settings_projection(&state, &mut inspected)
}

pub(super) fn update_preferred_agents_from_chat(
    app: &tauri::AppHandle,
    basis: &Mutex<SettingsReadBasis>,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        adapters: Vec<String>,
    }
    let input: Input = serde_json::from_value(arguments).map_err(|error| {
        agents::tool_rejection(format!("Invalid Preferred Agent update: {error}"))
    })?;
    let state = app.state::<RegistryState>();
    let mut inspected = basis
        .lock()
        .map_err(|_| "Settings inspection lock poisoned")?;
    let mut configuration = state.agent_configuration.verified()?;
    configuration.require_revision(inspected.connections.as_ref().ok_or_else(|| {
        agents::tool_rejection("Read the current Agent settings before editing")
    })?)?;
    let mut next = configuration.clone();
    agents::set_preferred_agents(&mut next, input.adapters)?;
    configuration.commit(next)?;
    agent_settings_projection(&state, &mut inspected)
}

pub(super) fn update_agent_intents_from_chat(
    app: &tauri::AppHandle,
    basis: &Mutex<SettingsReadBasis>,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        configuration: super::agent_intents::ConfigurationInput,
    }
    let input: Input = serde_json::from_value(arguments)
        .map_err(|error| agents::tool_rejection(format!("Invalid Agent intent update: {error}")))?;
    let state = app.state::<RegistryState>();
    let mut inspected = basis
        .lock()
        .map_err(|_| "Settings inspection lock poisoned")?;
    super::agent_intents::save(
        &state,
        inspected.intents.clone().ok_or_else(|| {
            agents::tool_rejection("Read the current Agent settings before editing")
        })?,
        input.configuration,
    )?;
    agent_settings_projection(&state, &mut inspected)
}

pub(super) fn append_workspace_assistant_tools(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    _context: &sdable_core::session_context::SessionContextEnvelope,
    tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) {
    principles::append_tools(app, session, tools, selected);
    guides::append_tools(app, session, tools, selected);
    append_service_settings_tools(app, &session.project_id, tools, selected);
    append_general_settings_tools(app, tools, selected);
}

fn append_service_settings_tools(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) {
    let has = |tool: agents::SdableTool| selected.iter().any(|name| name.as_str() == tool.as_str());
    if has(agents::SdableTool::GetWorkspaceEnvironment) {
        let environment_app = app.clone();
        let environment_project = project_id.clone();
        tools.push(agents::DynamicTool {
        effects: agents::ToolEffects::read_only(Some(false)),
        name: agents::SdableTool::GetWorkspaceEnvironment.into(),
        description: ("Inspect the Project workspace preparation command, default startup targets and Service dependency graph. Does not execute anything.").to_string(),
        input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}), action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            #[derive(Deserialize)] #[serde(deny_unknown_fields)] struct Input {}
            serde_json::from_value::<Input>(arguments).map_err(|error| agents::tool_rejection(format!("Invalid tool arguments: {error}")))?;
            let state = environment_app.state::<RegistryState>();
            ensure_registered_project(&state, &environment_project)?;
            let store = state.runtime.snapshot(&environment_project)?;
            Ok(serde_json::json!({"preparationCommand": store.workspace_command(&environment_project), "defaultServiceIds": store.default_service_ids(&environment_project), "services": store.services(&environment_project)}))
        }),
    });
    }
    if has(agents::SdableTool::SetWorkspaceTargets) {
        let targets_app = app.clone();
        let targets_project = project_id.clone();
        tools.push(agents::DynamicTool {
        effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
        name: agents::SdableTool::SetWorkspaceTargets.into(),
        description: ("After Human authorization, set Project default startup targets. Changes without an override inherit these targets and their dependencies. Empty means no services. Does not start, qualify, or install services.").to_string(),
        input_schema: serde_json::json!({"type":"object", "additionalProperties":false, "required":["serviceIds"], "properties":{"serviceIds":{"type":"array","items":{"type":"string"},"uniqueItems":true}}}), action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            #[derive(Deserialize)] #[serde(rename_all="camelCase", deny_unknown_fields)] struct Input { service_ids: Vec<String> }
            let input: Input = serde_json::from_value(arguments).map_err(|error| agents::tool_rejection(format!("Invalid tool arguments: {error}")))?;
            let result = service_configuration::set_runtime_targets(&targets_app.state::<RegistryState>(), targets_project.clone(), input.service_ids)?;
            serde_json::to_value(result).map_err(ErrorInput::from)
        }),
    });
    }
    if has(agents::SdableTool::ListProjectServices) {
        let list_app = app.clone();
        let list_project_id = project_id.clone();
        tools.push(agents::DynamicTool {
        effects: agents::ToolEffects::read_only(Some(false)),
        name: LIST_PROJECT_SERVICES_TOOL.into(),
        description: "List the current Project Service Catalog before proposing or changing a Service. Supply one serviceId or bundleId to read its configuration and Bundle contract, including templates and configurationSchema. Never submit UI description as Service data. This tool does not qualify, start, install, authenticate, or mutate anything.".into(),
        input_schema: list_project_services_schema(),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            list_project_services_from_chat(&list_app, &list_project_id, arguments)
        }),
    });
    }
    if has(agents::SdableTool::CreateProjectService) {
        let create_app = app.clone();
        let create_project_id = project_id.clone();
        tools.push(agents::DynamicTool {
        effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
        name: CREATE_PROJECT_SERVICE_TOOL.into(),
        description: ("Create one independently governed Project runtime object only after listing the current Catalog, inspecting concrete Project evidence, and receiving explicit Human confirmation of the exact complete configuration. Use the installed Bundle id, configurationSchema and opaque configuration template returned by the Catalog. Host resolves the current version and digest; do not submit them. New Services have no dependency edges; connect dependencies with the dedicated relation tool. Submit only configuration data, never uiSchema, translations or Host execution fields. The Bundle validates configuration; do not split internal child implementations into extra Services. Host derives presentation and timeout metadata. Core assigns the Service id. Setup & Start remains a separate controlled proof boundary.").to_string(),
        input_schema: create_project_service_schema(),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            create_project_service_from_chat(&create_app, &create_project_id, arguments)
        }),
    });
    }
    if has(agents::SdableTool::UpdateProjectService) {
        let update_app = app.clone();
        let update_project_id = project_id.clone();
        tools.push(agents::DynamicTool {
        effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
        name: UPDATE_PROJECT_SERVICE_TOOL.into(),
        description: ("Update one existing Project Service only after listing the current Catalog and receiving explicit Human confirmation of the exact serviceId and complete replacement configuration. Pass the current expectedRevision and Bundle id from the Catalog; use its configurationSchema to prepare opaque configuration data. Host resolves current material and preserves existing dependency edges; use the dedicated relation tools to change edges. Never submit uiSchema, translations or Host execution fields. Preserve the independently governed Service identity. This cannot qualify, start, install, or authenticate the Service.").to_string(),
        input_schema: update_project_service_schema(),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            update_project_service_from_chat(&update_app, &update_project_id, arguments)
        }),
    });
    }
    for (connect, tool) in [
        (true, agents::SdableTool::ConnectProjectServiceDependency),
        (
            false,
            agents::SdableTool::DisconnectProjectServiceDependency,
        ),
    ] {
        if !has(tool) {
            continue;
        }
        let relation_app = app.clone();
        let relation_project = project_id.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
            name: tool.into(),
            description: ("Connect or disconnect one Project Service dependency only after listing the current Catalog and receiving explicit Human confirmation of the exact consumer and dependency. Use the consumer's current expectedRevision. Core checks the graph atomically. This changes only the relation and related qualification, requires no Bundle or Node, and never edits opaque configuration or starts resources.").to_string(),
            input_schema: project_service_dependency_schema(),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| change_service_dependency_from_chat(&relation_app, &relation_project, arguments, connect)),
        });
    }

    if has(agents::SdableTool::DeleteProjectService) {
        let delete_app = app.clone();
        let delete_project_id = project_id.clone();
        tools.push(agents::DynamicTool {
        effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
        name: DELETE_PROJECT_SERVICE_TOOL.into(),
        description: ("Delete one existing Project Service only after listing the current Catalog and receiving explicit Human confirmation of the exact serviceId. Core rejects Services that remain selected by a Change or referenced by another Service. This is the only Agent deletion entry for Project Services.").to_string(),
        input_schema: delete_project_service_schema(),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            delete_project_service_from_chat(&delete_app, &delete_project_id, arguments)
        }),
    });
    }
}

fn append_general_settings_tools(
    app: &tauri::AppHandle,
    tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) {
    let has = |tool: agents::SdableTool| selected.iter().any(|name| name.as_str() == tool.as_str());
    let inspected = std::sync::Arc::new(Mutex::new(SettingsReadBasis::default()));
    if has(agents::SdableTool::ReadAgentSettings) {
        let tool_app = app.clone();
        let basis = inspected.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::read_only(Some(false)),
            name: READ_AGENT_SETTINGS_TOOL.into(),
            description: ("Read the current Agent connections and intent configuration. This does not install, log in, store credentials, clear retired configuration or operate Project Services. Host retains the inspected concurrency tokens for later edits in the same Turn; read again after a conflict.").to_string(),
            input_schema: read_agent_settings_schema(),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| read_agent_settings_from_chat(&tool_app, &basis, arguments)),
        });
    }
    if has(agents::SdableTool::UpdatePreferredAgents) {
        let tool_app = app.clone();
        let basis = inspected.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
            name: UPDATE_PREFERRED_AGENTS_TOOL.into(),
            description: ("Replace the Preferred Agents selection with up to three verified Agent adapters only after reading the current settings and receiving explicit Human confirmation. Uses the inspected concurrency token; read again after a conflict. Review policy cannot be edited. This never installs, logs in, stores credentials, clears retired configuration or operates Project Services.").to_string(),
            input_schema: update_preferred_agents_schema(),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| update_preferred_agents_from_chat(&tool_app, &basis, arguments)),
        });
    }
    if has(agents::SdableTool::UpdateAgentIntents) {
        let tool_app = app.clone();
        let basis = inspected.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
            name: UPDATE_AGENT_INTENTS_TOOL.into(),
            description: ("Replace the complete Agent intent configuration only after reading the current settings and receiving explicit Human confirmation. Host supplies Runtime fingerprints and retains the inspected concurrency token; read again after a conflict. Review policy cannot be edited. This never installs, logs in, stores credentials or operates Project Services.").to_string(),
            input_schema: update_agent_intents_schema(),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| update_agent_intents_from_chat(&tool_app, &basis, arguments)),
        });
    }
}

fn read_agent_settings_schema() -> serde_json::Value {
    serde_json::json!({"type":"object","additionalProperties":false,"properties":{}})
}

fn update_preferred_agents_schema() -> serde_json::Value {
    serde_json::json!({"type":"object","additionalProperties":false,"required":["adapters"],"properties":{
        "adapters":{"type":"array","maxItems":3,"uniqueItems":true,"items":{"type":"string","minLength":1}}
    }})
}

fn update_agent_intents_schema() -> serde_json::Value {
    let selection = serde_json::json!({"type":"object","additionalProperties":false,"required":["agent","model","reasoningEffort","serviceTier"],"properties":{"agent":{"type":"string","minLength":1},"model":{"type":"string","minLength":1},"reasoningEffort":{"type":["string","null"]},"serviceTier":{"type":["string","null"]},"revalidate":{"type":"boolean","description":"True only for a deliberately reselected configuration; qualify it against the current Runtime."}}});
    let settings = serde_json::json!({"type":"object","additionalProperties":false,"required":["selection","prompt"],"properties":{"selection":{"anyOf":[selection.clone(),{"type":"null"}]},"prompt":{"type":["string","null"]}}});
    serde_json::json!({"type":"object","additionalProperties":false,"required":["configuration"],"properties":{
        "configuration":{"type":"object","additionalProperties":false,"required":["defaultSelections","intents"],"properties":{"defaultSelections":{"type":"array","minItems":1,"items":selection},"intents":{"type":"object","additionalProperties":false,"properties":{"discuss":settings,"draft":settings,"execute":settings,"review":{"type":"object","additionalProperties":false,"required":["selection","prompt"],"properties":{"selection":{"anyOf":[selection,{"type":"null"}]},"prompt":{"type":"null"}}}}}}}
    }})
}
