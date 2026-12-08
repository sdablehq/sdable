use super::*;
use crate::commands::selected_node_command;

pub(super) fn ready(
    state: &RegistryState,
    source: &Path,
    workspace: &Path,
    change: &ChangeRecord,
    destination: &str,
) {
    let tmp = tempfile::tempdir().unwrap();
    let index = tmp.path().join("index");
    let node = selected_node_command(state).unwrap();
    let executor = crate::control_plane::process::command_executor();
    let observations = switch_and_observe(workspace, || {
        state.git.execute_sync(|git| {
            let fingerprint = git
                .material_fingerprint(workspace)
                .map_err(ErrorInput::source)?;
            crate::commands::trial_archive::trial_ready(
                &crate::commands::trial_archive::ReadyTrial {
                    git,
                    executor: executor.as_ref(),
                    source,
                    workspace,
                    change,
                    resource_dir: &state.resource_dir,
                    node: node.as_deref(),
                    destination_head: destination,
                    expected_fingerprint: &fingerprint,
                    temporary_index: &index,
                    id: "fixed-switched-ready",
                },
            )
        })?;
        Ok(json!({"eligibleMaterials":true}))
    });
    print_record("fixed_ready_after_default_switch", observations);
}

pub(super) fn archive(
    state: &RegistryState,
    workspace: &Path,
    name: &str,
    original_archive: &Path,
) {
    let node = selected_node_command(state).unwrap();
    let executor = crate::control_plane::process::command_executor();
    let observations = switch_and_observe(workspace, || {
        let (archive, workflow) = crate::commands::context_governance::archive_change(
            executor.as_ref(),
            workspace,
            &state.resource_dir,
            node.as_deref(),
            name,
        )?;
        assert!(archive.already_archived);
        assert_eq!(archive.path, original_archive);
        assert_eq!(workflow.schema(), "sdable-schema-v1");
        Ok(json!({"archive":archive,"fixedSchema":workflow.schema()}))
    });
    print_record("fixed_archive_replay_after_default_switch", observations);
}

fn switch_and_observe(
    workspace: &Path,
    mut observe: impl FnMut() -> Result<Value, ErrorInput>,
) -> Value {
    let config = workspace.join("openspec/config.yaml");
    let declaration = workspace.join("openspec/specs/tools/context.yaml");
    let previous_default = fs::read_to_string(&config).unwrap();
    let original = fs::read_to_string(&declaration).unwrap();
    let next_default = "schema: spec-driven\n";
    fs::write(&config, next_default).unwrap();
    fs::write(
        &declaration,
        format!("{original}outgoing:\n- to: missing\n  contract: dependency\n"),
    )
    .unwrap();
    let missing = |error: ErrorInput| {
        let diagnostic = error
            .find_source::<sdable_core::openspec::ContextDiagnostic>()
            .unwrap();
        assert!(
            diagnostic.message.contains("tools -> missing"),
            "{diagnostic:?}"
        );
        json!({"message":diagnostic.message,"error":error.as_error().to_string()})
    };
    let no_peer = missing(observe().unwrap_err());
    let peer = workspace.join("openspec/specs/missing");
    fs::create_dir(&peer).unwrap();
    fs::write(peer.join("spec.md"), "# Peer capability\n\n## Purpose\n\nRecord a peer.\n\n## Requirements\n\n### Requirement: Peer marker\n\nThe peer SHALL retain its marker.\n\n#### Scenario: Peer marker\n\n- **WHEN** it is read\n- **THEN** its marker is present\n").unwrap();
    let peer_without_declaration = missing(observe().unwrap_err());
    fs::remove_file(peer.join("spec.md")).unwrap();
    fs::remove_dir(peer).unwrap();
    fs::write(&declaration, original).unwrap();
    let corrected = observe().unwrap();
    fs::write(config, &previous_default).unwrap();
    json!({"previousDefault":previous_default,"switchedDefault":next_default,
        "withoutPeerSpec":no_peer,"peerSpecWithoutDeclaration":peer_without_declaration,"corrected":corrected})
}
