#![cfg(test)]
use super::*;
#[test]
fn scope_generates_only_native_resources_and_rejects_missing_identity() {
    let root = tempfile::tempdir().unwrap();
    let scope = json!({"pid":42,"windowId":17,"executablePath":root.path().join("managed-app"),"startedAt":"now","supervisorStartedAt":"before"});
    let policy = manifest(&scope, root.path()).unwrap();
    assert_eq!(policy["version"], 3);
    assert_eq!(policy["resources"]["desktop"]["display"], false);
    #[cfg(not(windows))]
    assert_eq!(policy["resources"]["desktop"]["applications"], json!([42]));
    #[cfg(windows)]
    {
        let resources = &policy["resources"];
        assert!(resources.get("apps").is_none());
        assert!(resources["desktop"].get("applications").is_none());
        assert_eq!(
            resources["desktop"]["windows"],
            json!([{"pid":42,"window_id":17}])
        );
        assert_eq!(
            policy["allow"]["tools"],
            json!([
                "health_report",
                "get_window_state",
                "set_value",
                "end_session"
            ])
        );
        for bad in [Value::Null, json!(0), json!(4294967296_u64)] {
            let mut invalid = scope.clone();
            invalid["windowId"] = bad;
            assert!(manifest(&invalid, root.path()).is_err());
        }
    }
    assert!(policy["resources"]["files"].get("read").is_none());
    let names = policy["allow"]["tools"].as_array().unwrap();
    assert_eq!(names.contains(&json!("end_session")), cfg!(windows));
    assert!(!tools().iter().any(|tool| tool.name == "end_session"));
    for denied in [
        "launch_app",
        "kill_app",
        "clipboard_read",
        "get_desktop_state",
        "set_config",
        "replay_trajectory",
    ] {
        assert!(!names.contains(&json!(denied)));
    }
    assert!(manifest(&json!({"pid":42}), root.path()).is_err());
    for tool in tools() {
        assert_eq!(tool.input_schema["type"], "object");
        let exposed = tool.agent_schema();
        assert_eq!(exposed["properties"], tool.input_schema["properties"]);
        assert!(
            exposed["required"]
                .as_array()
                .is_none_or(|fields| !fields.contains(&json!("pid")))
        );
        assert!(
            tool.input_schema["properties"].get("pid").is_some(),
            "{} must carry an exact application target",
            tool.name
        );
    }
}
