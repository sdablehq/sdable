#![cfg(test)]
use super::*;
use rusqlite::OptionalExtension;
use sdable_core::{
    ProjectRegistry, authority::ChangeId, authority_storage::AuthorityRepository,
    project_storage::ProjectRemovalStore,
};

fn copy_input(source: &Path, working: &Path, relative: &Path) {
    let target = working.join(relative);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::copy(source.join(relative), target).unwrap();
}

fn read_only(path: &Path) -> Connection {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

#[test]
#[ignore = "requires an offline v1 App, Project and Removal snapshot under SDABLE_V1_COPY_ROOT"]
fn reopen_each_registered_database_with_original_activation() {
    let source = PathBuf::from(std::env::var_os("SDABLE_V1_COPY_ROOT").unwrap());
    let temp = tempfile::tempdir().unwrap();
    let working = temp.path();
    let app_files = [
        "state/app.sqlite3",
        "state/migrations/application.json",
        "projects.json",
    ];
    for name in app_files.into_iter().chain(["project-removals.sqlite3"]) {
        copy_input(&source, working, Path::new(name));
    }
    let registry = configuration::read_value(
        &read_only(&database_path(&source)),
        &ProjectRegistry::storage_identity(),
    )
    .unwrap();
    let registry: ProjectRegistry = serde_json::from_value(registry.value).unwrap();
    assert!(!registry.projects().is_empty());
    for project in registry.projects() {
        let management = Path::new("projects").join(project.management_path.file_name().unwrap());
        let data = management.join("data");
        let mut original_receipts = Vec::new();
        for entry in fs::read_dir(source.join(&management)).unwrap() {
            let name = entry.unwrap().file_name();
            let filename = name.to_string_lossy();
            if filename.starts_with(".data-maintenance-") && filename.ends_with(".json") {
                let relative = management.join(name);
                copy_input(&source, working, &relative);
                original_receipts.push(relative);
            }
        }
        for file in ["project.sqlite3", "activation.json"] {
            copy_input(&source, working, &data.join(file));
        }
        for directory in ["resources", "action-journal"] {
            assert!(source.join(&data).join(directory).is_dir());
            fs::create_dir(working.join(&data).join(directory)).unwrap();
        }
        let mut local = project.clone();
        local.management_path = working.join(&management);
        local.source_path = working.to_owned();
        local.sdable_path = working.join(".sdable");
        let path = data.join("project.sqlite3");
        let before = read_only(&source.join(&path));
        let config = before.query_row("SELECT json_extract(record_json,'$.authorization') FROM orchestration_projects WHERE project_id=?1",
            [local.id.as_str()], |r| r.get::<_, Option<String>>(0)).optional().unwrap().flatten();
        let mut statement = before.prepare("SELECT id,change_id FROM orchestration_subscriptions WHERE project_id=?1 AND json_extract(record_json,'$.handedOver')=1").unwrap();
        let handed_over = statement
            .query_map([local.id.as_str()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        let active = before
            .prepare("SELECT id FROM orchestration_subscriptions WHERE project_id=?1 AND active=1 ORDER BY id")
            .unwrap()
            .query_map([local.id.as_str()], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        for _ in 0..2 {
            prepare_application(working, &mut |_| Ok(())).unwrap();
            let loaded = configuration::read_value(
                &read_only(&database_path(working)),
                &ProjectRegistry::storage_identity(),
            )
            .unwrap();
            assert_eq!(serde_json::to_value(&registry).unwrap(), loaded.value);
            crate::project_data::open(&local).unwrap();
            let mut repo =
                AuthorityRepository::open_project(&working.join(&path), &local.id).unwrap();
            let current = repo
                .orchestration_read()
                .orchestration_snapshot(&local.id)
                .unwrap();
            let expected = config
                .as_deref()
                .map(|json| serde_json::from_str(json).unwrap());
            assert_eq!(current.configuration.authorization, expected);
            let mut reopened_active: Vec<_> =
                current.subscriptions.iter().map(|s| s.id.clone()).collect();
            reopened_active.sort();
            assert_eq!(reopened_active, active);
            for (id, change) in &handed_over {
                let history = repo
                    .orchestration()
                    .orchestration_subscription_history(&local.id, &ChangeId::from(change.clone()))
                    .unwrap();
                assert!(
                    history
                        .iter()
                        .any(|item| item.id == *id && item.handed_over)
                );
                assert!(
                    !current
                        .subscriptions
                        .iter()
                        .any(|item| item.id == *id && item.current())
                );
            }
        }
        assert_eq!(
            fs::read(source.join(&data).join("activation.json")).unwrap(),
            fs::read(working.join(&data).join("activation.json")).unwrap()
        );
        for receipt in &original_receipts {
            assert_eq!(
                fs::read(source.join(receipt)).unwrap(),
                fs::read(working.join(receipt)).unwrap()
            );
        }
        println!(
            "Original Project maintenance receipts preserved: {}",
            original_receipts.len()
        );
        println!(
            "Project opened twice; recorded authorization: {}; active subscriptions checked: {}; handed-over subscriptions checked: {}",
            config.is_some(),
            active.len(),
            handed_over.len()
        );
    }
    for file in app_files {
        assert!(
            fs::read(source.join(file)).unwrap() == fs::read(working.join(file)).unwrap(),
            "{file} changed"
        );
    }
    let removal_path = Path::new("project-removals.sqlite3");
    let baseline = read_only(&source.join(removal_path));
    let mut receipts = baseline.prepare("SELECT project_id,request_id,receipt FROM project_removal_requests ORDER BY project_id, request_id").unwrap();
    let rows = receipts
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    for _ in 0..2 {
        let store = ProjectRemovalStore::open(&working.join(removal_path)).unwrap();
        let pending = store.pending_page(None, 100).unwrap();
        let expected_pending: i64 = baseline
            .query_row(
                "SELECT COUNT(*) FROM project_removal_requests WHERE phase!='completed'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            i64::try_from(pending.len()).unwrap(),
            expected_pending.min(100)
        );
        for (project, request, receipt) in &rows {
            let loaded = store
                .receipt(&sdable_core::ProjectId::from(project.clone()), request)
                .unwrap()
                .unwrap();
            assert_eq!(loaded, serde_json::from_str(receipt).unwrap());
        }
    }
    println!(
        "App receipt and barrier preserved; Removal opened twice, {} original removal receipts checked",
        rows.len()
    );
}
