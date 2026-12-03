#![cfg(test)]
use super::*;

pub(super) fn fixture() -> (tempfile::TempDir, BehaviorController, ProjectId, ProjectId) {
    let directory = tempfile::tempdir().unwrap();
    let global = directory.path().join("global.json");
    let controller = BehaviorController::new(
        crate::config_store::principle_fixture(&global),
        global,
        None,
    );
    let first = ProjectId::from("p1".to_string());
    let second = ProjectId::from("p2".to_string());
    for project in [&first, &second] {
        let path = directory
            .path()
            .join(project.as_str())
            .join("project.sqlite3");
        crate::control_plane::project_files::create_test_project_file(
            &path,
            project,
            PrincipleStore::default(),
        );
        controller.register(project, path).unwrap();
    }
    (directory, controller, first, second)
}
#[test]
fn partitions_keep_project_content_local_and_global_content_explicit() {
    let (_directory, controller, first, second) = fixture();
    let one = controller
        .create_principle(
            &first,
            "project",
            PrincipleApplication::Base,
            "One".into(),
            "private first".into(),
        )
        .unwrap();
    let two = controller
        .create_principle(
            &second,
            "project",
            PrincipleApplication::Base,
            "Two".into(),
            "private second".into(),
        )
        .unwrap();
    let global = controller
        .create_principle(
            &first,
            "global",
            PrincipleApplication::Optional,
            "Shared".into(),
            "explicit shared".into(),
        )
        .unwrap();
    assert_ne!(one.key, two.key);
    assert_ne!(one.key, global.key);
    assert_eq!(controller.snapshot(&first).unwrap().records().len(), 2);
    let second_view = controller.snapshot(&second).unwrap();
    assert!(
        !second_view
            .records()
            .iter()
            .any(|record| record.key == one.key)
    );
    assert!(
        second_view
            .records()
            .iter()
            .any(|record| record.key == global.key)
    );
    assert!(
        !controller
            .global_snapshot()
            .unwrap()
            .records()
            .iter()
            .any(|record| record.content == "private first")
    );
    assert!(
        !crate::control_plane::project_files::read_test_project_file::<PrincipleStore>(
            &controller.project_path(&second).unwrap(),
            &second,
        )
        .records()
        .iter()
        .any(|record| record.content == "private first")
    );
    assert!(
        controller
            .update_principle(
                &second,
                &one.key,
                one.revision,
                "project",
                one.application,
                "Wrong".into(),
                "overwrite".into()
            )
            .is_err()
    );
}
#[test]
fn scope_updates_keep_identity_and_cas_both_directions() {
    let (_directory, controller, first, second) = fixture();
    let original = controller
        .create_principle(
            &first,
            "project",
            PrincipleApplication::Base,
            "Local".into(),
            "original".into(),
        )
        .unwrap();
    let shared = controller
        .update_principle(
            &first,
            &original.key,
            original.revision,
            "global",
            PrincipleApplication::Optional,
            "Shared".into(),
            "approved shared".into(),
        )
        .unwrap();
    assert_eq!(shared.key, original.key);
    assert_eq!(shared.revision, original.revision + 1);
    assert!(
        controller
            .snapshot(&second)
            .unwrap()
            .records()
            .iter()
            .any(|record| record == &shared)
    );
    let local = controller
        .update_principle(
            &first,
            &shared.key,
            shared.revision,
            "project",
            PrincipleApplication::Base,
            "Local again".into(),
            "private again".into(),
        )
        .unwrap();
    assert_eq!(local.key, original.key);
    assert!(
        !controller
            .snapshot(&second)
            .unwrap()
            .records()
            .iter()
            .any(|record| record.key == local.key)
    );
    assert!(
        !controller
            .global_snapshot()
            .unwrap()
            .records()
            .iter()
            .any(|record| record.content == "private again")
    );
    assert!(
        controller
            .update_principle(
                &first,
                &local.key,
                shared.revision,
                "global",
                local.application,
                "Stale".into(),
                "no".into()
            )
            .is_err()
    );
    assert!(
        controller
            .delete_principle(&first, &local.key, local.revision)
            .is_ok()
    );
}
#[test]
fn project_named_global_cannot_collide_with_global_identity() {
    let project = ProjectId::from("global".to_string());
    let mut local = PrincipleStore::default();
    let mut global = PrincipleStore::default();
    let left = local
        .create(
            PrincipleScope::Project {
                project_id: project.clone(),
            },
            PrincipleApplication::Base,
            "L".into(),
            "local".into(),
        )
        .unwrap();
    let right = global
        .create(
            PrincipleScope::Global,
            PrincipleApplication::Base,
            "G".into(),
            "global".into(),
        )
        .unwrap();
    assert_ne!(left.key, right.key);
    assert_eq!(
        PrincipleStore::effective_snapshot(&global, &local, &project)
            .unwrap()
            .records()
            .len(),
        2
    );
}
