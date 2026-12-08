#![cfg(test)]
use super::*;
use serde_json::{Value, json};

fn documents() -> Value {
    json!({"proposal":"提案","design":"设计","specs":[],"tasks":"任务"})
}

#[test]
fn all_nonempty_field_combinations_preserve_exact_presence() {
    for mask in 1..8 {
        let mut raw = json!({"version":1,"locale":"zh-CN"});
        for (flag, key, value) in [
            (1, "title", json!("新标题")),
            (2, "description", json!("新描述")),
            (4, "documents", documents()),
        ] {
            if mask & flag != 0 {
                raw[key] = value;
            }
        }
        let input: DefinitionRevisionInput = serde_json::from_value(raw.clone()).unwrap();
        input.validate().unwrap();
        assert_eq!(serde_json::to_value(input).unwrap(), raw);
    }
}

#[test]
fn null_types_incomplete_documents_and_removed_fields_are_not_omissions() {
    for (field, value) in [
        ("title", Value::Null),
        ("title", json!(42)),
        ("description", Value::Null),
        ("description", json!(false)),
        ("documents", Value::Null),
        (
            "documents",
            json!({"proposal":"p","design":"d","tasks":"t"}),
        ),
        (
            "documents",
            json!({"proposal":"p","design":"d","tasks":"t","files":[]}),
        ),
        (
            "documents",
            json!({"proposal":"p","design":"d","tasks":"t","specs":null}),
        ),
        (
            "documents",
            json!({"proposal":"p","design":"d","tasks":"t","specs":[],"unknown":true}),
        ),
        ("story", json!("旧协议")),
        ("contract", json!("旧协议")),
        ("destinationRef", json!("main")),
    ] {
        let mut raw = json!({"version":1,"locale":"zh-CN","title":"标题"});
        raw[field] = value;
        assert!(
            serde_json::from_value::<DefinitionRevisionInput>(raw.clone()).is_err(),
            "{raw}"
        );
    }
}

#[test]
fn content_issues_retain_field_paths_and_allow_empty_specs() {
    for (raw, path) in [
        (
            json!({"version":1,"locale":"zh-CN"}),
            "title,description,documents",
        ),
        (
            json!({"version":1,"locale":"zh-CN","title":" \n "}),
            "title",
        ),
        (
            json!({"version":1,"locale":"zh-CN","description":"\t"}),
            "description",
        ),
        (
            json!({"version":1,"locale":"zh-CN","documents":{"proposal":"","design":"d","tasks":"t","specs":[]}}),
            "documents",
        ),
        (json!({"version":2,"locale":"zh-CN","title":"t"}), "version"),
    ] {
        let input: DefinitionRevisionInput = serde_json::from_value(raw).unwrap();
        let error = input.validate().unwrap_err();
        let rejection = error.find_source::<OperationRejection>().unwrap();
        assert_eq!(rejection.data.as_ref().unwrap()["issues"][0]["path"], path);
    }
    let input: DefinitionRevisionInput =
        serde_json::from_value(json!({"version":1,"locale":"zh-CN","documents":documents()}))
            .unwrap();
    input.validate().unwrap();
}
