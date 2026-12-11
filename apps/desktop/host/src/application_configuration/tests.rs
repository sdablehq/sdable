#![cfg(test)]
use super::*;
#[test]
fn generated_snapshot_decodes_and_projection_excludes_private_material() {
    let config = ApplicationConfiguration::embedded().unwrap();
    let value = serde_json::to_value(config.projection()).unwrap();
    assert!(matches!(
        value["environment"].as_str(),
        Some("test" | "production")
    ));
    let encoded = value.to_string();
    assert!(!encoded.contains("publicKey"));
    assert!(!encoded.contains("publishing"));
    assert_eq!(value["tiltCatalogUrl"], config.delivery.tilt.catalog_url);
    let other = ApplicationConfiguration::decode(EMBEDDED).unwrap();
    assert_eq!(value, serde_json::to_value(other.projection()).unwrap());
}
#[test]
fn missing_unknown_and_invalid_material_fail_once_without_input_echo() {
    let original: serde_json::Value = serde_json::from_str(EMBEDDED).unwrap();
    for changed in [
        {
            let mut value = original.clone();
            value["connectors"]["catalogTag"] = "latest".into();
            value
        },
        {
            let mut value = original.clone();
            value["connectors"]["catalogPackage"] = "@other/catalog".into();
            value
        },
        {
            let mut value = original.clone();
            value["connectors"]["checkIntervalSeconds"] = 0.into();
            value
        },
        {
            let mut value = original.clone();
            value["connectors"]["checkIntervalSeconds"] = 4294967296_u64.into();
            value
        },
        {
            let mut value = original.clone();
            value["connectors"]["npmRegistry"] =
                "https://user:secret-value-do-not-echo@registry.npmjs.org/".into();
            value
        },
        {
            let mut value = original.clone();
            value["environment"] = "production".into();
            value["connectors"]["catalogTag"] = "stable".into();
            value["connectors"]["npmRegistry"] = "https://registry.example.invalid/".into();
            value
        },
        {
            let mut value = original.clone();
            value["privateToken"] = "secret-value-do-not-echo".into();
            value
        },
        {
            let mut value = original.clone();
            value["environment"] = "secret-value-do-not-echo".into();
            value
        },
        {
            let mut value = original.clone();
            value["delivery"]
                .as_object_mut()
                .unwrap()
                .remove("publicKey");
            value
        },
        {
            let mut value = original.clone();
            value["schemaVersion"] = 7.into();
            value
        },
        {
            let mut value = original.clone();
            value["delivery"]["connectTimeoutSeconds"] = 0.into();
            value
        },
        {
            let mut value = original.clone();
            value["delivery"]["connectTimeoutSeconds"] = 2147483648_u64.into();
            value
        },
    ] {
        let error = ApplicationConfiguration::decode(&changed.to_string()).unwrap_err();
        assert_eq!(error.code, SCOPE.descriptor().code);
        assert!(
            !error
                .diagnostic_data()
                .to_string()
                .contains("secret-value-do-not-echo")
        );
        let propagated = crate::response::transport_error(
            ErrorScope::named("startupInitializationFailed"),
            error.clone(),
        );
        assert_eq!(error.error_id(), propagated.error_id());
        assert_eq!(error.code, propagated.code);
    }
}
#[test]
fn disabled_updates_decode_without_conditional_fields_and_stay_explicit() {
    let mut value: serde_json::Value = serde_json::from_str(EMBEDDED).unwrap();
    value["updater"]["enabled"] = false.into();
    value["updater"].as_object_mut().unwrap().remove("endpoint");
    value["updater"]
        .as_object_mut()
        .unwrap()
        .remove("publicKey");
    let config = ApplicationConfiguration::decode(&value.to_string()).unwrap();
    let owner =
        crate::commands::app_update::AppUpdate::new(config.environment, config.updater.clone());
    let status = serde_json::to_value(owner.read_status_for_test()).unwrap();
    assert_eq!(status["phase"], "disabled");
    assert!(status["disabledReason"].as_str().is_some());
    value["updater"]["enabled"] = true.into();
    assert_eq!(
        ApplicationConfiguration::decode(&value.to_string())
            .unwrap_err()
            .context["field"],
        "updater.endpoint"
    );
}

#[test]
fn network_sources_share_the_producer_loopback_boundary() {
    for host in [
        "localhost",
        "localhost.",
        "registry.localhost",
        "registry.localhost.",
        "127.0.0.1",
        "[::1]",
        "[::ffff:127.0.0.1]",
        "[::ffff:7f00:1]",
    ] {
        for scheme in ["http", "https"] {
            let url = format!("{scheme}://{host}:4873/package.tgz");
            assert!(Environment::Test.permits_network_url(&url), "{url}");
            assert!(!Environment::Production.permits_network_url(&url), "{url}");
        }
    }
    for url in [
        "https://registry.example.invalid/package.tgz",
        "https://127.example.invalid/package.tgz",
        "https://localhost.example.invalid/package.tgz",
        "https://[::ffff:192.0.2.1]/package.tgz",
    ] {
        assert!(!Environment::Test.permits_network_url(url), "{url}");
        assert!(Environment::Production.permits_network_url(url), "{url}");
    }
    for url in [
        "http://registry.example.invalid/package.tgz",
        "https://user@registry.example.invalid/package.tgz",
        "https://localhost/package.tgz#fragment",
        "file:///tmp/package.tgz",
    ] {
        assert!(!Environment::Test.permits_network_url(url), "{url}");
        assert!(!Environment::Production.permits_network_url(url), "{url}");
    }
}

#[test]
fn omitted_production_preview_is_disabled_and_refused() {
    let mut value: serde_json::Value = serde_json::from_str(EMBEDDED).unwrap();
    value["environment"] = "production".into();
    value["connectors"]["catalogTag"] = "stable".into();
    value["connectors"]["npmRegistry"] = "https://registry.npmjs.org/".into();
    value["delivery"].as_object_mut().unwrap().remove("preview");
    let config = ApplicationConfiguration::decode(&value.to_string()).unwrap();
    assert!(!config.preview_enabled());
    let projection = serde_json::to_value(config.projection()).unwrap();
    assert_eq!(projection["previewEnabled"], false);
    assert!(projection["previewCatalogUrl"].is_null());
    let error = config.require_preview().unwrap_err();
    assert_eq!(error.code, ErrorScope::named("previewDisabled").descriptor().code);
}
