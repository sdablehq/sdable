use super::*;
use sdable_core::error::ErrorInput;

mod attribution;
pub(super) mod context;
mod definition_plans;
mod initiative_plans;

const REQUEST_READY_SUBMIT_DESCRIPTION: &str = "Submit Ready for this worker's ImplementChange objective. Submit requires a requestKey, the complete Conventional Commit message for the Change, and a workReport with authorSummary, verification, and unresolvedGaps. A top-level status=continue means preparation needs attention and no request was admitted: follow the instruction, re-verify, and submit again. A receipt with status=working means this worker's Ready for the current work interval was admitted: end the Turn without polling or changing material. The Host starts independent Review after the Turn ends and releases its workspace. Repeating the same key and normalized payload returns the original receipt; changing either is rejected. After admission any needed repair goes to a new worker. To read a saved receipt later, use sdable_read_ready_receipt with requestKey and, when needed, objectiveExecutionId; reading never starts work. Only a saved result.status=ready means Ready. This does not perform Human Accept.";
const READ_READY_RECEIPT_DESCRIPTION: &str = "Read a durable Ready receipt in this Change with its requestKey and objectiveExecutionId. This never starts, resumes or submits Ready work. A delegated worker must report completion and observations to its parent Session; the parent coordinates a new Change-wide Ready submission. Preserve the receipt identities when querying historical status.";

pub(super) struct TurnTools {
    pub tools: Vec<agents::DynamicTool>,
    pub features: Vec<&'static str>,
    pub review_report_error: Option<super::evidence_review_submission::ReportError>,
    pub _preview_session: Option<preview_agent_session::PreviewTurnGuard>,
}

pub(crate) fn bind_execution_admission(
    tools: &mut [agents::DynamicTool],
    controller: &Arc<agent_runtime::SessionController>,
    session: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
) {
    for tool in tools {
        let handler = Arc::clone(&tool.handler);
        let controller = Arc::clone(controller);
        let session = session.clone();
        let turn = turn.clone();
        let operation = tool.name.to_string();
        tool.handler = Arc::new(move |arguments| {
            if let Err(admission) = super::command_support::require_bound_tool_turn_in_sessions(
                &controller,
                &session,
                &turn,
                &operation,
            ) {
                if let Some(outcome) = super::project_plan_submission::replay(
                    &controller,
                    &session,
                    &operation,
                    arguments.clone(),
                )? {
                    return Ok(outcome);
                }
                return Err(admission);
            }
            let outcome = handler(arguments)?;
            attribution::project(&controller, &session.id, &turn, outcome)
        });
    }
}

fn attach_interaction_answers(
    tools: &mut [agents::DynamicTool],
    controller: &Arc<agent_runtime::SessionController>,
    source: &sdable_core::session::SessionId,
) {
    for tool in tools {
        let handler = tool.handler.clone();
        let controller = Arc::clone(controller);
        let source = source.clone();
        tool.handler = Arc::new(move |arguments| {
            let result = handler(arguments);
            let answers = match controller.undelivered_interaction_answers(&source) {
                Ok(answers) => answers,
                Err(handling) => return interaction_read_failure(result, handling),
            };
            let mut result = result?;
            if answers.as_array().is_some_and(|items| !items.is_empty()) {
                if let Some(object) = result
                    .data
                    .as_mut()
                    .and_then(serde_json::Value::as_object_mut)
                {
                    object.insert("humanInteractions".into(), answers);
                } else {
                    result.data =
                        Some(serde_json::json!({"result":result.data,"humanInteractions":answers}));
                }
            }
            Ok(result)
        });
    }
}

pub(crate) fn finalize_standard_tools(
    tools: &mut Vec<agents::DynamicTool>,
    controller: &Arc<agent_runtime::SessionController>,
    source: &sdable_core::session::SessionId,
    include_catalog: bool,
) -> Result<(), ErrorInput> {
    if include_catalog {
        agent_runtime::capabilities::attach_catalog(tools)?;
    }
    attach_interaction_answers(tools, controller, source);
    Ok(())
}

fn interaction_read_failure(
    result: Result<agents::ToolOutcome, ErrorInput>,
    handling: ErrorInput,
) -> Result<agents::ToolOutcome, ErrorInput> {
    match result {
        Ok(completed) => {
            let mut error = crate::response::transport_error(
                sdable_core::error::ErrorScope::named("agentToolFailed"),
                handling,
            );
            match serde_json::to_value(&completed) {
                Ok(value) => error.context["completedToolOutcome"] = value,
                Err(serialization) => error.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed")
                        .capture(serialization),
                ),
            }
            Err(error.into())
        }
        Err(primary) => Err(ErrorInput::combined(
            "Tool failed and Human answers could not be read",
            vec![primary, handling],
        )),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn assemble(
    app: &tauri::AppHandle,
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    context: &sdable_core::session_context::SessionContextEnvelope,
    output_locale: sdable_core::session_context::OutputLocale,
    turn_id: &sdable_core::session::TurnId,
    role: &agent_runtime::capabilities::SessionRoleContract,
) -> Result<TurnTools, ErrorInput> {
    use agent_runtime::capabilities::{ContextSource, RoleGrant};
    use agents::SdableTool;
    let verify_candidate_available = if role.context != ContextSource::EvidenceReview
        && context.current_stage == Some(sdable_core::authority::Stage::Running)
        && context
            .change
            .as_ref()
            .is_some_and(|change| !change.requirement_keys.is_empty())
    {
        state
            .change
            .gate_configuration(&session.project_id)?
            .gate(&session.project_id)
            .is_some()
    } else {
        false
    };
    let sdable_workflow = registered_project_source(state, &session.project_id)
        .ok()
        .and_then(|source| sdable_core::openspec::governance_selection(&source).ok())
        .is_some_and(|selection| selection.schema == sdable_core::openspec::SDABLE_SCHEMA_NAME);
    let resolved = agent_runtime::capabilities::resolve_surface(
        session,
        context.current_stage,
        agent_runtime::capabilities::ToolFacts {
            verify_candidate_available,
            preview_enabled: state.application_configuration.preview_enabled(),
            sdable_workflow,
        },
    )?;
    let selected = &resolved.tools;
    let has = |tool: SdableTool| selected.iter().any(|name| name.as_str() == tool.as_str());
    if role.context == ContextSource::EvidenceReview {
        role.require(RoleGrant::SubmitEvidenceReview)?;
        let (tool, report_error) =
            super::evidence_review_submission::tool(app, state, session, turn_id)?;
        let mut tools = vec![tool];
        if has(SdableTool::ListCapabilities) {
            agent_runtime::capabilities::attach_catalog(&mut tools)?;
        }
        validate_selected(selected, &tools)?;
        return Ok(TurnTools {
            tools,
            features: resolved.features,
            review_report_error: Some(report_error),
            _preview_session: None,
        });
    }
    role.require(RoleGrant::StandardTools)?;
    let session_id = session.id.clone();
    let mut dynamic_tools = Vec::new();
    let mut preview_session = None;
    if has(SdableTool::RequestUserInput) {
        super::agent_user_input::append_tool(state, session, turn_id, &mut dynamic_tools);
    }
    for form in [true, false] {
        if !has(if form {
            SdableTool::RequestForm
        } else {
            SdableTool::RequestUrl
        }) {
            continue;
        }
        dynamic_tools.push(super::agent_interaction::tool(
            Arc::clone(&state.sessions),
            session.id.as_str().into(),
            turn_id.as_str().into(),
            form,
        ));
    }
    if has(SdableTool::ReadContext) || has(SdableTool::ReadContextBatch) {
        agent_context::append_context_tool(
            &app,
            &session,
            turn_id,
            output_locale,
            &mut dynamic_tools,
            selected,
        );
    }

    if has(SdableTool::GetOpenspecDefinitionInstructions)
        && matches!(
            context.current_stage,
            Some(
                sdable_core::authority::Stage::Draft
                    | sdable_core::authority::Stage::Running
                    | sdable_core::authority::Stage::Ready
            )
        )
    {
        let instruction_app = app.clone();
        let instruction_session = session.clone();
        let instruction_turn = turn_id.clone();
        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
            name: PREPARE_DEFINITION_TOOL.into(),
            description: "Prepare revision material for this Change's title, Description or OpenSpec documents. Host binds the current effective material and the exact destination commit, saves this Turn's basis, and returns the writing requirements and Current Spec directory. To revise documents, read the prepared original Current Specs through the context tools and submit a proposal with sdable_propose_definition_revision; preparation alone does not confirm or apply anything. Any material change after preparation requires preparing again, so regenerate the proposal from a new preparation. Every proposal needs separate Human confirmation.".to_owned(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |_| super::definition_instructions::prepare_revision_instructions(&instruction_app, &instruction_session, &instruction_turn)),
        });
    }
    if has(SdableTool::ProposeDefinitionRevision) && session.change_id().is_some() {
        super::definition_revision::append_tool(app, state, session, turn_id, &mut dynamic_tools)?;
    }
    if has(SdableTool::ReportBlocker) {
        let blocker_app = app.clone();
        let blocker_session = session.clone();
        let blocker_turn = turn_id.clone();
        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
            name: REPORT_BLOCKER_TOOL.into(),
            description: concat!(
                "Report the current Human-only blockers together. Give each decision, permission, or missing input its own item. ",
                "Use the field descriptions to make the request actionable without the chat transcript. ",
                "Include only unresolved decisions, permissions, or information that autonomous work cannot supply. ",
                "Do not include overall Ready status, unchanged Definition/OpenSpec, workspace edits, Evidence status, ordinary remaining Agent work, or Turn-ending summaries. ",
                "Do not submit merely because one Turn is ending. A report persists each item as an independent deferred blocker and returns immediately. ",
                "It preserves the objective and makes the dependent step wait for the Coordinator. Continue independent work or end the Turn.",
                "\n\nExample report (JSON):\n",
                r#"{
  "blockers": [
    {
      "title": "Decide whether to design per-plan cancellation",
      "explanation": "Two plans can share one Agent run, so I cannot design a fix that stops only one plan without deciding how each plan will run. Stopping the shared run would stop both plans.\n\nDiscarding one plan's output would still leave its generation running.",
      "humanAction": "- **Prepare a design for review.** I will propose running each plan independently so it can be stopped independently. Implementation will wait for your confirmation.\n- **Defer the fix.** The current cancellation behavior stays in place.\n\nYou can reply in your own words, including to suggest another approach."
    }
  ]
}"#
            ).to_owned(),
            input_schema: serde_json::json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["blockers"],
                "properties": {
                    "blockers": { "type": "array", "minItems": 1, "maxItems": 8, "items": {
                        "type": "object", "additionalProperties": false,
                        "required": ["title", "explanation", "humanAction"],
                        "properties": {
                            "title": { "type": "string", "minLength": 1, "maxLength": 120,
                                "description": "Name the specific decision, permission, or information you need. Use the reader's language." },
                            "explanation": { "type": "string", "minLength": 1, "maxLength": 1200,
                                "description": "In one or two sentences in the first paragraph, state what you observed, which step is blocked, and what the practical consequence is. Put optional background, reproduction details, and evidence in later paragraphs separated by a blank line." },
                            "humanAction": { "type": "string", "minLength": 1, "maxLength": 600,
                                "description": "State the requested action or ask one direct question if a single input is missing. For a decision, put each option on its own Markdown bullet line and say what happens if the Human chooses it. Invite the Human to reply in their own words without requiring an exact phrase." }
                        }
                    } }
                }
            }),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                let blockers: Vec<sdable_core::work_round::HumanBlockerInput> = serde_json::from_value(
                    arguments.get("blockers").cloned().ok_or_else(|| agents::tool_rejection("blockers are required"))?,
                ).map_err(|error| { let detail = format!("invalid Human blockers: {error}"); agents::tool_rejection(detail) })?;
                report_implement_change_blocker(&blocker_app, &blocker_session, &blocker_turn, &blockers)
            }),
        });
    }
    if has(SdableTool::ReadReadyReceipt)
        && let Some(change_id) = session.change_id().cloned()
    {
        let ready_app = app.clone();
        let ready_execution_id = active_implement_change_execution(state, &change_id, &session_id)?
            .map(|execution| execution.id.as_str().to_string());
        let ready_session = session.clone();
        let ready_turn = turn_id.clone();
        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::read_only(Some(false)),
            name: READ_READY_RECEIPT_TOOL.into(),
            description: READ_READY_RECEIPT_DESCRIPTION.to_owned(),
            input_schema: serde_json::json!({
                "type": "object", "additionalProperties": false,
                "required": ["requestKey"],
                "properties": {
                    "requestKey": {"type":"string", "minLength":1, "maxLength":128},
                    "objectiveExecutionId": {"type":"string", "minLength":1, "description":"The objectiveExecutionId from a saved receipt; omit to use the current active objective when one exists."}
                }
            }),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                super::ready_request::handle(&ready_app, &ready_session, &ready_turn, ready_execution_id.as_deref(), output_locale, "status", arguments)
            }),
        });
    }
    if has(SdableTool::SubmitReadyRequest) && session.change_id().is_some() {
        let ready_app = app.clone();
        let ready_session = session.clone();
        let ready_turn = turn_id.clone();
        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, None, None, Some(true)),
            name: SUBMIT_READY_REQUEST_TOOL.into(),
            description: REQUEST_READY_SUBMIT_DESCRIPTION.to_owned(),
            input_schema: serde_json::json!({
                "type": "object", "additionalProperties": false,
                "required": ["requestKey", "commitMessage", "workReport"],
                "properties": {
                    "requestKey": {"type":"string", "minLength":1, "maxLength":128},
                    "commitMessage": {"type":"string", "description":"Complete Conventional Commit message for the entire Change, including body and applicable breaking footer. Reuse the same normalized message with the same requestKey."},
                    "workReport": {"type":"object", "additionalProperties": false, "required": ["authorSummary","verification","unresolvedGaps"], "description":"Handoff report for the next worker. Not Ready evidence and does not replace commitMessage or the formal Review.","properties": {"authorSummary":{"type":"string","minLength":1},"verification":{"type":"string","minLength":1},"unresolvedGaps":{"type":"string","minLength":1}}}
                }
            }),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                super::ready_request::handle(&ready_app, &ready_session, &ready_turn, None, output_locale, "submit", arguments)
            }),
        });
    }
    if has(SdableTool::RecordGuide)
        && let Some(change_id) = context.change.as_ref().map(|change| change.id.clone())
    {
        let guide_app = app.clone();
        let guide_project_id = session.project_id.clone();
        dynamic_tools.push(agents::DynamicTool {
                effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
                name: RECORD_GUIDE_TOOL.into(),
                description: ("Record Guide only after a real path has been confirmed. Sdable owns executable observation/input capabilities; Guide owns the semantic path from an initial scene to a target scene. mode=create proposes broad semantic experience for one current Requirement; mode=update proposes a replacement path for guideId at guideRevision after confirming the changed path. Do not store process IDs, selectors, coordinates, ports, or absolute paths. mode=use records that one accepted Guide revision actually helped this Requirement. Agent records remain Draft until Human Accept.").to_owned(),
                input_schema: serde_json::json!({ "type": "object", "additionalProperties": false, "required": ["mode", "requirementKey"], "properties": {
                    "mode": { "type": "string", "enum": ["create", "update", "use"] }, "requirementKey": { "type": "string", "minLength": 1 },
                    "guideId": { "type": "string" }, "guideRevision": { "type": "integer" },
                    "title": { "type": "string" }, "body": { "type": "string", "description": "Natural Markdown guidance: useful starting conditions, steps, arrival signs and side effects. No fixed template required." }
                } }),
                action_execution_id: None,
                handler: agents::tool_handler(move |arguments| record_guide_from_agent(&guide_app, &guide_project_id, &change_id, arguments)),
            });
    }
    if let Some(change_id) = context.change.as_ref().map(|change| change.id.clone()) {
        preview_session = preview_agent_session::append_tools(
            app,
            session,
            &change_id,
            turn_id,
            &mut dynamic_tools,
            selected,
        );
        if has(SdableTool::PrepareTerminalCapture) {
            let capture_app = app.clone();
            let capture_project_id = session.project_id.clone();
            let capture_change_id = change_id.clone();
            let capture_session = session.clone();
            let capture_turn = turn_id.clone();
            dynamic_tools.push(agents::DynamicTool {
                    effects: agents::ToolEffects::new(false, Some(false), Some(true), None),
                    name: PREPARE_TERMINAL_CAPTURE_TOOL.into(),
                    description: ("Reserve one managed log file for a verification command in this exact Running Attempt before the command starts. Run the command with its combined output redirected to outputPath (for example: pnpm test > \"$outputPath\" 2>&1), then submit kind=terminal with the same captureId and an author summary. Retrying the same requestKey returns the original path and never truncates bytes already written. Reservation and writing do not create Evidence. When the file is missing after a Host restart, request a new log with a different requestKey.").to_owned(),
                    input_schema: serde_json::json!({
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["requestKey"],
                        "properties": {
                            "requestKey": { "type": "string", "minLength": 1, "maxLength": 128, "description": "Unique canonical key for this log allocation; reuse it only to resume the same allocation." }
                        }
                    }),
                    action_execution_id: None,
                    handler: agents::tool_handler(move |arguments| {
                        let arguments: PrepareTerminalCaptureArguments = serde_json::from_value(arguments)
                            .map_err(|error| {
                                agents::tool_rejection(format!("invalid terminal capture request: {error}"))
                            })?;
                        let state = capture_app.state::<RegistryState>();
                        super::command_support::require_bound_tool_turn(
                            &state,
                            &capture_session,
                            &capture_turn,
                            "Terminal capture preparation",
                        )?;
                        super::terminal_capture::prepare(
                            &state,
                            &capture_project_id,
                            &capture_change_id,
                            &arguments.request_key,
                        )
                        .and_then(|prepared| serde_json::to_value(prepared).map_err(ErrorInput::from))
                    }),
                });
        }
        if has(SdableTool::SubmitEvidence) {
            let submit_app = app.clone();
            let submit_session_id = session.id.clone();
            let submit_project_id = session.project_id.as_str().to_string();
            let submit_change_id = context
                .change
                .as_ref()
                .expect("Running focus has a Change identity")
                .id
                .as_str()
                .to_string();
            dynamic_tools.push(agents::DynamicTool {
                    effects: agents::ToolEffects::new(false, Some(false), None, Some(false)),
                    name: SUBMIT_EVIDENCE_TOOL.into(),
                    description: ("Submit one real observation for this exact Running Change. Text and images are inline: kind=text with content, or kind=image with the original image data URI. Code is submitted by reference: kind=code with a repository-relative path, optional commit (a complete 40- or 64-character hexadecimal commit identity; uppercase is normalized to lowercase; omit to use the admission-time worktree; a malformed or incomplete identity is rejected with evidence.commit before any repository read, while an identity Git proves to be abbreviated is rejected as input after resolution), and an optional 1-based inclusive startLine/endLine range. Terminal output is submitted by reference: call sdable_prepare_terminal_capture before the command, redirect its output to outputPath, then submit kind=terminal with that captureId and an optional range. Host reads and snapshots the original bytes; inline code/terminal content is no longer accepted. For Preview screenshots use evidence: {captureId, summary}; Host validates capture-time basis and image digest and stores the original image with linked capture facts. Every evidence input requires an author summary: after trimming, 1-160 Unicode characters, single-paragraph plain text without line breaks; never truncate it. Preserve major limitations in the summary. Evidence is stored once. Non-capture submissions require a unique top-level requestKey and reuse it after an uncertain response; the same key with different source, range, content or summary is rejected. A reference retry returns the first snapshot even after its source changed or was cleaned up. Capture retries derive their stable key from the capture and bindings; changing summary under that identity is rejected. Optional bindings associate it with frozen Requirement keys. Explain the promise, actual verification, observation and implication in human-readable applicabilityRationale; retain material limitations. Host derives identities and current material basis. Request Ready to obtain independent semantic review; repair any returned gaps. Omit bindings when the observation should be recorded before applicability is known.").to_owned(),
                    input_schema: serde_json::json!({
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["evidence"],
                        "properties": {
                            "requestKey": { "type": "string", "minLength": 1, "maxLength": 128, "description": "Required for text, image, code and terminal evidence; reuse it only to retry this submission." },
                            "evidence": { "oneOf": [
                                { "type": "object", "additionalProperties": false,
                                  "required": ["kind", "summary", "content"], "properties": {
                                    "kind": { "type": "string", "enum": ["text", "image"] },
                                    "summary": { "type": "string", "description": "Author observation and material limits; trimmed 1-160 Unicode characters, single-paragraph plain text without line breaks. Validated by Core; no truncation." },
                                    "content": { "type": "string", "minLength": 1, "description": "For an inline image, supply the original image as a base64 data URI with its image MIME type (e.g. data:image/png;base64,...)." }
                                  } },
                                { "type": "object", "additionalProperties": false,
                                  "required": ["kind", "summary", "path"], "properties": {
                                    "kind": { "type": "string", "enum": ["code"] },
                                    "summary": { "type": "string", "description": "Author observation and material limits; trimmed 1-160 Unicode characters, single-paragraph plain text without line breaks." },
                                    "path": { "type": "string", "minLength": 1, "description": "Repository-relative POSIX path of one regular source file." },
                                    "commit": { "type": "string", "pattern": "^(?!(?:0{40}|0{64})$)(?:[0-9a-fA-F]{40}|[0-9a-fA-F]{64})$", "description": "Complete 40- or 64-character hexadecimal commit identity that is not all zeros; uppercase is normalized to lowercase. Omit to read the admission-time worktree. A malformed or incomplete identity is rejected with evidence.commit before Host reads the repository; an identity Git resolves to a longer complete identity is rejected as abbreviated input." },
                                    "range": { "type": "object", "additionalProperties": false, "required": ["startLine", "endLine"], "properties": { "startLine": { "type": "integer", "minimum": 1 }, "endLine": { "type": "integer", "minimum": 1 } }, "description": "Optional 1-based inclusive line interval of the source; omit for the full source." }
                                  } },
                                { "type": "object", "additionalProperties": false,
                                  "required": ["kind", "summary", "captureId"], "properties": {
                                    "kind": { "type": "string", "enum": ["terminal"] },
                                    "summary": { "type": "string", "description": "Author observation and material limits; trimmed 1-160 Unicode characters, single-paragraph plain text without line breaks." },
                                    "captureId": { "type": "string", "minLength": 1, "description": "Registration returned by sdable_prepare_terminal_capture for this Attempt." },
                                    "range": { "type": "object", "additionalProperties": false, "required": ["startLine", "endLine"], "properties": { "startLine": { "type": "integer", "minimum": 1 }, "endLine": { "type": "integer", "minimum": 1 } }, "description": "Optional 1-based inclusive line interval of the source; omit for the full source." }
                                  } },
                                { "type": "object", "additionalProperties": false,
                                  "required": ["captureId", "summary"], "properties": {
                                    "captureId": { "type": "string", "minLength": 1 },
                                    "summary": { "type": "string", "description": "Author observation and material limits shared by image and facts; trimmed 1-160 Unicode characters, single-paragraph plain text without line breaks. Validated by Core; no truncation." }
                                  } }
                            ] },
                            "bindings": {
                                "type": "array",
                                "default": [],
                                "items": {
                                    "type": "object",
                                    "additionalProperties": false,
                                    "required": ["requirementKey", "applicabilityRationale"],
                                    "properties": {
                                        "requirementKey": { "type": "string", "minLength": 1 },
                                        "applicabilityRationale": { "type": "string", "minLength": 1 },
                                        "limitations": { "type": "array", "default": [], "items": { "type": "string", "minLength": 1 } }
                                    }
                                }
                            }
                        }
                    }),
                    action_execution_id: None,
                    handler: agents::tool_handler(move |arguments| {
                        let arguments: SubmitEvidenceToolArguments = serde_json::from_value(arguments)
                            .map_err(|error| { let detail = format!("invalid Evidence submission: {error}"); agents::tool_rejection(detail) })?;
                        let command = match &arguments.evidence {
                            super::capture_evidence::SubmissionInput::Capture(_) => runtime_event_id("submit-evidence"),
                            _ => {
                                let key = arguments.request_key.as_deref()
                                    .filter(|key| !key.is_empty() && key.len() <= 128 && key.trim() == *key)
                                    .ok_or_else(|| agents::tool_rejection("Evidence requires a canonical requestKey of at most 128 bytes"))?;
                                format!("inline-evidence:{submit_change_id}:{key}")
                            }
                        };
                        let state = submit_app.state::<RegistryState>();
                        agents::continue_on_git_change(super::capture_evidence::submit(
                            &state,
                            submit_project_id.clone(),
                            submit_change_id.clone(),
                            arguments.evidence,
                            arguments.bindings,
                            command,
                            Some(submit_session_id.clone()),
                        ), "Git material changed. Read the current material and confirm the evidence still applies before retrying. Capture again if the evidence was collected on older material.")
                    }),
                });
        }
        if has(SdableTool::BindEvidence) {
            let bind_app = app.clone();
            let bind_project_id = session.project_id.as_str().to_string();
            let bind_change_id = context
                .change
                .as_ref()
                .expect("Running focus has a Change identity")
                .id
                .as_str()
                .to_string();
            dynamic_tools.push(agents::DynamicTool {
                    effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
                    name: BIND_EVIDENCE_TOOL.into(),
                    description: ("Bind an existing Evidence observation from this exact Running Change to frozen Requirement keys. Explain the full proof chain in human-readable applicabilityRationale and retain material limitations. Host preserves Evidence identity and derives current material basis. Bindings do not decide Requirement status; request Ready for independent semantic review, then repair returned gaps.").to_owned(),
                    input_schema: serde_json::json!({
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["evidenceId", "bindings"],
                        "properties": {
                            "evidenceId": { "type": "string", "minLength": 1 },
                            "bindings": {
                                "type": "array",
                                "minItems": 1,
                                "items": {
                                    "type": "object",
                                    "additionalProperties": false,
                                    "required": ["requirementKey", "applicabilityRationale"],
                                    "properties": {
                                        "requirementKey": { "type": "string", "minLength": 1 },
                                        "applicabilityRationale": { "type": "string", "minLength": 1 },
                                        "limitations": { "type": "array", "default": [], "items": { "type": "string", "minLength": 1 } }
                                    }
                                }
                            }
                        }
                    }),
                    action_execution_id: None,
                    handler: agents::tool_handler(move |arguments| {
                        let arguments: BindEvidenceToolArguments = serde_json::from_value(arguments)
                            .map_err(|error| { let detail = format!("invalid Evidence binding: {error}"); agents::tool_rejection(detail) })?;
                        let state = bind_app.state::<RegistryState>();
                        agents::continue_on_git_change(bind_evidence_inner(
                            &state,
                            bind_project_id.clone(),
                            bind_change_id.clone(),
                            arguments.evidence_id,
                            arguments.bindings,
                            runtime_event_id("bind-evidence"),
                        ).and_then(|result| serde_json::to_value(result).map_err(ErrorInput::from)),
                        "Git material changed. Read the current material and recheck the applicability of this Evidence before binding it.")
                    }),
                });
        }
        if has(SdableTool::VerifyCandidate) {
            let verify_app = app.clone();
            let verify_project_id = session.project_id.as_str().to_string();
            let verify_change_id = context
                .change
                .as_ref()
                .expect("Running focus has a Change identity")
                .id
                .as_str()
                .to_string();
            dynamic_tools.push(agents::DynamicTool {
                    effects: agents::ToolEffects::new(false, None, Some(false), Some(true)),
                    name: VERIFY_CANDIDATE_TOOL.into(),
                    description: ("Request Candidate verification for this exact bound Running Change. It accepts no command, working directory, Project, Change, Attempt, Requirement, material basis, configuration basis, or ActionExecution parameters. Host derives the configured project gate and all authority bindings, runs it in the managed worktree, and records the existing VerifyCandidate ActionExecution. A successful result is not Ready or Human Accept.").to_owned(),
                    input_schema: serde_json::json!({ "type": "object", "additionalProperties": false, "properties": {} }),
                    action_execution_id: None,
                    handler: agents::tool_handler(move |_| {
                        let state = verify_app.state::<RegistryState>();
                        agents::continue_on_git_change(verify_candidate_blocking(
                            &state,
                            verify_project_id.clone(),
                            verify_change_id.clone(),
                            runtime_event_id("verify-candidate"),
                        ),
                        "Git material changed before Candidate verification started. Read the current material and request verification again.")
                    }),
                });
        }
    }
    super::session_workspace::append(app, session, selected, &mut dynamic_tools);
    super::ideas::append(app, session, selected, &mut dynamic_tools);
    super::exploration::append(app, session, selected, &mut dynamic_tools);
    initiative_plans::append(app, session, turn_id, selected, &mut dynamic_tools);
    definition_plans::append(
        app,
        session,
        turn_id,
        selected,
        output_locale,
        &mut dynamic_tools,
    )?;
    if has(SdableTool::CreateChange) {
        let tool_app = app.clone();
        let tool_session = session.clone();
        let tool_turn_id = turn_id.clone();
        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
            name: CREATE_CHANGE_TOOL.into(),
            description: (super::project_definition::creation_description()).to_owned(),
            input_schema: super::project_definition::creation_schema(),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                create_change_from_chat(
                    &tool_app,
                    &tool_session,
                    &tool_turn_id,
                    output_locale,
                    arguments,
                )
            }),
        });
    }
    if has(SdableTool::CreatePrinciple) {
        let tool_app = app.clone();
        let tool_project_id = session.project_id.clone();
        dynamic_tools.push(agents::DynamicTool {
                effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
                name: CREATE_PRINCIPLE_TOOL.into(),
                description: ("Create one project Principle through Sdable Core after the Human has clearly requested and agreed to its exact title and content. The title is a concise navigation label; content is the complete Human-maintained development instruction. This action does not create or bind a Change.").to_owned(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["title", "content"],
                    "properties": {
                        "title": { "type": "string", "minLength": 1 },
                        "content": { "type": "string", "minLength": 1 }
                    }
                }),
                action_execution_id: None,
                handler: agents::tool_handler(move |arguments| {
                    create_principle_from_chat(&tool_app, &tool_project_id, arguments)
                }),
            });
    }
    append_workspace_assistant_tools(&app, &session, &context, &mut dynamic_tools, selected);
    super::subagents::append_tools(
        app,
        state,
        session,
        turn_id,
        output_locale,
        &mut dynamic_tools,
        selected,
    )?;
    super::definition_revision::attach_notices(app, session, &mut dynamic_tools);
    finalize_standard_tools(
        &mut dynamic_tools,
        &state.sessions,
        &session.id,
        has(SdableTool::ListCapabilities),
    )?;
    validate_selected(selected, &dynamic_tools)?;
    Ok(TurnTools {
        tools: dynamic_tools,
        features: resolved.features,
        review_report_error: None,
        _preview_session: preview_session,
    })
}

fn validate_selected(
    selected: &[agents::ToolName],
    tools: &[agents::DynamicTool],
) -> Result<(), ErrorInput> {
    let expected: std::collections::BTreeSet<_> = selected.iter().cloned().collect();
    let actual: std::collections::BTreeSet<_> =
        tools.iter().map(|tool| tool.name.clone()).collect();
    if expected.len() != selected.len() || actual.len() != tools.len() || expected != actual {
        return Err(ErrorInput::message(format!(
            "SessionFeature tool assembly mismatch: selected={expected:?}, constructed={actual:?}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
