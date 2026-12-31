use super::*;
use agent_runtime::capabilities::{FormArgs, InteractionPayload, UrlArgs};
use sdable_core::error::ErrorInput;
use serde_json::{Value, json};
mod continuation_queue;

#[cfg(test)]
mod human_gate_tests;

pub(crate) fn tool(
    controller: Arc<agent_runtime::SessionController>,
    session_id: String,
    turn_id: String,
    form: bool,
) -> agents::DynamicTool {
    let (name, description, input_schema) = if form {
        (
            agents::SdableTool::RequestForm,
            "Ask the Human for several related non-secret fields and submit a durable request immediately. Set deferred=true only for a Change-bound workflow blocker. The request remains answerable after completion, interruption and reload. Accepting automatically continues the source Session in either mode. Responses arrive through Session context or an effective tool boundary. Use a flat requestedSchema with string, string enum, number, integer or boolean fields. Required fields and inclusive bounds are enforced. Unknown schema keywords are rejected. Do not request passwords, tokens or credentials. The eventual response uses MCP-style action accept/decline/cancel; only accept contains content. No answer grants execution permission, Definition confirmation or Accept.",
            form_schema(),
        )
    } else {
        (
            agents::SdableTool::RequestUrl,
            "Ask the Human to visit a relevant HTTPS page and submit a durable request immediately. Set deferred=true only for a Change-bound workflow blocker. The request remains answerable after completion, interruption and reload. Accepting automatically continues the source Session in either mode. Responses arrive through Session context or an effective tool boundary. The UI displays the URL for the Human to open; this tool does not browse, log in or execute remote actions. The eventual response uses action accept/decline/cancel and null content. Accept reports only the Human's response, not authenticated state or successful external completion; verify external results with an appropriate tool. Do not put credentials in the URL.",
            json!({"type":"object","additionalProperties":false,"required":["message","url"],"properties":{"deferred":{"type":"boolean","description":"True requires a Change-bound workflow Session. Otherwise the asynchronous request remains answerable across Turns."},"message":{"type":"string","minLength":1,"maxLength":2000},"url":{"type":"string","minLength":1,"maxLength":4096}}}),
        )
    };
    agents::DynamicTool {
        name: name.into(),
        description: description.into(),
        input_schema,
        effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
        action_execution_id: None,
        handler: agents::tool_handler(move |mut args| {
            let deferred = args
                .as_object_mut()
                .and_then(|object| object.remove("deferred"))
                .map(|value| {
                    value
                        .as_bool()
                        .ok_or_else(|| agents::tool_rejection("deferred must be boolean"))
                })
                .transpose()?
                .unwrap_or(false);
            let payload = if form {
                // Native elicitation and the durable tool share response validation,
                // but only the former negotiates multi-select and initial values.
                if args
                    .pointer("/requestedSchema/properties")
                    .and_then(Value::as_object)
                    .is_some_and(|fields| {
                        fields.values().any(|field| {
                            field.get("type").is_some_and(|kind| kind == "array")
                                || ["default", "minItems", "maxItems"]
                                    .iter()
                                    .any(|key| field.get(*key).is_some())
                        })
                    })
                {
                    return Err(agents::tool_rejection("Unsupported durable form field"));
                }
                InteractionPayload::Form(serde_json::from_value::<FormArgs>(args).map_err(
                    |error| {
                        agents::tool_rejection(format!(
                            "Invalid form interaction arguments: {error}"
                        ))
                    },
                )?)
            } else {
                InteractionPayload::Url(serde_json::from_value::<UrlArgs>(args).map_err(
                    |error| {
                        agents::tool_rejection(format!(
                            "Invalid URL interaction arguments: {error}"
                        ))
                    },
                )?)
            };
            controller.submit_durable_interaction(&session_id, &turn_id, payload, deferred, None)
        }),
    }
}
fn form_schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["message","requestedSchema"],"properties":{
        "deferred":{"type":"boolean","description":"True requires a Change-bound workflow Session. Otherwise the asynchronous request remains answerable across Turns."},"message":{"type":"string","minLength":1,"maxLength":2000},
        "requestedSchema":{"type":"object","additionalProperties":false,"required":["type","properties"],"properties":{
            "type":{"type":"string","enum":["object"]},
            "required":{"type":"array","items":{"type":"string"}},
            "properties":{"type":"object","minProperties":1,"maxProperties":12,"additionalProperties":{
                "type":"object","additionalProperties":false,"required":["type","title"],"properties":{
                    "type":{"type":"string","enum":["string","number","integer","boolean"]},
                    "title":{"type":"string","minLength":1,"maxLength":200},
                    "description":{"type":"string","minLength":1,"maxLength":1000},
                    "enum":{"type":"array","minItems":1,"maxItems":30,"items":{"type":"string","minLength":1,"maxLength":200}},
                    "minLength":{"type":"integer","minimum":0,"maximum":4000},"maxLength":{"type":"integer","minimum":0,"maximum":4000},
                    "minimum":{"type":"number"},"maximum":{"type":"number"}
                }
            }}
        }}
    }})
}

fn project_definition_result(request: &mut agent_runtime::InteractionRequest) {
    use sdable_core::session::InteractionResult;
    let action = request
        .definition_proposal
        .as_ref()
        .and_then(|proposal| proposal["decision"].as_str());
    let Some(action) = action else { return };
    request.processed = true;
    if request.result.is_none() {
        request.result = match action {
            "withdraw" => Some(InteractionResult::Withdrawn),
            "cancel" => Some(InteractionResult::Ignored),
            "accept" | "decline" => Some(InteractionResult::Answered {
                response: json!({"action":action,"content":null}),
            }),
            _ => None,
        };
    }
}

pub(super) fn enrich_session_definition_proposals(
    sessions: &agent_runtime::SessionController,
    changes: &control_plane::change::ChangeController,
    plans: Option<&sdable_core::session::DefinitionPlanRepository>,
    requests: &mut [agent_runtime::InteractionRequest],
) -> Result<(), ErrorInput> {
    for request in requests {
        if matches!(request.payload, InteractionPayload::DefinitionRevision(_)) {
            let id = sdable_core::session::SessionId::from(request.session_id.clone());
            let owner = sessions
                .read_session(&id)?
                .session(&id)
                .ok_or("Definition Session is unavailable")?;
            let plan_data = request_plan_data(plans, request)?;
            request.definition_proposal =
                changes
                    .authority
                    .read_owned(&owner.project_id, |authority| {
                        authority.with_read_snapshot(|repository| {
                            let store = crate::agent_runtime::SessionController::read_in(
                                repository,
                                &owner.project_id,
                                &sdable_core::session::SessionReadScope::Session(id.clone()),
                            )?;
                            let item = store
                                .interaction(&request.request_id)
                                .ok_or("Definition interaction is unavailable")?;
                            super::definition_revision::proposal_content(
                                repository,
                                &item,
                                plan_data.as_ref().map(|(version, decision, current)| {
                                    (version, decision.clone(), *current)
                                }),
                            )
                        })
                    })?;
            project_definition_result(request);
        }
    }
    Ok(())
}

fn request_plan_data(
    plans: Option<&sdable_core::session::DefinitionPlanRepository>,
    request: &agent_runtime::InteractionRequest,
) -> Result<
    Option<(
        sdable_core::session::RevisionPlanVersion,
        Option<(String, Option<String>)>,
        bool,
    )>,
    ErrorInput,
> {
    let Some(plans) = plans else {
        return Ok(None);
    };
    let InteractionPayload::DefinitionRevision(reference) = &request.payload else {
        return Ok(None);
    };
    let (Some(plan), Some(version)) = (
        reference.plan_id.as_deref(),
        reference.version_id.as_deref(),
    ) else {
        return Ok(None);
    };
    let Some(version) = plans
        .revision_plan_version(plan, version)
        .map_err(ErrorInput::source)?
    else {
        return Ok(None);
    };
    let decision = plans
        .revision_plan_decision(&version.version_id)
        .map_err(ErrorInput::source)?;
    let current = plans
        .eligible_revision_plan_version(
            &version.content.change_id,
            &version.plan_id,
            &version.version_id,
            &version.fingerprint,
        )
        .map_err(ErrorInput::source)?
        .is_some();
    Ok(Some((version, decision, current)))
}

pub(super) fn enrich_change_definition_proposals(
    sessions: &agent_runtime::SessionController,
    changes: &control_plane::change::ChangeController,
    plans: Option<&sdable_core::session::DefinitionPlanRepository>,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    requests: &mut [agent_runtime::InteractionRequest],
) -> Result<(), ErrorInput> {
    if !requests
        .iter()
        .any(|request| matches!(request.payload, InteractionPayload::DefinitionRevision(_)))
    {
        return Ok(());
    }
    let scope = sdable_core::session::SessionReadScope::Change(change.clone());
    sessions.read_scope(project, &scope)?;
    changes.authority.read_owned(project, |authority| {
        authority.with_read_snapshot(|repository| {
            let store =
                crate::agent_runtime::SessionController::read_in(repository, project, &scope)?;
            for request in requests {
                if matches!(request.payload, InteractionPayload::DefinitionRevision(_)) {
                    let item = store
                        .interaction(&request.request_id)
                        .ok_or_else(|| agents::tool_rejection("Interaction is unavailable"))?;
                    let plan_data = request_plan_data(plans, request)?;
                    request.definition_proposal = super::definition_revision::proposal_content(
                        repository,
                        &item,
                        plan_data.as_ref().map(|(version, decision, current)| {
                            (version, decision.clone(), *current)
                        }),
                    )?;
                    project_definition_result(request);
                }
            }
            Ok(())
        })
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_agent_interaction(
    app: tauri::AppHandle,
    session_id: String,
    include_definition_proposals: Option<bool>,
) -> Result<Vec<agent_runtime::InteractionRequest>, crate::response::CommandError> {
    crate::command_error_scope!("get_agent_interaction", async {
        crate::control_plane::blocking::run("get_agent_interaction", move || {
            let state = app.state::<RegistryState>();
            let mut requests = state.sessions.interactions_for_family(&session_id)?;
            if include_definition_proposals.unwrap_or(true) {
                let plans = requests
                    .first()
                    .and_then(|request| request.project_id.as_deref())
                    .map(|project| {
                        let project = ProjectId::from(project.to_owned());
                        let database =
                            crate::commands::definition_instructions::project_database_path(
                                &state, &project,
                            )?;
                        sdable_core::session::DefinitionPlanRepository::open(&database, &project)
                            .map_err(ErrorInput::source)
                    })
                    .transpose()?;
                enrich_session_definition_proposals(
                    &state.sessions,
                    &state.change,
                    plans.as_ref(),
                    &mut requests,
                )?;
            }
            Ok::<_, ErrorInput>(requests)
        })
        .await
    })
}
#[tauri::command(async, root = "crate")]
pub fn get_agent_permission_attention(
    state: State<'_, RegistryState>,
) -> Result<Vec<agent_runtime::PermissionAttention>, crate::response::CommandError> {
    crate::command_error_scope!("get_agent_permission_attention", {
        state.sessions.permission_attention()
    })
}

#[tauri::command(async, root = "crate")]
pub async fn respond_agent_interaction(
    state: State<'_, RegistryState>,
    session_id: String,
    request_id: String,
    response: Value,
) -> Result<Option<sdable_core::session::SessionEvent>, crate::response::CommandError> {
    let worker_app = state.app_handle.clone();
    crate::command_error_scope!("respond_agent_interaction", async {
        crate::control_plane::blocking::run("respond_agent_interaction", move || {
            let state = worker_app.state::<RegistryState>();
            let request = state
                .sessions
                .pending_interaction_for_family(&session_id, Some(&request_id))?
                .ok_or("Interaction is no longer active in this parent Session")?;
            if request.project_id.is_none()
                && matches!(
                    request.payload,
                    InteractionPayload::Form(_) | InteractionPayload::Url(_)
                )
            {
                state.sessions.respond_native_elicitation(
                    &request.session_id,
                    &request_id,
                    response,
                )?;
                return Ok(None);
            }
            if matches!(request.payload, InteractionPayload::DefinitionRevision(_)) {
                let item = state
                    .sessions
                    .read_session(&sdable_core::session::SessionId::from(
                        request.session_id.clone(),
                    ))?
                    .interaction(&request_id)
                    .ok_or("Definition interaction is unavailable")?;
                return super::definition_revision::process_interaction(&state, &item, response);
            }
            if request.project_id.is_some() {
                return Err(agents::tool_rejection("Persistent answers use process_session_interaction so sending cannot be bypassed"));
            }
            state
                .sessions
                .respond_interaction(&request.session_id, &request_id, response)
                .map(Some)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn open_agent_interaction_url(
    state: State<'_, RegistryState>,
    session_id: String,
    request_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("open_agent_interaction_url", async {
        let request = state
            .sessions
            .pending_interaction_for_family(&session_id, Some(&request_id))?
            .ok_or("Interaction is no longer active")?;
        if request.request_id != request_id {
            return Err(agents::tool_rejection("Interaction identity changed"));
        }
        request.payload.validate()?;
        let InteractionPayload::Url(args) = request.payload else {
            return Err(agents::tool_rejection("Interaction has no external URL"));
        };
        super::external_url::open(&args.url).await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_change_interactions(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    include_definition_proposals: Option<bool>,
) -> Result<Vec<agent_runtime::InteractionRequest>, crate::response::CommandError> {
    crate::command_error_scope!("get_change_interactions", async {
        crate::control_plane::blocking::run("get_change_interactions", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            ensure_registered_project(&state, &project)?;
            let mut requests = state.sessions.interactions_for_change(&project, &change)?;
            if include_definition_proposals.unwrap_or(true) {
                let database = crate::commands::definition_instructions::project_database_path(
                    &state, &project,
                )?;
                let plans =
                    sdable_core::session::DefinitionPlanRepository::open(&database, &project)
                        .map_err(ErrorInput::source)?;
                enrich_change_definition_proposals(
                    &state.sessions,
                    &state.change,
                    Some(&plans),
                    &project,
                    &change,
                    &mut requests,
                )?;
            }
            Ok::<_, ErrorInput>(requests)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn process_session_interaction(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    project_id: String,
    request_id: String,
    response: Value,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<Value, crate::response::CommandError> {
    let worker_app = state.app_handle.clone();
    let delivery_app = app.clone();
    crate::command_error_scope!("process_session_interaction", async {
        let (result, delivery) = crate::control_plane::blocking::run("process_session_interaction", move || {
            let state = worker_app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let item = state
                .sessions
                .read_scope(&project, &sdable_core::session::SessionReadScope::InteractionRequest(request_id.clone()))?
                .interaction(&request_id)
                .ok_or_else(|| agents::tool_rejection("Interaction is unavailable"))?;
            // Only an explicit null requests continuation without submitting a new answer.
            let retry = response.is_null();
            if item.kind == sdable_core::session::InteractionKind::DefinitionRevision {
                if !retry {
                    let event = super::definition_revision::process_interaction(&state, &item, response)?;
                    return Ok((json!({"processed":true,"sourceSessionId":item.source_session_id,"event":event,"continuation":null}), None));
                }
                let plan_data = super::definition_revision::plan_data_for(&state, &project, &item)
                    .ok()
                    .flatten();
                let proposal = state.change.authority.read_owned(&project, |repo| {
                    super::definition_revision::proposal_content(
                        repo,
                        &item,
                        plan_data
                            .as_ref()
                            .map(|(version, decision, current)| (version, decision.clone(), *current)),
                    )
                })?;
                if !proposal.is_some_and(|value| value["canContinueDraft"] == true) {
                    return Err(agents::tool_rejection("Source continuation requires an adopted Draft revision"));
                }
                let continuation = continue_interaction(&app, &state, &project, &item, output_locale)?;
                return Ok((json!({"processed":true,"sourceSessionId":item.source_session_id,"event":null,"continuation":continuation}), None));
            }
            let event = if retry {
                if item.result.is_none() {
                    return Err(agents::tool_rejection("An unanswered interaction needs a Human response"));
                }
                None
            } else {
                state.sessions.process_durable_interaction(&project, &request_id, response)?
            };
            let saved = state.sessions.read_scope(&project, &sdable_core::session::SessionReadScope::InteractionRequest(request_id.clone()))?
                .interaction(&request_id).ok_or("Interaction is unavailable")?;
            let send = saved.source_session_id.is_some() && saved.continuation.as_ref()
                .is_some_and(|intent| retry || (intent.turn_id.is_none() && intent.error.is_none()));
            let continuation = if send {
                Some(continue_interaction(&app, &state, &project, &saved, output_locale)?)
            } else {
                saved.continuation
            };
            let delivery = if send && item.is_async_modal() {
                saved.source_session_id.clone().zip(continuation.as_ref().and_then(|value| value.turn_id.clone()))
            } else { None };
            Ok((json!({"processed":true,"sourceSessionId":item.source_session_id,"event":event,"continuation":continuation}), delivery))
        }).await?;
        if let Some((source, message)) = delivery {
            super::session_message_queue::send_pending(delivery_app, source, message).await?;
        }
        Ok::<_, ErrorInput>(result)
    })
}

fn continue_interaction(
    app: &tauri::AppHandle,
    state: &RegistryState,
    project: &ProjectId,
    original: &sdable_core::session::SessionInteraction,
    locale: sdable_core::session_context::OutputLocale,
) -> Result<sdable_core::session::InteractionContinuation, ErrorInput> {
    use sdable_core::session::SessionReadScope;
    use sdable_core::session::{InteractionContinuation, SessionStatus};
    let id = &original.interaction_id;
    let scope = SessionReadScope::Project;
    let command = continuation_queue::command(id);
    let attempt: Result<_, ErrorInput> =
        state
            .sessions
            .with_scope_owned(project, &scope, |sessions| {
                let _admission = begin_project_execution_start(state, project)?;
                let item = sessions
                    .interaction(id)
                    .ok_or_else(|| agents::tool_rejection("Interaction is unavailable"))?;
                if let Some(prior) = item
                    .continuation
                    .as_ref()
                    .filter(|prior| prior.turn_id.is_some())
                {
                    item.source_session_id
                        .as_ref()
                        .ok_or("Interaction source Session is unknown")?;
                    let target = prior.turn_id.as_ref().unwrap();
                    if sessions.turn(target).is_none()
                        && sessions
                            .queued_message(item.source_session_id.as_ref().unwrap(), target)
                            .is_some_and(|message| {
                                message.state == sdable_core::session::QueueMessageState::Suspended
                            })
                    {
                        let previous = sessions.clone();
                        let retried = continuation_queue::publish(&previous, id, None, |next| {
                            sessions.persist(next)
                        });
                        return Ok((retried?, item.source_session_id));
                    }
                    return Ok((prior.clone(), item.source_session_id));
                }
                let source = item
                    .source_session_id
                    .as_ref()
                    .ok_or("Interaction source Session is unknown")?;
                let session = sessions
                    .session(source)
                    .ok_or("Interaction source Session is unavailable")?;
                if session.status == SessionStatus::Archived || session.is_legacy() {
                    return Err(agents::tool_rejection(
                        "Interaction source Session is unavailable for continuation",
                    ));
                }
                let latest = sessions
                    .turns_for_session(source)
                    .into_iter()
                    .max_by_key(|turn| turn.started_at_ms);
                let model = latest
                    .as_ref()
                    .and_then(|turn| turn.model.clone())
                    .or(session.model.clone())
                    .ok_or("Source Session has no selected model")?;
                let permission = latest
                    .as_ref()
                    .and_then(|turn| turn.permission_mode.clone())
                    .ok_or("Source Session has no current permission policy")?;
                let input = sdable_core::session::QueuedMessageInput {
                    intent_snapshot: Some(super::agent_intents::snapshot(state, &session)?),
                    model,
                    reasoning_effort: latest
                        .as_ref()
                        .and_then(|turn| turn.reasoning_effort.clone())
                        .or(session.reasoning_effort.clone()),
                    service_tier: latest
                        .as_ref()
                        .and_then(|turn| turn.service_tier.clone())
                        .or(session.service_tier.clone()),
                    content: agent_runtime::SessionController::ordinary_continuation_content(
                        &item,
                    )?
                    .unwrap_or_else(|| {
                        format!(
                            "{}\nInteraction: {id}",
                            crate::i18n::continue_interaction_command(locale).content
                        )
                    }),
                    images: vec![],
                    image_offsets: vec![],
                    output_locale: serde_json::to_value(locale)
                        .map_err(ErrorInput::from)?
                        .as_str()
                        .ok_or("Locale serialization failed")?
                        .to_owned(),
                    permission_mode: permission,
                };
                let previous = sessions.clone();
                let published = continuation_queue::publish(&previous, id, Some(input), |next| {
                    sessions.persist(next)
                });
                Ok((published?, Some(source.clone())))
            });
    match attempt {
        Ok((continuation, source)) => {
            if let Some(source) = source {
                super::session_message_queue::notify(app, state, &source);
                if !original.is_async_modal() {
                    super::session_message_queue::kick(app.clone(), source);
                }
            }
            Ok(continuation)
        }
        Err(error) => {
            let failure =
                sdable_core::error::ErrorScope::named("process_session_interaction").capture(error);
            let continuation = InteractionContinuation {
                command_id: command,
                turn_id: None,
                error: Some(
                    serde_json::to_value(crate::response::AppResponse::failure(locale, failure))
                        .map_err(ErrorInput::from)?,
                ),
            };
            state
                .sessions
                .with_scope_owned(project, &scope, |sessions| {
                    let mut next = sessions.clone();
                    if next
                        .interaction(id)
                        .and_then(|item| item.continuation)
                        .is_none_or(|prior| prior.turn_id.is_none())
                    {
                        next.record_interaction_continuation(id, continuation.clone())?;
                        sessions.persist(next)?;
                    }
                    Ok(())
                })?;
            Ok(continuation)
        }
    }
}
