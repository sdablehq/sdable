use sdable_core::acceptance::{AcceptProgress, AcceptStep, AcceptStepState};
use sdable_core::error::ErrorInput;
use std::path::{Component, Path};

pub(super) fn verify_interrupted_archive_basis(
    progress: &AcceptProgress,
    workspace: &Path,
    name: Option<&str>,
    verify_original: impl FnOnce() -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    let interrupted = progress
        .step(AcceptStep::ArchiveOpenSpec)
        .is_some_and(|step| {
            matches!(
                step.state,
                AcceptStepState::Active | AcceptStepState::Failed
            )
        });
    if !interrupted {
        return Ok(());
    }
    let name = name.ok_or("Interrupted archive has no OpenSpec identity")?;
    if !matches!(
        Path::new(name).components().collect::<Vec<_>>().as_slice(),
        [Component::Normal(_)]
    ) {
        return Err("Interrupted archive has an invalid OpenSpec identity".into());
    }
    if workspace
        .join("openspec/changes")
        .join(name)
        .try_exists()
        .map_err(ErrorInput::source)?
    {
        verify_original()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{
        context_governance::archive_change, definition_materialization::set_skip_specs,
    };
    use sdable_core::{ProjectId, authority::ChangeId, openspec::create_openspec_change};
    use std::{fs, path::PathBuf};

    #[test]
    fn formal_v1_interrupted_active_archive_requires_the_original_review_basis() {
        let dir = tempfile::tempdir().unwrap();
        let active = dir.path().join("openspec/changes/example");
        std::fs::create_dir_all(&active).unwrap();
        std::fs::write(active.join("proposal.md"), "original").unwrap();
        let mut progress = AcceptProgress::new(
            ProjectId::from("p".to_string()),
            ChangeId::from("c".to_string()),
            1,
            "original".into(),
        );
        for state in [AcceptStepState::Active, AcceptStepState::Failed] {
            progress
                .step_mut(AcceptStep::ArchiveOpenSpec)
                .unwrap()
                .state = state;
            verify_interrupted_archive_basis(&progress, dir.path(), Some("example"), || Ok(()))
                .unwrap();
            let error =
                verify_interrupted_archive_basis(&progress, dir.path(), Some("example"), || {
                    Err("reviewed material changed".into())
                })
                .unwrap_err();
            assert!(
                error
                    .as_error()
                    .to_string()
                    .contains("reviewed material changed")
            );
            assert_eq!(
                std::fs::read_to_string(active.join("proposal.md")).unwrap(),
                "original"
            );
        }
    }

    #[test]
    fn formal_v1_interrupted_archive_recognizes_the_original_result_once() {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path();
        let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.runtime");
        let node = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|dir| dir.join("node"))
            .find(|path| path.is_file())
            .unwrap();
        let executor = crate::control_plane::process::command_executor();
        let name = "confirmed-archive";
        fs::create_dir(workspace.join("openspec")).unwrap();
        fs::write(
            workspace.join("openspec/config.yaml"),
            "schema: sdable-schema-v1\n",
        )
        .unwrap();
        let domain = workspace.join("openspec/specs/tools");
        fs::create_dir_all(&domain).unwrap();
        fs::write(
            domain.join("context.yaml"),
            "name: Tools\nowns: CLI\nboundary: runs tools\n",
        )
        .unwrap();
        let created = create_openspec_change(
            executor.as_ref(),
            workspace,
            &resources,
            Some(&node),
            name,
            "Archive a confirmed structural change",
            "Verify replay",
        )
        .unwrap();
        fs::write(
            created.path.join("proposal.md"),
            "## Why\n\nRecord the structural ownership.\n\n## What Changes\n\nDocument the owner.\n\n## Impact\n\nTools Context.\n",
        )
        .unwrap();
        fs::write(
            created.path.join("tasks.md"),
            "## 1. Work\n\n- [x] 1.1 Document the owner\n",
        )
        .unwrap();
        set_skip_specs(&created.path, true).unwrap();

        let run = || archive_change(executor.as_ref(), workspace, &resources, Some(&node), name);
        let (original, original_workflow) = run().unwrap();
        assert!(original_workflow.uses_local_context());
        assert!(!original.already_archived);
        let original_pin = fs::read(
            original
                .path
                .join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE),
        )
        .unwrap();
        let mut progress = AcceptProgress::new(
            ProjectId::from("p".to_string()),
            ChangeId::from("c".to_string()),
            1,
            "original".into(),
        );
        progress
            .step_mut(AcceptStep::ArchiveOpenSpec)
            .unwrap()
            .state = AcceptStepState::Active;
        verify_interrupted_archive_basis(&progress, workspace, Some(name), || {
            panic!("the archive moved the original reviewed material")
        })
        .unwrap();
        fs::write(
            workspace.join("openspec/config.yaml"),
            "schema: spec-driven\n",
        )
        .unwrap();
        let declaration = domain.join("context.yaml");
        let original_declaration = fs::read_to_string(&declaration).unwrap();
        fs::write(
            &declaration,
            format!("{original_declaration}outgoing:\n- to: missing\n  contract: dependency\n"),
        )
        .unwrap();
        let failure = run().unwrap_err();
        let diagnostic = failure
            .find_source::<sdable_core::openspec::ContextDiagnostic>()
            .unwrap();
        assert!(
            diagnostic.message.contains("tools -> missing"),
            "{diagnostic:?}"
        );
        let peer = workspace.join("openspec/specs/missing/spec.md");
        fs::create_dir_all(peer.parent().unwrap()).unwrap();
        fs::write(&peer, "# Peer capability\n\n## Purpose\n\nRecord a valid peer capability.\n\n## Requirements\n\n### Requirement: Peer marker\n\nThe peer SHALL retain its marker.\n\n#### Scenario: Peer marker\n\n- **WHEN** the peer is read\n- **THEN** its marker is present\n").unwrap();
        let failure = run().unwrap_err();
        let diagnostic = failure
            .find_source::<sdable_core::openspec::ContextDiagnostic>()
            .unwrap();
        assert!(
            diagnostic.message.contains("tools -> missing"),
            "{diagnostic:?}"
        );
        fs::remove_dir_all(peer.parent().unwrap()).unwrap();
        fs::write(&declaration, original_declaration).unwrap();
        let (replay, recovered_workflow) = run().unwrap();
        assert_eq!(recovered_workflow.workflow(), original_workflow.workflow());
        assert!(replay.already_archived);
        assert_eq!(replay.path, original.path);
        assert_eq!(
            fs::read(
                replay
                    .path
                    .join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE)
            )
            .unwrap(),
            original_pin
        );
        assert_eq!(
            fs::read_dir(replay.path.parent().unwrap()).unwrap().count(),
            1
        );
        assert!(!created.path.exists());
    }
}
