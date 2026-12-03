#![cfg(test)]
use super::*;

#[test]
fn service_tool_schemas_expose_distinct_complete_contracts() {
    let list = list_project_services_schema();
    let create = create_project_service_schema();
    let update = update_project_service_schema();
    let delete = delete_project_service_schema();
    let service = &create["properties"]["service"];
    let properties = service["properties"].as_object().unwrap();
    assert!(!properties.contains_key("id"));
    assert!(properties.contains_key("bundleId"));
    assert!(!properties.contains_key("bundle"));
    assert!(properties.contains_key("configuration"));
    assert!(!properties.contains_key("dependsOnServiceIds"));
    assert!(!properties.contains_key("presentation"));
    assert!(!properties.contains_key("timeoutSeconds"));
    assert!(!properties.contains_key("formatVersion"));
    assert!(!properties.contains_key("execution"));
    assert_eq!(list["required"], serde_json::json!([]));
    assert_eq!(list["properties"]["serviceId"]["type"], "string");
    assert_eq!(list["properties"]["bundleId"]["type"], "string");
    assert_eq!(create["required"], serde_json::json!(["service"]));
    assert_eq!(
        update["required"],
        serde_json::json!(["serviceId", "expectedRevision", "service"])
    );
    assert_eq!(delete["required"], serde_json::json!(["serviceId"]));
    assert_eq!(list["additionalProperties"], false);
    assert_eq!(create["additionalProperties"], false);
    assert_eq!(update["additionalProperties"], false);
    assert_eq!(delete["additionalProperties"], false);
}

#[test]
fn service_schema_keeps_bundle_configuration_opaque() {
    let schema = project_service_configuration_schema();
    assert!(schema["properties"].get("serviceType").is_none());
    assert_eq!(schema["properties"]["configuration"]["type"], "object");
    assert!(
        schema["properties"]["configuration"]
            .get("properties")
            .is_none()
    );
}

#[test]
fn service_tools_are_distinct_and_general_settings_excludes_service_fields() {
    assert_eq!(
        LIST_PROJECT_SERVICES_TOOL.as_str(),
        "sdable_list_project_services"
    );
    assert_eq!(
        CREATE_PROJECT_SERVICE_TOOL.as_str(),
        "sdable_create_project_service"
    );
    assert_eq!(
        UPDATE_PROJECT_SERVICE_TOOL.as_str(),
        "sdable_update_project_service"
    );
    assert_eq!(
        DELETE_PROJECT_SERVICE_TOOL.as_str(),
        "sdable_delete_project_service"
    );
    let read = read_agent_settings_schema();
    assert_eq!(read["properties"], serde_json::json!({}));
    let preferred = update_preferred_agents_schema();
    assert_eq!(preferred["required"], serde_json::json!(["adapters"]));
    assert_eq!(preferred["properties"]["adapters"]["maxItems"], 3);
    let intents = update_agent_intents_schema();
    assert_eq!(intents["required"], serde_json::json!(["configuration"]));
    for schema in [&read, &preferred, &intents] {
        let properties = schema["properties"].as_object().unwrap();
        assert!(!properties.contains_key("service"));
        assert!(!properties.contains_key("serviceId"));
        assert!(!properties.contains_key("mode"));
        assert_eq!(schema["additionalProperties"], false);
    }
}

#[test]
fn catalog_isolates_bundle_schema_failure_and_projects_only_data_schema() {
    let reference = sdable_core::runtime::ServiceBundleReference {
        id: "web".into(),
        version: "1.0.0".into(),
        digest: "digest".into(),
    };
    let ready = service_catalog_bundle(
        crate::preview_bundle::PreviewBundleId::Web,
        Ok(reference.clone()),
        |_, action| {
            Ok(if action == "templates" {
                serde_json::json!([{"id":"web"}])
            } else {
                serde_json::json!({"schemaVersion":1,"schema":{"type":"object"},"uiSchema":{"type":"VerticalLayout"},"translations":{"en-US":{}}})
            })
        },
    );
    assert_eq!(
        ready["configurationSchema"],
        serde_json::json!({"type":"object"})
    );
    assert!(ready.get("uiSchema").is_none());
    assert!(ready.get("translations").is_none());
    let failed = service_catalog_bundle(
        crate::preview_bundle::PreviewBundleId::Web,
        Ok(reference),
        |_, action| {
            if action == "schema" {
                Err("old editor protocol".into())
            } else {
                Ok(serde_json::json!([]))
            }
        },
    );
    assert_eq!(failed["id"], "web");
    assert_eq!(failed["unavailable"], "old editor protocol");
    assert!(failed.get("templates").is_none());
}

#[test]
fn dependency_tool_input_is_a_single_relation_and_rejects_full_configuration() {
    let schema = project_service_dependency_schema();
    assert_eq!(
        schema["required"],
        serde_json::json!(["serviceId", "dependencyServiceId", "expectedRevision"])
    );
    let parsed: ServiceDependencyInput = serde_json::from_value(serde_json::json!({
        "serviceId":"web", "dependencyServiceId":"backend", "expectedRevision":2
    }))
    .unwrap();
    assert_eq!(parsed.service_id, "web");
    assert_eq!(parsed.dependency_service_id, "backend");
    assert_eq!(parsed.expected_revision, 2);
    assert!(
        serde_json::from_value::<ServiceDependencyInput>(serde_json::json!({
            "serviceId":"web", "dependencyServiceId":"backend", "expectedRevision":2,
            "configuration":{}
        }))
        .is_err()
    );
}

#[test]
fn project_service_catalog_reads_only_selected_bundle_contract() {
    use sdable_core::runtime::{ProjectServiceConfiguration, RuntimeStore, ServiceBundleReference};
    use std::cell::RefCell;
    let project = ProjectId::from("project:catalog-test".to_owned());
    let reference = |id: crate::preview_bundle::PreviewBundleId| -> Result<_, ErrorInput> {
        Ok(ServiceBundleReference {
            id: id.as_str().into(),
            version: "1.0.0".into(),
            digest: "a".repeat(64),
        })
    };
    let mut store = RuntimeStore::default();
    let service = store
        .create_service(
            project.clone(),
            ProjectServiceConfiguration {
                format_version: 1,
                name: "Web".into(),
                bundle: reference(crate::preview_bundle::PreviewBundleId::Web).unwrap(),
                configuration: serde_json::json!({"start":"npm run dev"}),
                depends_on_service_ids: vec![],
                presentation: None,
                timeout_seconds: 120,
            },
        )
        .unwrap();
    let calls = RefCell::new(Vec::new());
    let fetch = |id: crate::preview_bundle::PreviewBundleId,
                 _: &ServiceBundleReference,
                 action: &str|
     -> Result<serde_json::Value, ErrorInput> {
        calls
            .borrow_mut()
            .push((id.as_str().to_owned(), action.to_owned()));
        if action == "templates" {
            Ok(serde_json::json!([]))
        } else {
            Ok(serde_json::json!({"schemaVersion":1,"schema":{"type":"object"}}))
        }
    };
    let catalog = project_service_catalog(
        || Ok(store.clone()),
        &project,
        None,
        None,
        &reference,
        &fetch,
    )
    .unwrap();
    assert!(
        calls.borrow().is_empty(),
        "default catalog must not execute Node or Bundle actions"
    );
    assert_eq!(catalog["services"][0]["id"], service.id.as_str());
    assert!(catalog["services"][0].get("configuration").is_none());
    let detail = project_service_catalog(
        || Ok(store.clone()),
        &project,
        Some(service.id.as_str().into()),
        None,
        &reference,
        &fetch,
    )
    .unwrap();
    assert_eq!(
        detail["service"]["configuration"],
        service.configuration.configuration
    );
    assert_eq!(detail["service"]["revision"], service.revision);
    assert_eq!(
        *calls.borrow(),
        vec![
            ("web".into(), "templates".into()),
            ("web".into(), "schema".into())
        ]
    );
    calls.borrow_mut().clear();
    let failure = project_service_catalog(
        || Ok(store.clone()),
        &project,
        Some(service.id.as_str().into()),
        None,
        &reference,
        |_, _, action| {
            calls.borrow_mut().push(("web".into(), action.into()));
            Err("bundle unavailable".into())
        },
    )
    .unwrap();
    assert_eq!(failure["service"]["revision"], service.revision);
    assert_eq!(
        failure["service"]["configuration"],
        service.configuration.configuration
    );
    assert_eq!(failure["bundle"]["unavailable"], "bundle unavailable");
    assert!(failure["bundle"].get("diagnostic").is_some());
    assert_eq!(calls.borrow().len(), 1);
    calls.borrow_mut().clear();
    let bundle = project_service_catalog(
        || Ok(store.clone()),
        &project,
        None,
        Some("web".into()),
        &reference,
        &fetch,
    )
    .unwrap();
    assert!(bundle["service"].is_null());
    assert_eq!(bundle["bundle"]["configurationSchema"]["type"], "object");
    assert_eq!(calls.borrow().len(), 2);
    assert!(
        project_service_catalog(
            || panic!("conflicting targets must be rejected before the snapshot"),
            &project,
            Some(service.id.as_str().into()),
            Some("web".into()),
            &reference,
            &fetch
        )
        .is_err()
    );
    assert!(
        project_service_catalog(
            || Ok(store.clone()),
            &project,
            Some("missing".into()),
            None,
            &reference,
            &fetch
        )
        .is_err()
    );
}
