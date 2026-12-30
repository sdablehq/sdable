use super::*;
use crate::config_store::ConfigurationView;
use agents::intents::{
    AgentIntent, AgentIntentConfiguration, IntentResolution, IntentSelection,
    IntentSelectionStatus, IntentSettings, SubagentModelPreference,
};
use sdable_core::error::ErrorInput;
use sdable_core::managed_storage::Revision;
use std::collections::BTreeMap;

const INTENTS: [AgentIntent; 5] = [
    AgentIntent::Discuss,
    AgentIntent::Draft,
    AgentIntent::Execute,
    AgentIntent::Review,
    AgentIntent::Observe,
];

pub(super) fn require_human_trigger(
    trigger: sdable_core::session::AgentTrigger,
) -> Result<(), ErrorInput> {
    if matches!(trigger.intent(), AgentIntent::Execute | AgentIntent::Review) {
        return Err("Execution and review must enter through their governed Host actions".into());
    }
    Ok(())
}

pub(super) fn execution_trigger(
    scene: &str,
) -> Result<sdable_core::session::AgentTrigger, ErrorInput> {
    use sdable_core::session::AgentTrigger;
    match scene {
        "approveAndRun" => Ok(AgentTrigger::ApproveAndRun),
        "run" => Ok(AgentTrigger::Run),
        "rerun" => Ok(AgentTrigger::Rerun),
        _ => Err("Unknown execution trigger".into()),
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentProjection {
    connection_revision: Option<Revision>,
    configuration: ConfigurationView<AgentIntentConfiguration>,
    default_statuses: Vec<IntentSelectionStatus>,
    intent_statuses: BTreeMap<AgentIntent, IntentSelectionStatus>,
    resolutions: BTreeMap<AgentIntent, IntentResolution>,
    permission_modes: BTreeMap<String, Vec<agents::AgentPermissionMode>>,
    trigger_intents: BTreeMap<String, AgentIntent>,
    retired_prompt_file: bool,
    connection_error: Option<String>,
    connection_diagnostic: Option<crate::response::AppResponse>,
}

pub(super) fn require_capability(
    configuration: &agents::AgentConfiguration,
    selection: &IntentSelection,
    intent: AgentIntent,
) -> Result<(), ErrorInput> {
    let custom = configuration
        .custom_agents
        .iter()
        .any(|agent| agent.id == selection.agent);
    if intent == AgentIntent::Observe
        && !crate::agent_runtime::supported_permission_modes_for(&selection.agent, custom)
            .contains(&agents::AgentPermissionMode::RequestApproval)
    {
        return Err("Observe requires a runtime supporting approval-restricted turns".into());
    }
    if !agents::adapter_chat_capability_implemented(&selection.agent)
        || crate::agent_runtime::supported_permission_modes_for(&selection.agent, custom).is_empty()
    {
        return Err("Agent has no supported governed execution Provider".into());
    }
    Ok(())
}

fn require_start_eligibility(
    configuration: &agents::AgentConfiguration,
    selection: &IntentSelection,
    intent: AgentIntent,
) -> Result<(), ErrorInput> {
    require_capability(configuration, selection, intent)?;
    if intent == AgentIntent::Execute {
        require_selection_permission(configuration, selection)?;
    }
    Ok(())
}

fn require_selection_permission(
    configuration: &agents::AgentConfiguration,
    selection: &IntentSelection,
) -> Result<(), ErrorInput> {
    let permission = selection.managed_execution_permission.ok_or_else(|| {
        ErrorInput::message(format!(
            "Executable Agent choice {} has no managed execution permission",
            selection.agent
        ))
    })?;
    let custom = configuration
        .custom_agents
        .iter()
        .any(|agent| agent.id == selection.agent);
    let supported = crate::agent_runtime::supported_permission_modes_for(&selection.agent, custom);
    if supported.contains(&permission) {
        return Ok(());
    }
    Err(ErrorInput::message(format!(
        "Managed execution permission {permission:?} for Agent {} is not supported; supported: {supported:?}",
        selection.agent
    )))
}

pub(super) fn resolve(
    state: &RegistryState,
    intent: AgentIntent,
) -> Result<IntentResolution, ErrorInput> {
    let connection = state.agent_configuration.verified()?.clone();
    let current = state.agent_intents.verified()?;
    let metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned")?;
    Ok(
        current.resolve(intent, &metadata, Some(&connection), |selection, intent| {
            require_start_eligibility(&connection, selection, intent)
        }),
    )
}

pub(super) fn revalidate_start(
    state: &RegistryState,
    selection: &IntentSelection,
    intent: AgentIntent,
) -> Result<(), ErrorInput> {
    let connection = state.agent_configuration.verified()?;
    let metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned")?;
    agents::intents::validate_candidate(selection, &metadata, Some(&connection))?;
    require_start_eligibility(&connection, selection, intent)
}

pub(super) struct IntentStart {
    intent: AgentIntent,
    configuration: ConfigurationView<AgentIntentConfiguration>,
    candidates: Vec<IntentSelection>,
    failures: Vec<ErrorInput>,
}

impl IntentStart {
    pub(super) fn needs_connection_to_choose(&self) -> bool {
        self.candidates.len() > 1
    }

    pub(super) async fn prepare(
        self,
        state: &RegistryState,
        defer_connection: bool,
    ) -> Result<(IntentSelection, ConfigurationView<AgentIntentConfiguration>), ErrorInput> {
        let Self {
            intent,
            configuration,
            candidates,
            mut failures,
        } = self;
        for selection in candidates {
            if defer_connection {
                return Ok((selection, configuration));
            }
            if let Err(error) = prepare_agent_runtime(state, selection.agent.clone()).await {
                failures.push(error.context(format!("Agent {} was not usable", selection.agent)));
                continue;
            }
            if state.agent_intents.verified()?.view() != configuration {
                return Err("Agent intent changed during preparation; retry".into());
            }
            if let Err(error) = revalidate_start(state, &selection, intent) {
                failures.push(error.context(format!("Agent {} was not usable", selection.agent)));
                continue;
            }
            return Ok((selection, configuration));
        }
        Err(ErrorInput::combined(
            "No Agent candidate could be prepared",
            failures,
        ))
    }
}

pub(super) fn start_candidates(
    state: &RegistryState,
    intent: AgentIntent,
    adapter: Option<String>,
    model: Option<String>,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
) -> Result<IntentStart, ErrorInput> {
    let connection = state.agent_configuration.verified()?.clone();
    let configuration = {
        let current = state.agent_intents.verified()?;
        current.validate().map_err(ErrorInput::message)?;
        current.view()
    };
    let metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned")?;
    let configured = configuration
        .intents
        .get(&intent)
        .and_then(|settings| settings.selection.clone());
    let requested = if let Some(agent) = adapter {
        vec![IntentSelection {
            model: model.ok_or("Explicit Agent requires an explicit model")?,
            runtime_fingerprint: metadata.usable_entry(&agent)?.runtime_fingerprint.clone(),
            agent,
            reasoning_effort,
            service_tier,
            managed_execution_permission: None,
        }]
    } else if model.is_some() || reasoning_effort.is_some() || service_tier.is_some() {
        return Err("Explicit model capabilities require an explicit Agent".into());
    } else if let Some(selection) = configured {
        vec![selection]
    } else {
        configuration.default_selections.clone()
    };
    let mut candidates = Vec::new();
    let mut failures = Vec::new();
    for selection in requested {
        let qualification =
            agents::intents::validate_candidate(&selection, &metadata, Some(&connection))
                .and_then(|_| require_start_eligibility(&connection, &selection, intent));
        match qualification {
            Ok(()) => candidates.push(selection),
            Err(error) => {
                failures.push(error.context(format!("Agent {} was not usable", selection.agent)));
            }
        }
    }
    Ok(IntentStart {
        intent,
        configuration,
        candidates,
        failures,
    })
}

pub(super) fn projection(state: &RegistryState) -> Result<IntentProjection, ErrorInput> {
    let configuration = state.agent_intents.view()?;
    let connection = state.agent_configuration.verified().map(|read| read.view());
    let connection_error = connection
        .as_ref()
        .err()
        .map(|error| error.as_error().to_string());
    let connection_diagnostic = connection.as_ref().err().cloned().map(|error| {
        crate::response::AppResponse::failure(
            sdable_core::session_context::OutputLocale::EnUs,
            crate::response::transport_error(
                sdable_core::error::ErrorScope::named("get_agent_intents"),
                error,
            ),
        )
    });
    let retired_prompt_file = state
        .agent_intents_path
        .parent()
        .and_then(|path| path.parent())
        .is_some_and(|path| path.join("stage-prompts.json").exists());
    let metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned")?;
    let status = |selection: &IntentSelection| {
        let basis = connection.as_ref().ok().map(|view| &view.data);
        agents::intents::selection_status_for_connection(selection, &metadata, basis)
    };
    let default_statuses = configuration
        .default_selections
        .iter()
        .map(status)
        .collect();
    let intent_statuses = configuration
        .intents
        .iter()
        .filter_map(|(intent, settings)| {
            settings
                .selection
                .as_ref()
                .map(|selection| (*intent, status(selection)))
        })
        .collect();
    use sdable_core::session::AgentTrigger::*;
    let trigger_intents = [
        ProjectAssistant,
        ChangesNewSession,
        ChangeNewSession,
        RefinePlan,
        DraftDefinition,
        ApproveAndRun,
        Run,
        Rerun,
        SpecsNewSession,
        PrinciplesNewSession,
        GuideNewSession,
        SettingsNewSession,
        EvidenceReview,
    ]
    .into_iter()
    .map(|trigger| {
        (
            serde_json::to_value(trigger)
                .expect("static trigger")
                .as_str()
                .expect("trigger name")
                .into(),
            trigger.intent(),
        )
    })
    .collect();
    let resolutions = INTENTS
        .into_iter()
        .map(|intent| {
            (
                intent,
                configuration.resolve(
                    intent,
                    &metadata,
                    connection.as_ref().ok().map(|v| &v.data),
                    |selection, intent| match &connection {
                        Ok(connection) => require_start_eligibility(connection, selection, intent),
                        Err(error) => Err(error.clone()),
                    },
                ),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let permission_modes = match connection.as_ref() {
        Ok(connection) => metadata
            .entries
            .keys()
            .map(|agent| {
                let custom = connection
                    .custom_agents
                    .iter()
                    .any(|candidate| candidate.id == *agent);
                (
                    agent.clone(),
                    crate::agent_runtime::supported_permission_modes_for(agent, custom),
                )
            })
            .collect(),
        Err(_) => BTreeMap::new(),
    };
    Ok(IntentProjection {
        connection_revision: connection
            .as_ref()
            .ok()
            .and_then(|view| view.revision.clone()),
        configuration,
        default_statuses,
        intent_statuses,
        resolutions,
        permission_modes,
        trigger_intents,
        retired_prompt_file,
        connection_error,
        connection_diagnostic,
    })
}

#[tauri::command(root = "crate")]
pub fn get_agent_intents(
    state: State<'_, RegistryState>,
) -> Result<IntentProjection, crate::response::CommandError> {
    crate::command_error_scope!("get_agent_intents", { projection(&state) })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectionInput {
    agent: String,
    model: String,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
    managed_execution_permission: Option<agents::AgentPermissionMode>,
    #[serde(default)]
    revalidate: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsInput {
    selection: Option<SelectionInput>,
    prompt: Option<String>,
    prefer_subagents: bool,
    #[serde(default)]
    reuse_worker: Option<bool>,
    observation: Option<agents::intents::ObservationPolicy>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfigurationInput {
    default_selections: Vec<SelectionInput>,
    intents: BTreeMap<AgentIntent, SettingsInput>,
    subagent_model_preference: Option<SubagentModelPreference>,
}

pub(super) fn save(
    state: &RegistryState,
    expected_revision: Revision,
    input: ConfigurationInput,
) -> Result<(), ErrorInput> {
    let mut current = state.agent_intents.lock()?;
    current.require_revision(&expected_revision)?;
    let connection = state.agent_configuration.verified()?.clone();
    let metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned")?;
    let replacement = resolve_settings(input, &current, &connection, &metadata)?;
    drop(metadata);
    current.commit(replacement)
}

fn resolve_settings(
    input: ConfigurationInput,
    current: &AgentIntentConfiguration,
    connection: &agents::AgentConfiguration,
    metadata: &agents::AgentMetadataCache,
) -> Result<AgentIntentConfiguration, ErrorInput> {
    let materialize = |input: SelectionInput,
                       previous: Option<&IntentSelection>|
     -> Result<IntentSelection, ErrorInput> {
        if !input.revalidate
            && let Some(previous) = previous
        {
            return Ok(previous.clone());
        }
        if connection.definition_for(&input.agent).is_none() {
            return Err(agents::tool_rejection(format!(
                "Agent {} is no longer registered; review the Agent selection in Settings",
                input.agent
            )));
        }
        let fingerprint = metadata
            .usable_entry(&input.agent)?
            .runtime_fingerprint
            .clone();
        let selection = IntentSelection {
            agent: input.agent,
            model: input.model,
            reasoning_effort: input.reasoning_effort,
            service_tier: input.service_tier,
            managed_execution_permission: input.managed_execution_permission,
            runtime_fingerprint: fingerprint,
        };
        agents::intents::validate_selection(&selection, metadata)?;
        Ok(selection)
    };
    // A default row may move, but it can only preserve one existing selection.
    let mut defaults = current.default_selections.iter().collect::<Vec<_>>();
    let default_selections = input
        .default_selections
        .into_iter()
        .map(|input| {
            let previous = defaults
                .iter()
                .position(|saved| input.matches(saved))
                .map(|index| defaults.remove(index));
            materialize(input, previous)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let intents = input
        .intents
        .into_iter()
        .map(|(intent, input)| {
            Ok((
                intent,
                IntentSettings {
                    selection: input
                        .selection
                        .map(|choice| {
                            let previous = current
                                .intents
                                .get(&intent)
                                .and_then(|settings| settings.selection.as_ref())
                                .filter(|saved| choice.matches(saved));
                            materialize(choice, previous)
                        })
                        .transpose()?,
                    prompt: input.prompt,
                    observation: input.observation,
                    prefer_subagents: input.prefer_subagents,
                    reuse_worker: (intent == AgentIntent::Execute)
                        .then(|| input.reuse_worker.unwrap_or(true)),
                },
            ))
        })
        .collect::<Result<BTreeMap<_, _>, ErrorInput>>()?;
    let replacement = AgentIntentConfiguration {
        content_revision: current
            .content_revision
            .checked_add(1)
            .ok_or("Intent content revision exhausted")?,
        default_selections,
        intents,
        subagent_model_preference: input
            .subagent_model_preference
            .unwrap_or(current.subagent_model_preference),
    };
    replacement
        .validate()
        .map_err(sdable_core::error::ErrorInput::message)?;
    replacement.validate_managed_execution_permissions(|agent| {
        // materialize only preserves unregistered entries on exact, same-purpose matches.
        connection.definition_for(agent)?;
        let custom = connection
            .custom_agents
            .iter()
            .any(|candidate| candidate.id == agent);
        Some(crate::agent_runtime::supported_permission_modes_for(
            agent, custom,
        ))
    })?;
    Ok(replacement)
}

impl SelectionInput {
    fn matches(&self, saved: &IntentSelection) -> bool {
        saved.agent == self.agent
            && saved.model == self.model
            && saved.reasoning_effort == self.reasoning_effort
            && saved.service_tier == self.service_tier
            && saved.managed_execution_permission == self.managed_execution_permission
    }
}

#[tauri::command(root = "crate")]
pub fn save_agent_intents(
    state: State<'_, RegistryState>,
    expected_revision: Revision,
    configuration: ConfigurationInput,
) -> Result<IntentProjection, crate::response::CommandError> {
    crate::command_error_scope!("save_agent_intents", {
        save(&state, expected_revision, configuration)?;
        projection(&state)
    })
}

pub(super) fn snapshot(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
) -> Result<sdable_core::session::IntentPromptSnapshot, ErrorInput> {
    state
        .agent_intents
        .verified()?
        .turn_snapshot(session)
        .map_err(ErrorInput::message)
}

#[cfg(test)]
mod tests;
