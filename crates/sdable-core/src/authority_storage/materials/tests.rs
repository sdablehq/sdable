#![cfg(test)]
use super::*;
fn setup() -> (tempfile::TempDir, AuthorityRepository, ProjectId, String) {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("p".to_string());
    let repo =
        AuthorityRepository::create_project(&root.path().join("authority.sqlite3"), &project)
            .unwrap();
    let reference =
        crate::evidence::resources::retain(root.path(), "data:image/png;base64,AQID").unwrap();
    (root, repo, project, reference)
}
#[test]
fn another_change_pending_commit_protects_the_image() {
    let (_root, repo, project, reference) = setup();
    repo.db.execute("INSERT INTO work_pending_commits(id,change_id,action_id,session_id,record_json) VALUES ('pending','b',NULL,NULL,?1)",
        [serde_json::json!({"image":reference}).to_string()]).unwrap();
    assert!(
        repo.retained_image_references(&project, &ChangeId::from("a".to_string()))
            .unwrap()
            .contains(&reference)
    );
    assert!(
        !repo
            .retained_image_references(&project, &ChangeId::from("b".to_string()))
            .unwrap()
            .contains(&reference)
    );
}
#[test]
fn another_change_history_event_protects_the_image() {
    let (_root, repo, project, reference) = setup();
    repo.db
        .execute(
            "INSERT INTO change_history_streams VALUES ('b','p',1,1,1,0)",
            [],
        )
        .unwrap();
    repo.db.execute("INSERT INTO change_history_events VALUES ('event','b','p',1,'evidenceRecorded',1,'{}',NULL,1,?1)",
        [serde_json::json!({"image":reference}).to_string()]).unwrap();
    assert!(
        repo.retained_image_references(&project, &ChangeId::from("a".to_string()))
            .unwrap()
            .contains(&reference)
    );
    assert!(
        !repo
            .retained_image_references(&project, &ChangeId::from("b".to_string()))
            .unwrap()
            .contains(&reference)
    );
}

#[test]
fn work_reference_scan_keeps_the_sqlite_producer_in_authority_diagnostics() {
    let (_root, repo, project, _reference) = setup();
    repo.db.execute_batch("DROP TABLE work_actions").unwrap();
    let failure = repo
        .retained_image_references(&project, &ChangeId::from("a".to_string()))
        .unwrap_err();
    assert!(matches!(
        failure.root_failure(),
        AuthorityError::Persistence(_)
    ));
    let diagnostics = crate::error::ScopedError::from(failure).diagnostic_data();
    assert!(
        diagnostics["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source["message"]
                .as_str()
                .is_some_and(|message| message.contains("no such table: work_actions")))
    );
}
