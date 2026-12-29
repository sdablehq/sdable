#![cfg(test)]
use super::*;

#[test]
fn sources_use_only_visible_numbered_messages_and_their_original_revisions() {
    let batch = json!({"messages":[
        {"event":"long-a","revision":32,"position":902,"speaker":"user","text":"保留原图。"},
        {"event":"long-b","revision":4,"speaker":"assistant","text":"保留原图。"}
    ],"background":[{"speaker":"user","text":"旧的上下文"}]});
    let events = vec![
        ("hidden".into(), 0),
        ("long-a".into(), 32),
        ("long-b".into(), 4),
    ];
    let input = capture_input(&batch);
    assert_eq!(
        input["messages"][0],
        json!({"messageId":1,"speaker":"user","text":"保留原图。"})
    );
    assert!(input["background"][0].get("messageId").is_none());
    let capture = |n, quote: &str, events: &Events| {
        let answer =
            json!({"points":[{"body":"原图保留","sources":[{"messageId":n,"quote":quote}]}]});
        extract(decode(&answer.to_string()).unwrap(), &batch, events)
    };
    let result = capture(2, "保留原图", &events).unwrap();
    let source = &result[0].sources[0];
    assert_eq!(source.event, "long-b");
    assert_eq!(source.revision, 4);
    let mixed = json!({"points":[{"body":"原图保留","sources":[
        {"messageId":1,"quote":"保留原图"},{"messageId":2,"quote":"保留原图"}
    ],"after":null,"children":[]}]});
    assert!(extract(decode(&mixed.to_string()).unwrap(), &batch, &events).is_err());
    assert!(capture(0, "保留原图", &events).is_err());
    assert!(capture(3, "保留原图", &events).is_err());
    assert!(capture(1, "旧的上下文", &events).is_err());
    assert!(capture(1, "保留原图", &vec![("long-a".into(), 33)]).is_err());
}

#[test]
fn invalid_point_text_is_rejected_before_persistence_for_turn_retry() {
    let long = "文".repeat(2001);
    let batch = json!({"messages":[{"event":"a","revision":1,"speaker":"user","text":long}]});
    let parse = |body: &str, quote: &str| {
        let answer = json!({"points":[{"body":body,"sources":[{"messageId":1,"quote":quote}]}]});
        extract(
            decode(&answer.to_string()).unwrap(),
            &batch,
            &vec![("a".into(), 1)],
        )
    };
    for body in [" ", "无\0效", long.as_str()] {
        assert!(parse(body, "文").is_err());
    }
    assert!(parse("有效", &long).is_err());
    assert!(parse("有效", "文").is_ok());
}

#[test]
fn group_choices_only_resolve_numbers_in_the_request_snapshot() {
    let data = json!({"topics":[{"id":"stored-topic","title":"配色","summary":"日间主题"}],
        "points":[{"id":"outside","body":"其他会话"},{"id":"stored-a","body":"按钮颜色"},{"id":"stored-b","body":"背景颜色"}],
        "discrete":["stored-b","stored-a"]});
    let candidates = Candidates::new(&data).unwrap();
    assert_eq!(
        candidates.input,
        json!({"topics":[{"topicId":3,"title":"配色","summary":"日间主题"}],
        "points":[{"pointId":1,"body":"按钮颜色"},{"pointId":2,"body":"背景颜色"}]})
    );
    let choose =
        |value: Value| candidates.resolve(decode(&json!({"action":value}).to_string()).ok()?);
    let Some(IdeaAction::Membership {
        topic,
        members,
        linked: true,
    }) = choose(json!({"topicId":3,"members":[2,1,2]}))
    else {
        panic!()
    };
    assert_eq!(topic, "stored-topic");
    assert_eq!(members, ["stored-b", "stored-a"]);
    assert!(
        matches!(choose(json!({"title":"视觉设计","summary":"色彩","members":[1]})),Some(IdeaAction::Topic{members,..}) if members==["stored-a"])
    );
    for invalid in [
        json!(null),
        json!({"topicId":"配色","members":[1]}),
        json!({"topicId":1,"members":[1]}),
        json!({"topicId":4,"members":[1]}),
        json!({"topicId":3,"members":[0]}),
        json!({"topicId":3,"members":[1,3]}),
        json!({"topicId":3,"members":[]}),
        json!({"topicId":3,"members":[1],"linked":false}),
        json!({"topicId":3,"title":"混合","summary":"x","members":[1]}),
        json!({"title":"配色","summary":"x","members":[1]}),
    ] {
        assert!(choose(invalid).is_none());
    }
    let mut limited = data;
    limited["points"][2]["body"] = json!("a".repeat(76000));
    let limited = Candidates::new(&limited).unwrap();
    assert_eq!(limited.input["points"].as_array().unwrap().len(), 1);
    assert!(
        limited
            .resolve(decode(r#"{"action":{"topicId":2,"members":[2]}}"#).unwrap())
            .is_none()
    );
}

#[test]
fn main_tool_supplies_add_only_flags_and_accepts_old_sessions() {
    let mut args = json!({"kind":"membership","topicId":"t","members":["p"]});
    super::super::prepare_organization(&mut args).unwrap();
    assert_eq!(
        args,
        json!({"kind":"membership","topic":"t","members":["p"],"linked":true})
    );
    args["linked"] = json!(false);
    super::super::prepare_organization(&mut args).unwrap();
    assert_eq!(args["linked"], false);
    args["topicId"] = json!("other");
    assert!(super::super::prepare_organization(&mut args).is_err());
}

#[test]
fn observe_decodes_only_structured_answers() {
    let output = decode::<PointsReply>("\n```json\n{\"points\":[]}\n```").unwrap();
    assert!(output.points.is_empty());
    for malformed in [
        "preface {\"points\":[]}",
        "[]",
        r#"{"points":[],"extra":true}"#,
        r#"{"points":[{"body":"missing sources"}]}"#,
        r#"{"action":null}"#,
        r#"{"points":[],"points":[]}"#,
    ] {
        assert!(decode::<PointsReply>(malformed).is_err());
    }
    assert!(
        decode::<TopicReply>(r#"{"action":null}"#)
            .unwrap()
            .action
            .is_none()
    );
    assert!(decode::<TopicReply>("{}").is_err());
    assert!(
        decode::<PointsReply>(r#"{"points":[{"body":"x","sources":[],"topics":[]}]}"#).is_err()
    );
    assert!(
        decode::<TopicReply>(r#"{"action":{"kind":"delete","point":"p","revision":1}}"#).is_err()
    );
    assert!(decode::<TopicReply>(r#"{"points":[]}"#).is_err());
}

#[test]
fn observe_is_opt_in_and_fenced_by_its_own_settings() {
    let mut config = AgentIntentConfiguration::default();
    assert!(policy(&config).unwrap().generation.is_empty());
    config
        .intents
        .entry(AgentIntent::Observe)
        .or_default()
        .observation = Some(agents::intents::ObservationPolicy {
        independent: true,
        assist: true,
    });
    let before = policy(&config).unwrap();
    assert!(!before.generation.is_empty());
    assert!(before.needs_review);
    config.intents.entry(AgentIntent::Draft).or_default().prompt = Some("draft".into());
    assert_eq!(before, policy(&config).unwrap());
    config
        .intents
        .entry(AgentIntent::Observe)
        .or_default()
        .prompt = Some("new rule".into());
    assert_ne!(before, policy(&config).unwrap());
}

#[test]
fn continuations_use_snapshot_refs_and_nested_new_points() {
    let mut batch = json!({"messages":[{"event":"new","revision":2,"speaker":"user","text":"延期。最多三天。"}],"background":[]});
    let library = json!({"points":[{"id":"b","position":2,"body":"失效","parent":"a","topics":["t"]},{"id":"a","position":1,"body":"分享"}]});
    choices::history(&mut batch, &library);
    let input = capture_input(&batch);
    assert!(input.get("anchors").is_none());
    assert_eq!(input["previous"][1]["after"], 1);
    assert_eq!(input["previous"][1]["body"], "失效");
    let mut answer = json!({"points":[{"body":"延期","after":2,"sources":[{"messageId":1,"quote":"延期"}],
      "children":[{"body":"最多三天","sources":[{"messageId":1,"quote":"最多三天"}],"children":[]}]}]});
    let parse = |a: &Value| {
        extract(
            decode(&a.to_string()).unwrap(),
            &batch,
            &vec![("new".into(), 2)],
        )
    };
    let pts = parse(&answer).unwrap();
    assert_eq!(pts[0].parent.as_deref(), Some("b"));
    assert_eq!(pts[0].children[0].body, "最多三天");
    answer["points"][0]["after"] = json!(77);
    assert_eq!(parse(&answer).unwrap()[0].parent, None);
    let child = answer["points"][0]["children"][0].clone();
    answer["points"][0]["children"] = json!(vec![child; 64]);
    assert!(parse(&answer).is_err());
}

#[test]
fn correction_batch_validates_all_actions_and_requires_explicit_detach() {
    use super::super::tools::organize;
    let fix = json!({"kind":"correct","point":"p","body":"保留","revision":2});
    let detach = json!({"kind":"reparent","point":"q","parent":null,"revision":3});
    let actions = organize(json!({"actions":[fix,detach]})).unwrap();
    assert!(matches!(
        actions[1],
        IdeaAction::Reparent { parent: None, .. }
    ));
    let same = json!({"kind":"reparent","point":"p","revision":2,"parent":null});
    let pair = organize(json!({"actions":[fix,same]})).unwrap();
    assert!(matches!(pair[1], IdeaAction::Reparent { revision: 3, .. }));
    assert!(organize(json!({"actions":[fix,fix]})).is_err());
    for bad in [
        json!({"kind":"delete","point":"p","revision":2}),
        json!({"kind":"reparent","point":"p","revision":2}),
        json!({"kind":"membership","topicId":"t","members":["p"],"linked":false}),
    ] {
        assert!(organize(json!({"actions":[fix,bad]})).is_err());
    }
    assert!(organize(json!({"actions":[]})).is_err());
}

#[test]
fn review_includes_only_matching_revisions_and_relevant_context() {
    let batch = json!({"messages":[{"event":"current","revision":2}]});
    let events = vec![("current".into(), 2)];
    let mut library = json!({"points":[
        {"id":"current","parent":"previous","topics":["t"],"sources":[{"event":"current","revision":2}],"manualBody":true},
        {"id":"stale","sources":[{"event":"current","revision":1}]},
        {"id":"previous","body":"original","revision":3},
        {"id":"unrelated"}],"topics":[{"id":"t","title":"direction"},{"id":"other"}]});
    let review = super::super::tools::review(&batch, &events, &library);
    assert_eq!(review["recorded"].as_array().unwrap().len(), 1);
    assert_eq!(review["recorded"][0]["manualBody"], true);
    assert_eq!(review["parents"][0]["body"], "original");
    assert_eq!(review["topics"].as_array().unwrap().len(), 1);
    library["points"][0]["body"] = json!("a".repeat(32000));
    let fallback = super::super::tools::review(&batch, &events, &library);
    assert_eq!(fallback["readRecorded"], true);
    assert!(fallback.get("recorded").is_none());
}

#[test]
fn human_adjustments_accept_unique_parents_or_a_single_point_edit() {
    let actions = |value: Value| {
        serde_json::from_value::<super::super::IdeaUpdate>(value)
            .unwrap()
            .actions()
    };
    let one = json!({"kind":"reparent","point":"p","revision":1,"parent":null});
    let two = json!({"kind":"reparent","point":"q","revision":1,"parent":"p"});
    let remove = json!({"kind":"delete","point":"p","revision":1});
    assert!(actions(remove.clone()).is_ok());
    assert_eq!(actions(json!({"actions":[one,two]})).unwrap().len(), 2);
    assert!(actions(json!({"actions":[one,one]})).is_err());
    assert!(actions(json!({"actions":[one,remove]})).is_err());
    let fix = json!({"kind":"correct","point":"p","body":"更新","revision":1});
    let pair = actions(json!({"actions":[fix,one]})).unwrap();
    assert!(matches!(pair[1], IdeaAction::Reparent { revision: 2, .. }));
    assert!(actions(json!({"actions":[fix,two]})).is_err());
}

#[tokio::test]
async fn retry_recovers_one_turn_but_never_repeats_setup_or_stale_work() {
    let mut calls = 0;
    let result = capture_with_retry(
        || {
            calls += 1;
            std::future::ready(if calls == 1 {
                Err(AttemptError::Turn("bad json".into()))
            } else {
                Ok(7)
            })
        },
        || true,
        Duration::ZERO,
    )
    .await;
    assert_eq!(result.unwrap(), 7);
    assert_eq!(calls, 2);
    for (setup, current, expected) in [(true, true, 1), (false, false, 1), (false, true, 2)] {
        let mut calls = 0;
        let result: Result<(), _> = capture_with_retry(
            || {
                calls += 1;
                std::future::ready(Err(if setup {
                    AttemptError::Setup("no model".into())
                } else {
                    AttemptError::Turn("transport".into())
                }))
            },
            || current,
            Duration::ZERO,
        )
        .await;
        assert!(result.is_err());
        assert_eq!(calls, expected);
    }
}

#[test]
fn activity_is_bound_to_one_project_session_and_configuration() {
    let observation = Observation::default();
    let config = IdeaQueueState {
        generation: "current".into(),
        needs_review: false,
    };
    let project = ProjectId::from("project".to_owned());
    let id = SessionId::from("session".to_owned());
    assert!(!observation.running(&project, &id, &config));
    observation
        .active
        .lock()
        .insert((project.clone(), id.clone()), config.clone());
    assert!(observation.running(&project, &id, &config));
    assert!(!observation.running(&project, &SessionId::from("other".to_owned()), &config));
    assert!(!observation.running(&ProjectId::from("other".to_owned()), &id, &config));
    assert!(!observation.running(
        &project,
        &id,
        &IdeaQueueState {
            generation: "next".into(),
            ..config.clone()
        }
    ));
}
