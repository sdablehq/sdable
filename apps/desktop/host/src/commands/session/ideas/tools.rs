use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn schemas() -> (Value, Value) {
    let string = json!({"type":"string","minLength":1});
    let ids = json!({"type":"array","items":string});
    let revision = json!({"type":"integer","minimum":0});
    let source = object(
        &["event", "revision", "quote"],
        json!({"event":string,"revision":revision,"quote":string}),
    );
    let node = object(
        &["body", "sources"],
        json!({"body":string,"sources":{"type":"array","minItems":1,"maxItems":8,"items":source},"topics":ids,"related":ids,"children":{"type":"array","maxItems":64,"items":{"$ref":"#/$defs/node"}}}),
    );
    let parent = json!({"anyOf":[string,{"type":"null"}]});
    let mut anchor = node.clone();
    anchor["properties"]["parent"] = parent.clone();
    let mut capture = object(
        &["points"],
        json!({"points":{"type":"array","minItems":1,"maxItems":64,"items":anchor}}),
    );
    capture["$defs"] = json!({"node":node});
    let action = object(
        &["kind"],
        json!({"kind":{"type":"string","enum":["topic","membership","revise","link","correct","reparent"]},
        "title":string,"summary":{"type":"string"},"members":ids,"point":string,"other":string,
        "topicId":string,"revision":revision,"body":string,"parent":parent}),
    );
    let organize = object(
        &["actions"],
        json!({"actions":{"type":"array","minItems":1,"maxItems":64,"items":action}}),
    );
    (capture, organize)
}

pub(super) fn organize(mut args: Value) -> Result<Vec<IdeaAction>, ErrorInput> {
    let list = if let Some(actions) = args.get_mut("actions") {
        let list = actions.take();
        if args.as_object().is_none_or(|o| o.len() != 1) {
            return Err("Ambiguous idea batch".into());
        }
        agents::decode_tool_arguments::<Vec<Value>>(list, "idea actions")?
    } else {
        vec![args]
    };
    if !(1..=64).contains(&list.len()) {
        return Err("Invalid idea batch size".into());
    }
    let actions = list
        .into_iter()
        .map(|mut item| {
            prepare_organization(&mut item)?;
            let action: IdeaAction = agents::decode_tool_arguments(item, "project idea")?;
            if !matches!(
                action,
                IdeaAction::Topic { .. }
                    | IdeaAction::Membership { linked: true, .. }
                    | IdeaAction::Link { linked: true, .. }
                    | IdeaAction::Revise { .. }
                    | IdeaAction::Correct { .. }
                    | IdeaAction::Reparent { .. }
            ) {
                return Err(ErrorInput::from("Invalid idea operation"));
            }
            Ok(action)
        })
        .collect::<Result<Vec<_>, ErrorInput>>()?;
    normalize_revisions(actions)
}

pub(super) fn normalize_revisions(
    mut actions: Vec<IdeaAction>,
) -> Result<Vec<IdeaAction>, ErrorInput> {
    let mut edits = BTreeMap::new();
    for action in &mut actions {
        let body = matches!(action, IdeaAction::Correct { .. });
        if let IdeaAction::Correct {
            point, revision, ..
        }
        | IdeaAction::Reparent {
            point, revision, ..
        } = action
        {
            let (base, fields) = edits
                .entry(point.clone())
                .or_insert_with(|| (*revision, BTreeSet::new()));
            if *base != *revision || !fields.insert(body) {
                return Err("Conflicting point edits".into());
            }
            if fields.len() == 2 {
                *revision = revision.checked_add(1).ok_or("Invalid point revision")?;
            }
        }
    }
    Ok(actions)
}

pub(super) fn review(batch: &Value, events: &Events, library: &Value) -> Value {
    let mut parents = BTreeSet::new();
    let mut topics = BTreeSet::new();
    let all = library["points"].as_array().into_iter().flatten();
    let points: Vec<_> = all
        .clone()
        .filter(|p| {
            p["sources"].as_array().is_some_and(|a| {
                a.iter().any(|s| {
                    events
                        .iter()
                        .any(|(event, revision)| s["event"] == *event && s["revision"] == *revision)
                })
            })
        })
        .collect();
    for p in &points {
        if let Some(parent) = p["parent"].as_str() {
            parents.insert(parent);
        }
        topics.extend(
            p["topics"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        );
    }
    let mut data = json!({"messages":batch["messages"],"recorded":points});
    if data.to_string().len() > 32000 {
        return json!({"messages":batch["messages"],"recordedCount":points.len(),"readRecorded":true});
    }
    let anchors:Vec<_>=all.filter(|p|p["id"].as_str().is_some_and(|id|parents.contains(id)))
        .map(|p|json!({"id":p["id"],"body":p["body"],"revision":p["revision"],"parent":p["parent"]})).collect();
    let directions:Vec<_>=library["topics"].as_array().into_iter().flatten()
        .filter(|t|t["id"].as_str().is_some_and(|id|topics.contains(id)))
        .map(|t|json!({"id":t["id"],"title":t["title"],"summary":t["summary"],"revision":t["revision"],"manual":t["manual"]})).collect();
    data["parents"] = json!(anchors);
    data["topics"] = json!(directions);
    if data.to_string().len() > 32000 {
        data = json!({"messages":batch["messages"],"recorded":points,"readRecorded":true});
    }
    data
}
