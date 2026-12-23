#![cfg(test)]
use super::*;

#[test]
fn principles_are_manual_project_entries_with_revision_checks() {
    let project = ProjectId::from("project:one".to_string());
    let mut store = PrincipleStore::default();
    let created = store
        .create(
            PrincipleScope::Project {
                project_id: project.clone(),
            },
            PrincipleApplication::Optional,
            "  Explicit authority  ".into(),
            "  Keep authority explicit.  ".into(),
        )
        .expect("create");
    assert_eq!(created.title, "Explicit authority");
    assert_eq!(created.content, "Keep authority explicit.");
    assert_eq!(store.applicable_to(&project), vec![created.clone()]);

    let updated = store
        .update(
            &project,
            &created.key,
            1,
            PrincipleScope::Global,
            PrincipleApplication::Base,
            "First principles".into(),
            "Do not infer authority.".into(),
        )
        .expect("update");
    assert_eq!(updated.title, "First principles");
    assert_eq!(updated.revision, 2);
    assert!(
        store
            .update(
                &project,
                &created.key,
                1,
                PrincipleScope::Global,
                PrincipleApplication::Base,
                "Stale".into(),
                "stale".into()
            )
            .is_err()
    );
    store.delete(&project, &created.key, 2).expect("delete");
    assert!(store.applicable_to(&project).is_empty());
}

#[test]
fn application_initial_seeds_the_global_eli5_through_the_ordinary_principle_lifecycle() {
    let store = PrincipleStore::application_initial().expect("initial application principles");
    assert_eq!(store.records().len(), 1);
    let seeded = &store.records()[0];
    assert_eq!(seeded.title, "ELI5");
    assert_eq!(
        seeded.content,
        "Talk to me ELI5 by default and go deeper if I ask."
    );
    assert_eq!(seeded.scope, PrincipleScope::Global);
    assert_eq!(seeded.application, PrincipleApplication::Base);
    assert_eq!(seeded.revision, 1);
    assert!(valid_key(&seeded.key));
    for project in ["project:one", "project:two"] {
        let project = ProjectId::from(project.to_string());
        assert_eq!(
            store
                .effective_for_project(&project, &[])
                .expect("seeded principle is effective"),
            vec![seeded.clone()]
        );
    }
    assert!(PrincipleStore::default().records().is_empty());
}

#[test]
fn basis_changes_only_when_supplied_principles_change() {
    let project = ProjectId::from("project:one".to_string());
    let mut store = PrincipleStore::default();
    let first = store
        .create(
            PrincipleScope::Project {
                project_id: project.clone(),
            },
            PrincipleApplication::Optional,
            "First title".into(),
            "First".into(),
        )
        .expect("first");
    let second = store
        .create(
            PrincipleScope::Global,
            PrincipleApplication::Base,
            "Second title".into(),
            "Second".into(),
        )
        .expect("second");
    assert_ne!(
        basis_fingerprint("specs", &[first.clone()]),
        basis_fingerprint("specs", &[second])
    );
    assert_eq!(
        basis_fingerprint("specs", &[first.clone()]),
        basis_fingerprint("specs", &[first])
    );
}

#[test]
fn runtime_rejects_legacy_or_missing_principles_without_rewriting_them() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("principles.json");
    let identity = crate::managed_storage::Identity::application("app.principles", 1);
    assert!(
        crate::managed_storage::read_current::<PrincipleStore>(
            &path,
            &identity,
            PrincipleStore::validate_application_storage,
        )
        .is_err()
    );
    assert!(!path.exists());
    let original = r#"{"nextId":1,"principles":[{"projectId":"project:one","key":"principle:1","content":"First principles","revision":1}]}"#;
    fs::write(&path, original).unwrap();
    assert!(
        crate::managed_storage::read_current::<PrincipleStore>(
            &path,
            &identity,
            PrincipleStore::validate_application_storage,
        )
        .is_err()
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    fs::write(
        &path,
        r#"{"nextId":0,"principles":[],"unknown":"unclaimed"}"#,
    )
    .unwrap();
    assert!(
        crate::managed_storage::read_current::<PrincipleStore>(
            &path,
            &identity,
            PrincipleStore::validate_application_storage,
        )
        .is_err()
    );
}

#[test]
fn effective_set_unions_global_and_project_base_with_selected_optional() {
    let first_project = ProjectId::from("project:one".to_string());
    let second_project = ProjectId::from("project:two".to_string());
    let mut store = PrincipleStore::default();
    let global_base = store
        .create(
            PrincipleScope::Global,
            PrincipleApplication::Base,
            "First principles".into(),
            "Trace the earliest error.".into(),
        )
        .expect("global base");
    let project_base = store
        .create(
            PrincipleScope::Project {
                project_id: first_project.clone(),
            },
            PrincipleApplication::Base,
            "Project boundary".into(),
            "Keep this repository boundary.".into(),
        )
        .expect("project base");
    let optional = store
        .create(
            PrincipleScope::Global,
            PrincipleApplication::Optional,
            "Security review".into(),
            "Run only when selected.".into(),
        )
        .expect("optional");

    assert_eq!(
        store
            .effective_for_project(&first_project, std::slice::from_ref(&optional.key))
            .expect("first effective"),
        vec![global_base.clone(), project_base, optional.clone()]
    );
    assert_eq!(
        store
            .effective_for_project(&second_project, &[])
            .expect("second effective"),
        vec![global_base]
    );
}

#[test]
fn principle_input_refusal_does_not_allocate_an_identity() {
    let mut store = PrincipleStore::default();
    let invalid = store
        .create(
            PrincipleScope::Global,
            PrincipleApplication::Optional,
            "".into(),
            "Content".into(),
        )
        .unwrap_err();
    assert!(invalid.is_rejection());
    assert!(store.records().is_empty());
}

#[test]
fn recreating_a_project_after_promoting_a_principle_never_reuses_its_sequence() {
    let project = ProjectId::from("project:test".to_owned());
    let scope = PrincipleScope::Project {
        project_id: project.clone(),
    };
    let mut first = PrincipleStore::default();
    let created = first
        .create(
            scope.clone(),
            PrincipleApplication::Base,
            "Title".into(),
            "Rule".into(),
        )
        .unwrap();
    let promoted = first
        .update(
            &project,
            &created.key,
            1,
            PrincipleScope::Global,
            PrincipleApplication::Base,
            created.title,
            created.content,
        )
        .unwrap();
    assert_eq!(promoted.key, created.key);
    let mut rebuilt = PrincipleStore::default();
    for _ in 0..12 {
        let next = rebuilt
            .create(
                scope.clone(),
                PrincipleApplication::Base,
                "Title".into(),
                "Rule".into(),
            )
            .unwrap();
        assert!(valid_key(&next.key));
        assert_ne!(next.key, promoted.key);
    }
    let merged = PrincipleStore::effective_snapshot(&first, &rebuilt, &project).unwrap();
    assert_eq!(merged.records().len(), 13);
    assert!(
        serde_json::to_value(merged)
            .unwrap()
            .get("nextId")
            .is_none()
    );
}
