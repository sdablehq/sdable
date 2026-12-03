use super::*;

pub(super) fn start(
    app: &tauri::AppHandle,
    root: &Path,
    fixture: &Fixture,
    change: &ChangeRecord,
    worker: &(AgentSession, String),
) -> (AgentSession, Value) {
    let state = app.state::<RegistryState>();
    let turn = turns(&state, change)
        .into_iter()
        .find(|turn| turn.session_id == worker.0.id && !turn.status.is_terminal())
        .unwrap();
    let invocation = agents::ToolInvocation::from_bridge(
        worker.0.id.as_str(),
        &json!({"invocationId":"round-progress:ready"}),
    )
    .unwrap();
    let receipt = agents::with_tool_invocation(invocation, || {
        crate::commands::ready_request::handle(
            app,
            &worker.0,
            &turn.id,
            None,
            OutputLocale::ZhCn,
            "submit",
            json!({"requestKey":"round-progress:formal-review",
            "commitMessage":"test(work-round): observe formal reviewer rotation",
            "workReport":{"authorSummary":"受控输入验证正式复核与轮次投影。",
            "verification":"生产Ready、Reviewer绑定、正式结果入口及持久回读。",
            "unresolvedGaps":"受控ACP与认证回调，不是真实vendor模型或原生窗口。"}}),
        )
    })
    .unwrap();
    assert_eq!(receipt["status"], "working");
    assert_eq!(receipt["requesterSessionId"], worker.0.id.as_str());
    assert_eq!(receipt["requesterTurnId"], turn.id.as_str());
    fs::write(root.join("gates").join(&worker.1), b"end_turn\n").unwrap();
    wait_until(app, || {
        persisted(fixture, change).0[0].review_session_id.is_some()
            && prompt_log(root)
                .iter()
                .any(|prompt| prompt["sessionId"] == "unused-fresh-session")
    });
    let rounds = persisted(fixture, change).0;
    let reviewer_id = rounds[0].review_session_id.as_ref().unwrap();
    let reviewer = state
        .sessions
        .read_session(reviewer_id)
        .unwrap()
        .session(reviewer_id)
        .unwrap();
    assert!(reviewer.parent_session_id.is_none());
    let saved = snapshot(&state, fixture, change);
    assert_eq!(saved["review"]["readyRequestId"], receipt["requestId"]);
    assert_eq!(saved["review"]["result"], Value::Null);
    print_record(
        "productionReviewerBound",
        json!({"receipt":receipt,"reviewer":reviewer,"persisted":saved,
        "controlledAcpPeer":true,"authenticatedCallbackCaller":"probe","vendorModel":false,"nativeWindow":false}),
    );
    (reviewer, receipt)
}

pub(super) fn finish(
    app: &tauri::AppHandle,
    root: &Path,
    fixture: &Fixture,
    change: &ChangeRecord,
    reviewer: &AgentSession,
) {
    let state = app.state::<RegistryState>();
    let turn = turns(&state, change)
        .into_iter()
        .find(|turn| turn.session_id == reviewer.id && !turn.status.is_terminal())
        .unwrap();
    let review = state
        .change
        .evidence_for_change(&change.project_id, &change.id)
        .unwrap()
        .review_for_session(&reviewer.id)
        .unwrap()
        .clone();
    let verdicts: Vec<_> = review.input.requirements.iter().map(|requirement| json!({
        "requirementKey":requirement.id,"approved":false,
        "summary":"受控复核否定输入；不宣称模型判断。","reason":"Controlled result exercises the production rejection and rotation boundary."})).collect();
    let (tool, _) =
        crate::commands::evidence_review_submission::tool(app, &state, reviewer, &turn.id).unwrap();
    let invocation = agents::ToolInvocation::from_bridge(
        reviewer.id.as_str(),
        &json!({"invocationId":"round-progress:formal-result"}),
    )
    .unwrap();
    let arguments = json!({"codebase":{"approved":false,"summary":"受控正式结果；验证绑定与结算，不是真实模型复核。",
        "reason":"Controlled formal rejection for same-run Reviewer to Worker projection evidence."},"verdicts":verdicts});
    let result =
        agents::with_tool_invocation(invocation, || (tool.handler)(arguments.clone())).unwrap();
    assert!(!result.is_error, "{}", result.message);
    assert_eq!(result.data.as_ref().unwrap()["status"], "accepted");
    print_record(
        "productionFormalReviewSubmission",
        json!({"arguments":arguments,"result":result.data,
        "entry":"evidence_review_submission::tool.handler","authenticatedCallbackCaller":"probe",
        "directReviewInjection":false,"persisted":snapshot(&state, fixture, change)}),
    );
    let provider = state
        .sessions
        .read_session(&reviewer.id)
        .unwrap()
        .session(&reviewer.id)
        .unwrap()
        .provider_session_id
        .unwrap();
    fs::write(root.join("gates").join(provider), b"end_turn\n").unwrap();
}

pub(super) fn snapshot(state: &RegistryState, fixture: &Fixture, change: &ChangeRecord) -> Value {
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    let mut rows = serde_json::Map::new();
    for table in [
        "work_rounds",
        "work_round_handoffs",
        "work_round_submissions",
        "work_reviews",
    ] {
        let sql =
            format!("SELECT record_json FROM {table} WHERE change_id=?1 ORDER BY record_json");
        let mut statement = db.prepare(&sql).unwrap();
        let values: Vec<String> = statement
            .query_map([change.id.as_str()], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        rows.insert(table.into(), json!(values));
    }
    let (rounds, actual) = persisted(fixture, change);
    let mut statement = db.prepare("SELECT id,intent_trigger,parent_session_id FROM sessions WHERE subject_kind='change' AND subject_key=?1 ORDER BY id").unwrap();
    let sessions: Vec<Value> = statement.query_map([change.id.as_str()], |row| Ok(json!({
                "id":row.get::<_,String>(0)?,"triggerJson":row.get::<_,Option<String>>(1)?,"parentSessionId":row.get::<_,Option<String>>(2)?
    }))).unwrap().map(Result::unwrap).collect();
    let reviewer = rounds[0].review_session_id.as_ref().unwrap();
    let (review, source) = state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            let evidence = repo.evidence_for_change(&change.project_id, &change.id)?;
            let review = evidence.review_for_session(reviewer).unwrap().clone();
            let actions = repo.actions_for_change(&change.project_id, &change.id)?;
            let source = actions
                .submission_by_id(review.ready_request_id.as_ref().unwrap())
                .unwrap()
                .clone();
            Ok((review, source))
        })
        .unwrap();
    assert_eq!(rows["work_reviews"].as_array().unwrap().len(), 1);
    let raw_review: Value =
        serde_json::from_str(rows["work_reviews"][0].as_str().unwrap()).unwrap();
    assert_eq!(raw_review, serde_json::to_value(&review).unwrap());
    let raw_source: Value =
        serde_json::from_str(rows["work_round_submissions"][0].as_str().unwrap()).unwrap();
    assert_eq!(raw_source, serde_json::to_value(&source).unwrap());
    assert_eq!(
        sessions
            .iter()
            .filter(
                |session| session["triggerJson"].as_str().is_some_and(
                    |raw| serde_json::from_str::<sdable_core::session::AgentTrigger>(raw).unwrap()
                        == sdable_core::session::AgentTrigger::EvidenceReview
                )
            )
            .count(),
        1
    );
    assert!(
        sessions
            .iter()
            .all(|session| session["parentSessionId"].is_null())
    );
    json!({"rawSqlRows":rows,"review":review,"source":source,"rounds":rounds,"turns":actual,"sessions":sessions})
}
