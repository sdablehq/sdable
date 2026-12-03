#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{AttemptId, ChangeId},
    runtime::*,
};

#[test]
fn current_projection_and_activity_resolution_share_basis_and_surface_qualification() {
    let project = ProjectId::from("projection".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    let mut runtime = RuntimeStore::default();
    let service = crate::preview_provider::tests::service();
    let mut selection = ChangeRuntimeSelection {
        project_id: project.clone(),
        change_id: ChangeId::from("change".to_string()),
        inherit_project_defaults: false,
        selected_service_ids: vec![service.id.clone()],
        revision: 1,
        updated_at_ms: 1,
    };
    let basis = runtime
        .adopt_runtime_basis(
            &selection,
            attempt.clone(),
            vec![service.clone()],
            Some("node".into()),
            1,
        )
        .unwrap();
    let mut binding = AttemptServiceBinding::new(&basis, &service, "/tmp/projection".into());
    binding.state = ServiceRuntimeState::Stopped;
    runtime.put_binding(binding.clone());
    assert_eq!(project_preview_binding(&runtime, binding.clone()), binding);
    assert_eq!(
        resolve_preview_binding(&runtime, &attempt, None).unwrap(),
        binding
    );
    for mutate in [0, 1, 2, 3] {
        let mut stale = binding.clone();
        match mutate {
            0 => stale.runtime_revision += 1,
            1 => stale.runtime_basis_digest = "different".into(),
            2 => stale.project_id = ProjectId::from("foreign".to_string()),
            _ => stale.change_id = ChangeId::from("foreign".to_string()),
        }
        runtime.put_binding(stale.clone());
        let projected = project_preview_binding(&runtime, stale.clone());
        let mut expected = stale.clone();
        expected.preview = None;
        assert_eq!(projected, expected);
        assert!(resolve_preview_binding(&runtime, &attempt, Some(service.id.as_str())).is_err());
        assert_eq!(runtime.binding(&attempt, &service.id).unwrap(), stale);
    }
    runtime.put_binding(binding.clone());
    selection.revision = 2;
    let mut no_surface = service.clone();
    no_surface.presentation = None;
    let next = runtime
        .adopt_runtime_basis(
            &selection,
            attempt.clone(),
            vec![no_surface.clone()],
            Some("node".into()),
            2,
        )
        .unwrap();
    let mut migrated = AttemptServiceBinding::new(&next, &no_surface, "/tmp/projection".into());
    migrated.preview = binding.preview.clone();
    runtime.put_binding(migrated.clone());
    assert!(
        project_preview_binding(&runtime, migrated.clone())
            .preview
            .is_none()
    );
    assert!(resolve_preview_binding(&runtime, &attempt, None).is_err());
    assert_eq!(runtime.binding(&attempt, &service.id).unwrap(), migrated);
    selection.revision = 3;
    selection.selected_service_ids.clear();
    runtime
        .adopt_runtime_basis(&selection, attempt.clone(), vec![], Some("node".into()), 3)
        .unwrap();
    assert!(
        project_preview_bindings(&runtime, runtime.bindings_for_project(&project))[0]
            .preview
            .is_none()
    );
    assert!(current_preview_bindings(&runtime, &attempt).is_empty());
    assert_eq!(runtime.binding(&attempt, &service.id).unwrap(), migrated);
}
