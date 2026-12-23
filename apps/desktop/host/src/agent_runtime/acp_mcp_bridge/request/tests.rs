#![cfg(test)]
use super::*;
use sdable_core::error::ErrorScope;
use std::{error::Error, fmt, sync::atomic::AtomicUsize};

#[test]
fn rejection_outcome_preserves_structured_context() {
    let mut error = ErrorScope::named("evidenceReviewInvalidResult")
        .rejection("Review must explain its codebase decision and every Requirement");
    error.context = json!({
        "missingRequirementKeys": ["requirement:expected"],
        "unexpectedRequirementKeys": ["requirement:supplied"],
    });
    let mut refusal = sdable_core::error::OperationRejection::from_input(error.into());
    refusal.data = Some(json!({"issues":["wrong Requirement"]}));
    let input = ErrorInput::source(refusal);
    let raw = input.clone();
    let handlers: [agents::ToolHandler; 2] = [
        Arc::new(move |_| Err(raw.clone())),
        agents::tool_handler(move |_| Err::<Value, _>(input.clone())),
    ];
    let results = handlers.map(|handler| {
        let tool = agents::DynamicTool {
            name: agents::ToolName::test("probe"),
            description: "Refusal projection".into(),
            input_schema: json!({"type":"object"}),
            effects: agents::ToolEffects::unknown(),
            action_execution_id: None,
            handler,
        };
        let session = "mcp-projection-equivalence";
        mcp_registry::publish(session, Arc::new(vec![tool]));
        let result = bridge_response(session, &json!({"name":"probe"}));
        mcp_registry::clear(session);
        result
    });
    let [outcome, adapted] = results;
    assert_eq!(adapted, outcome);
    assert_eq!(outcome["data"]["issues"], json!(["wrong Requirement"]));
    assert_eq!(outcome["isError"], true);
    assert_eq!(
        outcome["data"]["diagnostic"]["context"]["missingRequirementKeys"],
        json!(["requirement:expected"])
    );
    assert_eq!(
        outcome["data"]["diagnostic"]["context"]["unexpectedRequirementKeys"],
        json!(["requirement:supplied"])
    );
}

#[test]
fn provider_schema_drops_root_composition_and_keeps_nested_shape() {
    let schema = json!({
        "type":"object",
        "properties":{
            "request":{
                "type":"object",
                "oneOf":[{"required":["a"]},{"required":["b"]}]
            }
        },
        "oneOf":[{"required":["a"]}],
        "anyOf":[{"required":["b"]}],
        "allOf":[{"required":["c"]}],
        "if":{"required":["a"]},
        "then":{"required":["b"]},
        "else":{"required":["c"]}
    });
    let projected = provider_tool_schema(&schema);
    for key in ["oneOf", "anyOf", "allOf", "if", "then", "else"] {
        assert!(projected.get(key).is_none(), "root {key} must be projected");
    }
    assert_eq!(
        projected.pointer("/properties/request/oneOf"),
        schema.pointer("/properties/request/oneOf"),
        "nested composition retains its producer shape"
    );
    assert_eq!(projected["type"], "object");
    assert_eq!(projected["properties"], schema["properties"]);
}

#[test]
fn capability_and_mcp_discovery_share_producer_effects() {
    for effects in [
        agents::ToolEffects::read_only(Some(false)),
        agents::ToolEffects::read_only(Some(true)),
        agents::ToolEffects::new(false, Some(false), None, Some(false)),
        agents::ToolEffects::new(false, Some(true), Some(true), Some(true)),
        agents::ToolEffects::unknown(),
    ] {
        let tool = agents::DynamicTool {
            name: agents::ToolName::test("effects-probe"),
            description: "Effect projection fixture".into(),
            input_schema: json!({"type":"object"}),
            effects,
            action_execution_id: None,
            handler: agents::tool_handler(|_| Ok(json!({}))),
        };
        let mcp = bridge_tool_definition(&tool);
        let mut tools = vec![tool];
        crate::agent_runtime::capabilities::attach_catalog(&mut tools).unwrap();
        let result = (tools[1].handler)(json!({})).unwrap().data.unwrap();
        let capability = &result["capabilities"][0];
        assert_eq!(capability["annotations"], mcp["annotations"]);
        assert_eq!(capability["readOnly"], mcp["annotations"]["readOnlyHint"]);
        assert_eq!(mcp["annotations"], effects.annotations());
        if effects.is_read_only() {
            assert_eq!(mcp["annotations"]["readOnlyHint"], true);
            assert_eq!(mcp["annotations"]["destructiveHint"], false);
        } else {
            assert_eq!(mcp["annotations"]["readOnlyHint"], false);
        }
    }
}

#[test]
fn mcp_tools_list_publishes_read_only_hints_for_query_entries() {
    for name in [
        "sdable_read_context",
        "sdable_read_context_batch",
        "sdable_read_agent_settings",
        "sdable_read_principles",
        "sdable_read_guides",
        "sdable_read_preview_runtime",
        "sdable_read_preview_services",
        "sdable_read_ready_receipt",
        "sdable_list_subagents",
        "sdable_wait_subagents",
    ] {
        let tool = agents::DynamicTool {
            name: agents::ToolName::test(name),
            description: "Read-only query entry".into(),
            input_schema: json!({"type":"object"}),
            effects: agents::ToolEffects::read_only(Some(false)),
            action_execution_id: None,
            handler: agents::tool_handler(|_| Ok(json!({}))),
        };
        let session = "mcp-read-only-query-entries";
        mcp_registry::publish(session, Arc::new(vec![tool]));
        let listed = bridge_response(session, &json!({"list": true}));
        mcp_registry::clear(session);
        let entry = listed
            .as_array()
            .and_then(|entries| entries.first())
            .expect("tools/list returns the published entry");
        assert_eq!(entry["name"], name);
        assert_eq!(entry["annotations"]["readOnlyHint"], true);
        assert_eq!(entry["annotations"]["destructiveHint"], false);
    }
}

#[derive(Debug)]
struct BrokenDiagnostic(AtomicUsize);
impl fmt::Display for BrokenDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.fetch_add(1, Ordering::SeqCst) > 0 {
            panic!("diagnostic projection failed");
        }
        f.write_str("original IO failure")
    }
}
impl Error for BrokenDiagnostic {}

fn publish(
    session: &str,
    handler: impl Fn(Value) -> Result<Value, ErrorInput> + Send + Sync + 'static,
) {
    mcp_registry::publish(
        session,
        Arc::new(vec![agents::DynamicTool {
            name: agents::ToolName::test("probe"),
            description: "boundary probe".into(),
            input_schema: json!({"type":"object"}),
            effects: agents::ToolEffects::read_only(None),
            action_execution_id: None,
            handler: agents::tool_handler(handler),
        }]),
    );
}

#[test]
fn production_failure_projection_retains_primary_when_projection_panics() {
    let session = "mcp-projection-primary";
    let primary =
        ErrorScope::named("agentToolFailed").source(BrokenDiagnostic(AtomicUsize::new(0)));
    let original_id = primary.error_id().unwrap().to_owned();
    let original_code = primary.code.get();
    let captured = primary.clone();
    publish(session, move |_| Err(captured.clone().into()));
    let response = bridge_response(session, &json!({"name":"probe"}));
    mcp_registry::clear(session);
    assert_eq!(response["isError"], true);
    assert_eq!(response["data"]["code"], original_code);
    assert_eq!(response["data"]["errorId"], original_id);
    assert_eq!(response["data"]["technicalDetail"], "original IO failure");
    let failed_projection = project_failure(primary, None, |_| panic!("projection failed"));
    let frame = failed_projection.reply.frame(Value::Null);
    let response = &frame["result"];
    assert_eq!(response["isError"], true);
    assert_eq!(response["data"]["code"], original_code);
    assert_eq!(response["data"]["errorId"], original_id);
    assert_eq!(response["data"]["projectionIncomplete"], true);
    assert!(
        response["data"]["handlingErrors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|failure| failure["data"]["context"]["operation"] == "mcpResponseProjection")
    );
}

#[test]
fn production_request_preserves_existing_envelope_and_reports_handler_panic() {
    let session = "mcp-preserved-envelope";
    let envelope =
        json!({"code":30501,"data":{"errorId":"existing-failure","sources":[]},"message":"failed"});
    let original = envelope.clone();
    publish(session, move |_| Ok(envelope.clone()));
    assert_eq!(
        bridge_response(session, &json!({"name":"probe"})),
        json!({"isError":false,"message":"success","data":original})
    );
    publish(session, |_| panic!("tool unwound"));
    let response = bridge_response(session, &json!({"name":"probe"}));
    mcp_registry::clear(session);
    assert_eq!(
        response["data"]["code"],
        ErrorScope::named("agentToolPanicked")
            .descriptor()
            .code
            .get()
    );
    assert_eq!(response["data"]["scenario"], "agentToolPanicked");
    assert_eq!(response["data"]["context"]["toolName"], "probe");
    assert_eq!(
        response["data"]["context"]["executionOutcome"],
        "unconfirmed"
    );
    assert!(
        response["data"]["technicalDetail"]
            .as_str()
            .unwrap()
            .contains("do not replay")
    );
}

#[test]
fn real_admission_crosses_agent_bridge_without_execution_or_error_identity() {
    let session = "mcp-lifecycle-admission";
    let exit = Arc::new(crate::control_plane::exit::ExitCoordinator::default());
    let count = Arc::new(AtomicUsize::new(0));
    let owner = Arc::clone(&exit);
    let executions = Arc::clone(&count);
    publish(session, move |_| {
        owner.admit(|| {
            executions.fetch_add(1, Ordering::SeqCst);
            Ok(json!({"executed":true}))
        })
    });
    assert_eq!(
        bridge_response(session, &json!({"name":"probe"})),
        json!({"isError":false,"message":"success","data":{"executed":true}})
    );
    exit.begin_update().unwrap();
    assert_eq!(
        bridge_response(session, &json!({"name":"probe"})),
        json!({"isError":true,"message":"Request was not executed because the application is closing", "data":{"kind":"notAdmitted", "reason":"applicationClosing"}})
    );
    assert_eq!(count.load(Ordering::SeqCst), 1);
    exit.finish_update();
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(
        bridge_response(session, &json!({"name":"probe"})),
        json!({"isError":false,"message":"success","data":{"executed":true}})
    );
    assert_eq!(count.load(Ordering::SeqCst), 2);
    mcp_registry::clear(session);
}

#[test]
fn captured_tool_surface_keeps_its_diagnostic_owner_after_clear_and_republish() {
    let session = "mcp-generation-diagnostic";
    let old_reports = Arc::new(Mutex::new(Vec::new()));
    let new_reports = Arc::new(Mutex::new(Vec::new()));
    let primary = ErrorScope::named("agentToolFailed").message("original storage failure");
    let original_id = primary.error_id().unwrap().to_owned();
    let handler_primary = primary.clone();
    let tool = agents::DynamicTool {
        name: agents::ToolName::test("probe"),
        description: "generation probe".into(),
        input_schema: json!({"type":"object"}),
        effects: agents::ToolEffects::read_only(None),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| Err::<Value, _>(handler_primary.clone().into())),
    };
    let captured = Arc::clone(&old_reports);
    mcp_registry::publish_with_delivery(
        session,
        Arc::new(vec![tool.clone()]),
        None,
        Some(Arc::new(move |error| {
            captured
                .lock()
                .unwrap()
                .push(error.error_id().unwrap().to_owned());
            error
        })),
    );
    let surface = mcp_registry::delivery_surface(session);
    mcp_registry::clear(session);
    let captured = Arc::clone(&new_reports);
    mcp_registry::publish_with_delivery(
        session,
        Arc::new(vec![tool]),
        None,
        Some(Arc::new(move |error| {
            captured
                .lock()
                .unwrap()
                .push(error.error_id().unwrap().to_owned());
            error
        })),
    );
    let response = bridge_response_for_surface(&json!({"name":"probe"}), &surface);
    let result = &response.reply.frame(Value::Null)["result"];
    assert_eq!(result["isError"], true);
    assert_eq!(result["data"]["errorId"], original_id);
    assert_eq!(*old_reports.lock().unwrap(), vec![original_id]);
    assert!(new_reports.lock().unwrap().is_empty());
    mcp_registry::clear(session);
}

#[test]
fn explicit_owner_refusal_is_not_a_report_but_handling_failure_is() {
    let session = "mcp-refusal-reporting";
    let reports = Arc::new(Mutex::new(Vec::new()));
    let report = Arc::clone(&reports);
    let primary = ErrorScope::named("changeAuthorityRejected").rejection("Invalid exact basis");
    let diagnostic = primary.diagnostic_data();
    let marker = primary.clone();
    let tool = agents::DynamicTool {
        name: agents::ToolName::test("probe"),
        description: "refusal probe".into(),
        input_schema: json!({"type":"object"}),
        effects: agents::ToolEffects::unknown(),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| Err::<Value, _>(marker.clone().into())),
    };
    mcp_registry::publish_with_delivery(
        session,
        Arc::new(vec![tool]),
        None,
        Some(Arc::new(move |error| {
            report.lock().unwrap().push(error.diagnostic_data());
            error
        })),
    );
    let refused = bridge_response(session, &json!({"name":"probe"}));
    assert_eq!(
        refused,
        json!({"isError":true,"message":"Invalid exact basis","data":diagnostic})
    );
    assert!(reports.lock().unwrap().is_empty());
    let mut handled = primary;
    handled.handling_failed(
        ErrorScope::named("errorHandlingFailed").message("result persistence failed"),
    );
    let tool = agents::DynamicTool {
        name: agents::ToolName::test("probe"),
        description: "handling probe".into(),
        input_schema: json!({"type":"object"}),
        effects: agents::ToolEffects::unknown(),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| Err::<Value, _>(handled.clone().into())),
    };
    let report = Arc::clone(&reports);
    mcp_registry::publish_with_delivery(
        session,
        Arc::new(vec![tool]),
        None,
        Some(Arc::new(move |error| {
            report.lock().unwrap().push(error.diagnostic_data());
            error
        })),
    );
    assert_eq!(
        bridge_response(session, &json!({"name":"probe"}))["isError"],
        true
    );
    assert_eq!(reports.lock().unwrap().len(), 1);
    mcp_registry::clear(session);
}

#[test]
fn image_submission_reports_storage_failure_but_only_returns_input_refusal() {
    let temporary = tempfile::tempdir().unwrap();
    let resources = temporary.path().join("resources");
    let directory = resources.clone();
    let tool = agents::DynamicTool {
        name: agents::SdableTool::SubmitEvidence.into(),
        description: "Retain an inline image".into(),
        input_schema: json!({"type":"object"}),
        effects: agents::ToolEffects::unknown(),
        action_execution_id: None,
        handler: agents::tool_handler(move |args| {
            let reference = sdable_core::evidence::resources::retain(
                &directory,
                args["evidence"]["content"].as_str().unwrap(),
            )?;
            Ok(json!(reference))
        }),
    };
    let tools = Arc::new(vec![tool]);
    let reports = Arc::new(Mutex::new(Vec::new()));
    let invoke = |content: &str| {
        let reports = Arc::clone(&reports);
        let request = json!({
            "name": "sdable_submit_evidence",
            "arguments": {
                "requestKey": "image-retention",
                "evidence": {"kind": "image", "summary": "Image fixture", "content": content},
            },
        });
        mcp_registry::publish_with_delivery(
            "image-submission",
            Arc::clone(&tools),
            None,
            Some(Arc::new(move |error| {
                reports.lock().unwrap().push(error.diagnostic_data());
                error
            })),
        );
        let response = bridge_response("image-submission", &request);
        mcp_registry::clear("image-submission");
        response
    };

    let refused = invoke("data:application/octet-stream;base64,AQID");
    assert_eq!(refused["isError"], true);
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("image data URI")
    );
    assert!(reports.lock().unwrap().is_empty());
    assert!(!resources.exists());

    std::fs::write(&resources, b"occupied").unwrap();
    let image = "data:image/png;base64,AQID";
    let failed = invoke(image);
    assert_eq!(failed["isError"], true);
    {
        let reports = reports.lock().unwrap();
        assert_eq!(reports.len(), 1);
        assert!(reports[0]["errorId"].is_string());
        assert_eq!(reports[0]["errorId"], failed["data"]["errorId"]);
    }
    assert_eq!(std::fs::read(&resources).unwrap(), b"occupied");

    std::fs::remove_file(&resources).unwrap();
    let accepted = invoke(image);
    assert_eq!(accepted["isError"], false);
    let original =
        sdable_core::evidence::resources::read_from(&resources, accepted["data"].as_str().unwrap())
            .unwrap();
    assert_eq!(original, image);
    assert_eq!(reports.lock().unwrap().len(), 1);
}
