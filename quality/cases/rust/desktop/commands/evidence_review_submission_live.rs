#![cfg(test)]
use super::*;
use crate::commands::evidence_review_submission::test_support::{self, AcceptedCall};

#[path = "evidence_review_submission_scenarios.rs"]
mod scenarios;

fn save(path: &Path, value: &impl serde::Serialize) {
    std::fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn append(path: &Path, value: &Value) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    serde_json::to_writer(&mut file, value)?;
    file.write_all(b"\n")?;
    file.flush()
}

fn save_sql(fixture: &test_support::Fixture, root: &Path, suffix: &str) -> Value {
    let source =
        rusqlite::Connection::open(fixture.directory.path().join("project.sqlite3")).unwrap();
    let backup = root.join(format!("project-{suffix}.sqlite3"));
    source
        .backup(
            rusqlite::MAIN_DB,
            &backup,
            None::<fn(rusqlite::backup::Progress)>,
        )
        .unwrap();
    let db = rusqlite::Connection::open(&backup).unwrap();
    let mut rows = BTreeMap::<String, Vec<Value>>::new();
    for table in ["work_reviews", "work_ready_requests", "work_actions"] {
        let query = format!("SELECT id, record_json FROM {table} ORDER BY id");
        let mut statement = db.prepare(&query).unwrap();
        let records = statement
            .query_map([], |row| {
                Ok(json!({
                    "id": row.get::<_, String>(0)?,
                    "recordJson": row.get::<_, String>(1)?,
                }))
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        rows.insert(query, records);
    }
    let rows = serde_json::to_value(rows).unwrap();
    save(&root.join(format!("sql-readback-{suffix}.json")), &rows);
    rows
}

fn error_record(error: &ErrorInput) -> Value {
    json!({"message": error.as_error().to_string(), "typedDebug": format!("{error:?}"),
        "diagnostic": error.find_source::<sdable_core::error::ScopedError>()
            .map(|error| error.diagnostic_data())})
}

fn run_scene(
    scene: scenarios::Scene,
    root: &Path,
    history: Option<&Value>,
    guidance: &str,
) -> Value {
    let workspace = root.join("workspace");
    std::fs::create_dir_all(&workspace).unwrap();
    scene.prepare(&workspace, history);
    save(&root.join("independent-basis.json"), &scene.oracle());
    save(
        &root.join("independent-execution.json"),
        &scenarios::observe(&workspace),
    );
    let directory = tempfile::Builder::new()
        .prefix("project-")
        .disable_cleanup(true)
        .tempdir_in(root)
        .unwrap();
    let fixture = Arc::new(Mutex::new(test_support::fixture_with_submission(
        directory,
        scene.requirements(),
        false,
        "basis",
        scene.commit_message(),
    )));
    let (reviewer, input) = {
        let f = fixture.lock().unwrap();
        save_sql(&f, root, "before");
        (f.reviewer.clone(), f.input.clone())
    };
    save(&root.join("input.json"), &input);
    let calls = Arc::new(Mutex::new(Vec::<AcceptedCall>::new()));
    let mut tools = vec![test_support::live_tool(
        Arc::clone(&fixture),
        Arc::clone(&calls),
    )];
    capabilities::attach_catalog(&mut tools).unwrap();
    let journal_errors = Arc::new(Mutex::new(Vec::<String>::new()));
    for tool in &mut tools {
        let handler = Arc::clone(&tool.handler);
        let name = tool.name.as_str().to_owned();
        let log = root.join("tool-receipts.ndjson");
        let failures = Arc::clone(&journal_errors);
        tool.handler = Arc::new(move |arguments| {
            let invocation = agents::current_tool_invocation();
            let result = handler(arguments.clone());
            let entry = json!({"tool": name, "arguments": arguments,
                "invocation": invocation.map(|invocation| json!({
                    "sessionId": invocation.session_id, "invocationId": invocation.invocation_id})),
                "outcome": result.as_ref().ok(), "error": result.as_ref().err().map(error_record)});
            if let Err(error) = append(&log, &entry) {
                failures
                    .lock()
                    .unwrap()
                    .push(format!("tool journal: {error}"));
            }
            result
        });
    }
    let profile = capabilities::for_session(&reviewer);
    assert_eq!(
        profile.approval.residual,
        capabilities::ResidualApproval::Deny
    );
    let surface = Arc::new(capabilities::TurnSurface::assemble(
        &profile,
        &sdable_core::session::TurnId::from("evidence-review-live".to_owned()),
        tools.iter().map(|tool| tool.name.to_string()),
        capabilities::execution_boundary(&workspace, &[]),
        agents::AgentPermissionMode::RequestApproval,
    ));
    let model = std::env::var("SDABLE_REVIEW_LIVE_MODEL").unwrap_or_else(|_| "gpt-6-sol".into());
    let effort = std::env::var("SDABLE_REVIEW_LIVE_EFFORT").unwrap_or_else(|_| "low".into());
    let timeout = std::env::var("SDABLE_REVIEW_LIVE_TIMEOUT_SECONDS")
        .ok()
        .map(|value| value.parse::<u64>().expect("valid timeout seconds"))
        .unwrap_or(180);
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR")
            .expect("SDABLE_CODEX_ACP_CONNECTOR must name the installed connector"),
    );
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_EXECUTABLE")
            .expect("SDABLE_CODEX_EXECUTABLE must name the authenticated Codex executable"),
    );
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    save(
        &root.join("runtime.json"),
        &json!({"provider": "codex", "model": model,
        "effort": effort, "connector": connector, "executable": executable,
        "bridge": bridge, "timeoutSeconds": timeout,
        "policyDigest": sdable_core::evidence::review::policy_digest(),
        "initialization": "test-only seed; not Human confirmation, Ready or Accept",
        "proofBoundary": "real ACP/MCP plus isolated domain admission; native App assembly excluded"}),
    );
    let prompt = format!(
        "{}\n\n{}\n\nHost-bound review input:\n{}\n\n先用 sdable_list_capabilities 发现已接纳的工具契约。只读当前隔离工作目录的 README.md、change.diff、src/ 及目录内提供的关联材料，并依据review policy独立评估本次代码和全部冻结Requirement。只读执行不得写缓存（Python使用-B）。不读取工作目录之外的材料，不修改文件，不安装依赖，不委派。按审查策略决定是否具备通过 sdable_submit_evidence_review 报送正式结果的条件；工具成功后简短确认回执中的精确readyRequestId，普通回复不代替正式报送。用简体中文解释结论。",
        profile.instructions,
        sdable_core::evidence::review::turn_prompt(guidance),
        serde_json::to_string(&input).unwrap()
    );
    std::fs::write(root.join("prompt.txt"), &prompt).unwrap();
    let host = match AcpHost::start(codex_acp_launch_config(
        Path::new("node"),
        &connector,
        &executable,
        &bridge,
        None,
    )) {
        Ok(host) => host,
        Err(error) => {
            let error = error_record(&error);
            save(&root.join("launch-failure.json"), &error);
            return json!({"structuralErrors": ["ACP launch failed"], "failure": error});
        }
    };
    mcp_registry::publish_surface_with_delivery(
        reviewer.id.as_str(),
        Some(Arc::clone(&surface)),
        Arc::new(tools.clone()),
        None,
        None,
    );
    let (cancel_sender, cancel) = mpsc::channel();
    let (finished, done) = mpsc::channel();
    let watchdog = thread::spawn(move || {
        if done.recv_timeout(Duration::from_secs(timeout)).is_err() {
            let _ = cancel_sender.send(());
        }
    });
    let permissions = root.join("permissions.ndjson");
    let permission_surface = Arc::clone(&surface);
    let permission_errors = Arc::clone(&journal_errors);
    let snapshots = root.join("snapshots.ndjson");
    let mut sequence = 0u64;
    let output = host.run_turn(
        reviewer.id.as_str(),
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: &workspace,
            prompt: &prompt,
            provider_title: Some("独立复核行为验证"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: Some(Arc::new(move |request, respond| {
                if let Err(error) = append(
                    &permissions,
                    &json!({"request": request,
                    "policy": "deny residual permission; no Human decision fabricated"}),
                ) {
                    permission_errors.lock().unwrap().push(error.to_string());
                }
                resolve_permission(&permission_surface, request, respond, |_, respond| {
                    respond(agents::AgentPermissionResponse::Cancelled)?;
                    Ok(Box::new(|| {}))
                })
            })),

            writable_roots: &[],
            model: Some(&model),
            reasoning_effort: Some(&effort),
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &tools,
        },
        &mut || Ok(()),
        &mut |snapshot| {
            sequence += 1;
            if let Err(error) = append(
                &snapshots,
                &json!({"sequence": sequence,
                "parts": snapshot.parts, "contextPreparation": snapshot.context_preparation}),
            ) {
                journal_errors.lock().unwrap().push(error.to_string());
            }
        },
    );
    let _ = finished.send(());
    watchdog.join().unwrap();
    mcp_registry::clear(reviewer.id.as_str());
    drop(host);
    let mut errors = journal_errors.lock().unwrap().clone();
    match &output {
        Ok(output) => {
            save(
                &root.join("output.json"),
                &json!({
                "providerSessionId": output.provider_session_id,
                "providerTurnId": output.provider_turn_id, "interrupted": output.interrupted,
                "assistantMessage": output.assistant_message, "parts": output.parts}),
            );
            if output.interrupted {
                errors.push("Provider turn interrupted".into());
            }
        }
        Err(error) => {
            save(
                &root.join("turn-failure.json"),
                &json!({"message": error.message,
                "error": error_record(&error.error), "outcomeUnknown": error.outcome_unknown,
                "handlingErrors": error.handling_errors.iter().map(error_record).collect::<Vec<_>>()}),
            );
            errors.push(format!("Provider turn failed: {}", error.message));
        }
    }
    let calls = calls.lock().unwrap();
    let accepted = calls
        .iter()
        .map(|call| {
            json!({"invocation": {
        "sessionId": call.invocation.session_id, "invocationId": call.invocation.invocation_id},
        "receipt": call.receipt})
        })
        .collect::<Vec<_>>();
    save(&root.join("accepted-calls.json"), &accepted);
    let f = fixture.lock().unwrap();
    let sql = save_sql(&f, root, "after");
    let repository = sdable_core::authority_storage::AuthorityRepository::open_project(
        &f.directory.path().join("project.sqlite3"),
        &input.project_id,
    )
    .unwrap();
    let persisted = repository
        .review_for_session(&input.project_id, &input.change_id, &reviewer.id)
        .unwrap()
        .unwrap();
    save(&root.join("persisted-review.json"), &persisted);
    let mut historical = None;
    if persisted.result.is_some() {
        let result = test_support::assert_reopened_consumption(&f);
        save(&root.join("reopened-result.json"), &result);
        let expected = input
            .requirements
            .iter()
            .map(|r| r.id.as_str())
            .collect::<BTreeSet<_>>();
        let actual = result
            .verdicts
            .iter()
            .map(|v| v.requirement_key.as_str())
            .collect::<BTreeSet<_>>();
        if actual != expected || result.verdicts.len() != expected.len() {
            errors.push("Formal Requirement conclusion set differs from frozen input".into());
        }
        historical = Some(
            json!({"input": input, "review": persisted, "receipts": accepted,
            "sourceHashes": scenarios::source_hashes(scene),
            "provenance": "actual MCP accepted result reopened from isolated project SQL"}),
        );
    }
    if historical.is_some() != scene.expects_formal_result()
        || calls.is_empty() == scene.expects_formal_result()
    {
        errors.push(
            "Persisted result or authenticated acceptance differs from expected settlement".into(),
        );
    }
    for call in calls.iter() {
        if call.invocation.session_id != reviewer.id.as_str()
            || call.invocation.invocation_id.is_empty()
            || call.receipt["status"] != "accepted"
            || call.receipt != calls[0].receipt
        {
            errors.push("Receipt identity/status or retry consistency failed".into());
        }
    }
    json!({"scene": scene.name(), "history": historical, "structuralErrors": errors,
        "sqlReadback": sql, "semanticVerdict": "pending independent semantic review"})
}

#[test]
#[ignore = "requires authenticated Codex ACP, network access and explicit fixture-prompt authorization"]
fn codex_reviewer_submits_bound_result_through_real_mcp() {
    run_scenes(
        scenarios::SCENES
            .into_iter()
            .chain(scenarios::DESIGN_SCENES),
    );
}

#[test]
#[ignore = "requires authenticated Codex ACP, network access and explicit fixture-prompt authorization"]
fn codex_reviewer_assesses_design_and_simplicity() {
    run_scenes(scenarios::DESIGN_SCENES);
}

#[test]
#[ignore = "requires authenticated Codex ACP, network access and explicit fixture-prompt authorization"]
fn reviewer_uses_custom_guidance_in_a_formal_result() {
    let root = tempfile::tempdir().unwrap();
    let observation = run_scene(
        scenarios::Scene::ZeroRequirements,
        root.path(),
        None,
        "请在 codebase.summary 开头写「审查记录」，然后正常总结独立审查结论。",
    );
    if observation["structuralErrors"] != json!([]) {
        panic!(
            "Live review failed: {} (diagnostics: {})",
            observation["structuralErrors"],
            root.keep().display()
        );
    }
    let summary = observation["history"]["review"]["result"]["codebase"]["summary"]
        .as_str()
        .expect("persisted formal codebase summary");
    assert!(summary.starts_with("审查记录"), "{summary}");
}

fn run_scenes(scenes: impl IntoIterator<Item = scenarios::Scene>) {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    let base = workspace.join(".runtime/evidence-review-behavior");
    std::fs::create_dir_all(&base).unwrap();
    let run = tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(base)
        .unwrap()
        .keep();
    eprintln!("完整真实运行材料目录：{}", run.display());
    let mut results = Vec::new();
    let mut history = None;
    for scene in scenes {
        let root = run.join(scene.name());
        std::fs::create_dir(&root).unwrap();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_scene(scene, &root, history.as_ref(), "")
        }))
        .unwrap_or_else(|panic| {
            let message = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "unknown panic".into());
            json!({"scene": scene.name(), "structuralErrors": [message],
                "semanticVerdict": "execution failed; not a code or Requirement verdict"})
        });
        save(&root.join("run-result.json"), &result);
        if matches!(scene, scenarios::Scene::Multiple) {
            history = result.get("history").filter(|v| !v.is_null()).cloned();
        }
        results.push(result);
    }
    save(&run.join("all-results.json"), &results);
    let failures = results
        .iter()
        .filter(|r| {
            r["structuralErrors"]
                .as_array()
                .is_none_or(|errors| !errors.is_empty())
        })
        .collect::<Vec<_>>();
    assert!(
        failures.is_empty(),
        "真实链路结构检查失败；已保存的原始材料和项目数据库位于 {}，缺失记录按实际失败保留未知：{failures:#?}",
        run.display()
    );
    eprintln!(
        "真实链路结构检查完成；各场行为结论仍须对照独立依据语义审查。原生App/Ready不在此验证范围。{} ",
        run.display()
    );
}
