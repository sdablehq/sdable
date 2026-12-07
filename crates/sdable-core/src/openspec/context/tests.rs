#![cfg(test)]
use super::local::{inspect_local_context_map, read_local_context_map};
use std::{collections::BTreeSet, fs};

#[test]
fn local_declaration_preserves_the_edge_and_identifies_an_unknown_endpoint() {
    let project = tempfile::tempdir().unwrap();
    fs::create_dir(project.path().join(".sdable")).unwrap();
    let specs = project.path().join("openspec/specs");
    for id in ["catalog", "tools"] {
        fs::create_dir_all(specs.join(id)).unwrap();
        fs::write(
            specs.join(id).join("context.yaml"),
            format!("name: {id}\nowns: work\nboundary: limits\n"),
        )
        .unwrap();
    }
    let file = specs.join("tools/context.yaml");
    fs::create_dir(specs.join("catalog/read")).unwrap();
    fs::write(specs.join("catalog/read/spec.md"), [0xff]).unwrap();
    let declaration = "name: Tools\nowns: deliver CLI\nboundary: catalog reads results\noutgoing: [{to: catalog, contract: CLI, deferred: true}]\n";
    fs::write(&file, declaration).unwrap();
    let projection = inspect_local_context_map(project.path()).unwrap();
    let edge = &projection.contexts["tools"].outgoing[0];
    assert_eq!(
        (&*edge.to, &*edge.contract, edge.deferred),
        ("catalog", "CLI", true)
    );
    fs::write(&file, declaration.replace("to: catalog", "to: missing")).unwrap();
    let failure = inspect_local_context_map(project.path()).unwrap_err();
    assert!(failure.to_string().contains("tools -> missing"));
}

#[test]
fn missing_declaration_reports_the_derived_context_path() {
    let project = tempfile::tempdir().unwrap();
    let specs = project.path().join("openspec/specs");
    fs::create_dir_all(specs.join("catalog")).unwrap();
    fs::write(
        specs.join("catalog/context.yaml"),
        "name: Catalog\nowns: work\nboundary: limits\n",
    )
    .unwrap();
    let failure =
        read_local_context_map(project.path(), BTreeSet::from(["tools/read".into()])).unwrap_err();
    assert_eq!(failure.code, "contextMapInvalid");
    assert_eq!(
        failure.path.as_deref(),
        Some(std::path::Path::new("openspec/specs/tools/context.yaml"))
    );
    assert!(failure.message.contains("tools/read"), "{}", failure.message);
}
