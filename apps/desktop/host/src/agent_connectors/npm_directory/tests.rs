#![cfg(test)]
use super::*;
fn entry(adapter: &str) -> serde_json::Value {
    let package = managed_package(adapter).unwrap();
    serde_json::json!({"adapter": adapter, "package":package,"version":"1.0.0","entry":format!("node_modules/{package}/dist/index.js"),"integrity":format!("sha512-{}",base64::engine::general_purpose::STANDARD.encode([0;64])),"releaseNotes":"release notes","upstreamVersion":null,"verifiedAgainst":null})
}
fn archive(catalog: serde_json::Value, manifest: serde_json::Value, extra: bool) -> Vec<u8> {
    let compressed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut archive = tar::Builder::new(compressed);
    let files = [
        ("package/package.json", manifest.to_string()),
        ("package/catalog.json", catalog.to_string()),
        ("package/catalog.schema.json", "{}".into()),
        ("package/LICENSE", "fixture license".into()),
    ];
    for (path, body) in &files {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        archive
            .append_data(&mut header, path, body.as_bytes())
            .unwrap();
    }
    if extra {
        let mut header = tar::Header::new_gnu();
        header.set_size(0);
        header.set_mode(0o644);
        header.set_cksum();
        archive
            .append_data(&mut header, "package/LICENSE", &[][..])
            .unwrap();
    }
    archive.into_inner().unwrap().finish().unwrap()
}
fn read(bytes: &[u8]) -> Result<DirectorySnapshot, ErrorInput> {
    read_archive(
        bytes,
        "@sdable/connector-catalog",
        "0.1.0",
        "fixture integrity",
        "http://localhost/catalog.tgz",
    )
}
#[test]
#[ignore = "requires the archive from prepareConnectorCatalog"]
fn prepared_catalog_is_readable_by_the_host() {
    let path = std::env::var_os("SDABLE_TEST_CONNECTOR_CATALOG_ARCHIVE").unwrap();
    let manifest: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../connectors/catalog/package.json"
    ))
    .unwrap();
    let bytes = std::fs::read(path).unwrap();
    let snapshot = read_archive(
        &bytes,
        manifest["name"].as_str().unwrap(),
        manifest["version"].as_str().unwrap(),
        "local build",
        "local build",
    )
    .unwrap();
    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../connectors/catalog/catalog.json"
    ))
    .unwrap();
    for item in expected["connectors"].as_array().unwrap() {
        let adapter = item["adapter"].as_str().unwrap();
        let entry = snapshot.entry(adapter).unwrap().unwrap();
        assert_eq!(entry.integrity, item["integrity"]);
        assert_eq!(entry.version, item["version"]);
        println!("{adapter} {} {}", entry.version, entry.integrity);
    }
    println!("catalog_sha256={}", snapshot.identity.catalog_sha256);
}

#[test]
fn previous_catalog_version_is_rejected_before_entry_selection() {
    let manifest = serde_json::json!({"name":"@sdable/connector-catalog","version":"0.1.0"});
    let old = serde_json::json!({"schemaVersion":3,"connectors":[entry("codex")]});
    let error = read(&archive(old, manifest, false)).unwrap_err();
    assert!(error
        .as_error()
        .to_string()
        .contains("directory catalog schemaVersion must be 1"));
}
#[test]
fn safe_data_archive_preserves_full_entry_and_agent_error_isolation() {
    let mut invalid_codex = entry("codex");
    invalid_codex["entry"] = "../../escape.js".into();
    let bytes = archive(
        serde_json::json!({"schemaVersion":1,"connectors":[invalid_codex,entry("claude")]}),
        serde_json::json!({"name":"@sdable/connector-catalog","version":"0.1.0"}),
        false,
    );
    let snapshot = read(&bytes).unwrap();
    assert!(snapshot.entry("codex").is_err());
    assert_eq!(
        snapshot.entry("claude").unwrap().unwrap().release_notes,
        "release notes"
    );
    assert_eq!(snapshot.identity.catalog_sha256.len(), 64);
    assert!(snapshot.entry("opencode").unwrap().is_none());
}
#[test]
fn data_archive_rejects_executable_manifest_and_duplicates() {
    let catalog = serde_json::json!({"schemaVersion":1,"connectors":[entry("codex")]});
    let manifest = serde_json::json!({"name":"@sdable/connector-catalog","version":"0.1.0"});
    assert!(read(&archive(catalog.clone(), manifest.clone(), true)).is_err());
    let mut executable = manifest.clone();
    executable["scripts"] = serde_json::json!({"install":"execute"});
    assert!(read(&archive(catalog.clone(), executable, false)).is_err());
    let duplicate = serde_json::json!({"schemaVersion":1,"connectors":[entry("codex"),entry("codex"),entry("claude")]});
    let snapshot = read(&archive(duplicate, manifest, false)).unwrap();
    assert!(snapshot.entry("codex").is_err());
    assert!(snapshot.entry("claude").unwrap().is_some());
}
#[test]
fn archives_cannot_leave_selected_registry_and_integrity_is_exact() {
    assert!(
        check_archive_source(
            "http://localhost:4873/",
            "http://localhost:4873/catalog.tgz"
        )
        .is_ok()
    );
    for source in [
        "http://localhost:4980/catalog.tgz",
        "https://registry.npmjs.org/catalog.tgz",
        "http://user:secret@localhost:4873/catalog.tgz",
    ] {
        assert!(check_archive_source("http://localhost:4873/", source).is_err());
    }
    assert!(integrity_digest("sha512-invalid").is_err());
    assert_eq!(
        integrity_digest(entry("codex")["integrity"].as_str().unwrap())
            .unwrap()
            .len(),
        64
    );
}
