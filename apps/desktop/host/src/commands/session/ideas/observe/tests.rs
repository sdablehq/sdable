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
    assert!(capture(0, "保留原图", &events).is_err());
    assert!(capture(3, "保留原图", &events).is_err());
    assert!(capture(1, "旧的上下文", &events).is_err());
    assert!(capture(1, "保留原图", &vec![("long-a".into(), 33)]).is_err());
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
