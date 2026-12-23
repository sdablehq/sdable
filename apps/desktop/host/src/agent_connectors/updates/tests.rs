#![cfg(test)]
use super::*;
fn directory(codex_notes: &str, claude_version: &str) -> DirectorySnapshot {
    let entry = |adapter: &str, version: &str, notes: &str| {
        let package = crate::agent_connectors::npm_directory::managed_package(adapter).unwrap();
        serde_json::json!({"adapter":adapter,"package":package,"version":version,"entry":format!("node_modules/{package}/dist/index.js"),"integrity":"sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA==","releaseNotes":notes,"upstreamVersion":null,"verifiedAgainst":null})
    };
    DirectorySnapshot {
        identity: DirectoryIdentity {
            package: "@sdable/connector-catalog".into(),
            version: claude_version.into(),
            integrity: "fixture integrity".into(),
            archive_url: "http://localhost/catalog.tgz".into(),
            catalog_sha256: "fixture body digest".into(),
        },
        entries: vec![
            entry("codex", "999.1.0", codex_notes),
            entry("claude", claude_version, "Claude notes"),
        ],
    }
}
fn basis() -> ConnectorUpdateBasis {
    ConnectorUpdateBasis {
        node_digest: "node basis".into(),
        selected_client: None,
    }
}
#[test]
fn same_basis_checks_coalesce_and_stale_success_or_failure_cannot_publish() {
    let root = tempfile::tempdir().unwrap();
    let mut owner = ConnectorUpdateOwner::default();
    let bases = BTreeMap::from([("codex".into(), basis()), ("claude".into(), basis())]);
    assert!(owner.begin(1, bases.clone()));
    assert!(!owner.begin(1, bases.clone()));
    assert!(!owner.finish(1, 2, root.path(), Ok(directory("notes", "1.0.0")), 100));
    assert!(owner.begin(2, bases));
    assert!(!owner.finish(1, 2, root.path(), Err("late failure".into()), 101));
    assert!(owner.finish(2, 2, root.path(), Ok(directory("notes", "1.0.0")), 102));
    assert_eq!(owner.snapshot()[0].state, "checked");
    assert_eq!(owner.snapshot()[0].checked_at, Some(102));
    assert!(!owner.needs_check(21600, 103));
    assert!(owner.needs_check(21600, 21702));
    assert!(owner.confirmed("codex", "tampered token").is_err());
}
#[test]
fn other_agent_catalog_change_keeps_exact_confirmation_but_any_selected_fact_or_basis_change_rejects()
 {
    let root = tempfile::tempdir().unwrap();
    let current = directory("notes", "1.0.0");
    let candidate = candidate_from_directory(root.path(), "codex", &current, basis())
        .unwrap()
        .unwrap();
    assert!(confirm_entry(&candidate, &directory("notes", "2.0.0"), &basis()).is_ok());
    assert!(
        confirm_entry(
            &candidate,
            &directory("changed release notes", "2.0.0"),
            &basis()
        )
        .is_err()
    );
    let mut node = basis();
    node.node_digest = "changed Node".into();
    assert!(confirm_entry(&candidate, &current, &node).is_err());
    let mut withdrawn = current.clone();
    withdrawn.entries.remove(0);
    assert!(confirm_entry(&candidate, &withdrawn, &basis()).is_err());
    for field in ["entry", "integrity", "upstreamVersion", "verifiedAgainst"] {
        let mut changed = current.clone();
        changed.entries[0][field] = serde_json::json!("changed fact");
        assert!(
            confirm_entry(&candidate, &changed, &basis()).is_err(),
            "{field}"
        );
    }
}

#[test]
fn every_check_settlement_preserves_install_occupancy_then_failure_allows_recovery() {
    let root = tempfile::tempdir().unwrap();
    let mut owner = ConnectorUpdateOwner::default();
    let bases = BTreeMap::from([("codex".into(), basis()), ("claude".into(), basis())]);
    owner.begin(1, bases.clone());
    owner.finish(1, 1, root.path(), Ok(directory("notes", "1.0.0")), 100);
    let token = owner.snapshot()[0]
        .candidate
        .as_ref()
        .unwrap()
        .confirmation_token
        .clone();
    owner.begin_install("codex", &token).unwrap();
    owner.begin(2, bases.clone());
    owner.failed("early probe or join failure".into(), 101);
    assert_eq!(owner.snapshot()[0].state, "installing");
    owner.unavailable("Node disappeared");
    assert_eq!(owner.snapshot()[0].state, "installing");
    owner.begin(3, bases.clone());
    owner.finish(3, 3, root.path(), Ok(directory("notes", "1.0.0")), 102);
    assert_eq!(owner.snapshot()[0].state, "installing");
    assert!(owner.begin_install("codex", &token).is_err());
    owner.finish_install("codex", Err("download failed".into()));
    assert_eq!(owner.snapshot()[0].state, "failed");
    assert!(owner.snapshot()[0].diagnostic.is_some());
    assert_eq!(owner.snapshot()[0].checked_at, Some(100));
    assert!(!owner.needs_check(21600, 104));
    owner.begin(4, bases);
    owner.finish(4, 4, root.path(), Ok(directory("notes", "1.0.0")), 103);
    assert_eq!(owner.snapshot()[0].state, "checked");
    owner.begin_install("codex", &token).unwrap();
    owner.finish_install("codex", Ok(()));
    assert_eq!(owner.snapshot()[0].state, "unchecked");
    assert!(owner.needs_check(21600, 104));
}

#[cfg(unix)]
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root awaits the real async directory producer and checks its unchanged error projection"
)]
fn directory_producer_error_keeps_identity_in_host_snapshot_and_command_consumer() {
    let root = tempfile::tempdir().unwrap();
    let registry = tauri::async_runtime::block_on(super::super::test_registry::Registry::new());
    registry.publish_catalog_document(Some("{ malformed json"));
    let error =
        tauri::async_runtime::block_on(crate::agent_connectors::npm_directory::read_directory(
            &registry.configuration,
            &registry.npm,
            &registry.node,
        ))
        .unwrap_err();
    assert!(error.find_source::<serde_json::Error>().is_some());
    let message = error.as_error().to_string();
    println!("malformed catalog diagnostic: {message}");
    assert!(message.contains("@sdable/connector-catalog@test"), "{message}");
    assert!(message.contains("could not be read"), "{message}");
    assert!(message.contains("line 1") || message.contains("expected") || message.contains("key must be"), "{message}");
    let mut owner = ConnectorUpdateOwner::default();
    owner.begin(1, BTreeMap::from([("codex".into(), basis())]));
    owner.finish(1, 1, root.path(), Err(error.clone()), 100);
    let detail = owner
        .snapshot()
        .into_iter()
        .find(|state| state.adapter == "codex")
        .unwrap()
        .detail
        .unwrap();
    println!("malformed catalog settings detail: {detail}");
    assert!(detail.contains("@sdable/connector-catalog@test"), "{detail}");
    assert!(detail.contains("could not be read"), "{detail}");
    let snapshot = serde_json::to_value(owner.snapshot()[0].diagnostic.as_ref().unwrap()).unwrap();
    let command = serde_json::to_value(crate::response::CommandError::Failure(
        crate::response::transport_error(
            sdable_core::error::ErrorScope::named("get_agent_catalog"),
            error,
        ),
    ))
    .unwrap();
    assert_eq!(snapshot["code"], 30529);
    assert_eq!(snapshot["code"], command["code"]);
    assert_eq!(snapshot["data"]["errorId"], command["data"]["errorId"]);
}

#[test]
fn verification_settles_independently_of_the_install_state() {
    let mut owner = ConnectorUpdateOwner::default();
    owner.begin_verification("codex", "Verifying the newly installed Connector");
    let verifying = owner
        .snapshot()
        .into_iter()
        .find(|state| state.adapter == "codex")
        .unwrap();
    assert_eq!(verifying.state, "verifying");
    assert_eq!(
        verifying.detail.as_deref(),
        Some("Verifying the newly installed Connector")
    );

    owner.finish_verification("codex", Err("probe cleanup failed".into()));
    let failed = owner
        .snapshot()
        .into_iter()
        .find(|state| state.adapter == "codex")
        .unwrap();
    assert_eq!(failed.state, "failed");
    assert!(failed.diagnostic.is_some());

    owner.finish_verification("codex", Ok(()));
    assert!(
        owner
            .snapshot()
            .iter()
            .any(|item| item.adapter == "codex" && item.state == "failed")
    );
    owner.begin_verification("codex", "Verifying again");
    owner.finish_verification("codex", Ok(()));
    let settled = owner
        .snapshot()
        .into_iter()
        .find(|state| state.adapter == "codex")
        .unwrap();
    assert_eq!(settled.state, "unchecked");
    assert!(settled.detail.is_none());
    assert!(settled.diagnostic.is_none());
}

#[test]
fn cancelling_the_wait_keeps_the_installed_connector() {
    let mut owner = ConnectorUpdateOwner::default();
    owner.states.insert(
        "codex".into(),
        ConnectorUpdateState {
            adapter: "codex".into(),
            state: "installing".into(),
            checked_at: None,
            candidate: None,
            detail: None,
            diagnostic: None,
        },
    );
    assert!(owner.cancel_install("codex"));
    assert!(owner.install_cancelled("codex"));
    owner.finish_cancelled("codex", "Connector upgrade wait was cancelled");
    let state = owner
        .snapshot()
        .into_iter()
        .find(|state| state.adapter == "codex")
        .unwrap();
    assert_eq!(state.state, "unchecked");
    assert_eq!(
        state.detail.as_deref(),
        Some("Connector upgrade wait was cancelled")
    );
    assert!(!owner.install_cancelled("codex"));
    assert!(!owner.cancel_install("codex"));
}
