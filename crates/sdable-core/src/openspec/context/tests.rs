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
    let crate::openspec::OpenSpecRuntimeError::Context(diagnostic) = &failure else {
        panic!("expected the original Context diagnostic: {failure}");
    };
    let error = failure.clone().into_definition_error();
    let rejection = error
        .find_source::<crate::error::OperationRejection>()
        .unwrap();
    let data = rejection.data.as_ref().unwrap();
    assert_eq!(data["reason"], "contextMapInvalid");
    assert_eq!(data["issues"][0]["message"], diagnostic.message);
    assert_eq!(
        error.find_source::<super::ContextDiagnostic>(),
        Some(diagnostic)
    );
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
    assert!(
        failure.message.contains("tools/read"),
        "{}",
        failure.message
    );

    fs::create_dir_all(specs.join("tools/read")).unwrap();
    let failure =
        read_local_context_map(project.path(), BTreeSet::from(["tools/read".into()])).unwrap_err();
    let rejection = failure.definition_rejection_data().unwrap();
    assert_eq!(rejection["reason"], "contextMapInvalid");
    assert_eq!(
        rejection["issues"][0]["path"],
        "openspec/specs/tools/context.yaml"
    );
    assert_eq!(
        rejection["issues"][0]["message"],
        "missing Context declaration"
    );
}

#[test]
fn tracked_openspec_can_have_no_current_contexts_or_spec_directory() {
    let project = tempfile::tempdir().unwrap();
    let openspec = project.path().join("openspec");
    fs::create_dir(&openspec).unwrap();
    fs::write(openspec.join("config.yaml"), "schema: sdable-schema-v1\n").unwrap();
    let empty = inspect_local_context_map(project.path()).unwrap();
    assert!(empty.contexts.is_empty());
    assert!(empty.spec_keys.is_empty());
    assert!(!openspec.join("specs").exists());

    let with_keys = BTreeSet::from(["tools/read".into()]);
    let error = read_local_context_map(project.path(), with_keys).unwrap_err();
    assert_eq!(error.code, "contextMapUnsafePath");
}
