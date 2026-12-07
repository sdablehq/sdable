#![cfg(test)]
use super::super::*;
use crate::authority::{ChangeId, CommandId, CreateChangeInput};
use crate::authority_storage::AuthorityRepository;
use crate::session::SessionStore;
use std::path::PathBuf;

struct Fixture {
    _directory: tempfile::TempDir,
    database: PathBuf,
    project: ProjectId,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("project.sqlite3");
        let project = ProjectId::from(format!("project:{name}"));
        SessionStore::create_project_database(&database, &project, &SessionStore::default())
            .unwrap();
        Self {
            _directory: directory,
            database,
            project,
        }
    }

    fn repository(&self) -> InitiativePlanRepository {
        InitiativePlanRepository::open(&self.database, &self.project).unwrap()
    }

    fn change(&self, command: &str) -> ChangeId {
        AuthorityRepository::open_project(&self.database, &self.project)
            .unwrap()
            .create_change(
                &self.project,
                CommandId::from(command.to_owned()),
                CreateChangeInput {
                    title: command.to_owned(),
                    description: format!("{command} intent"),
                    destination_ref: Some("refs/heads/main".into()),
                    ..Default::default()
                },
            )
            .unwrap()
            .id
    }

    fn draft(&self, first: &ChangeId, second: &ChangeId) -> (String, String) {
        let draft = self
            .repository()
            .create_draft(InitiativePlanCreate {
                request_id: "create",
                title: "Initiative",
                description: "Goal",
                target: &InitiativePlanTarget::Create,
                destination_ref: "refs/heads/main",
                base_commit: "commit:base",
                members: &[],
                source_session: None,
            })
            .unwrap();
        self.repository()
            .update_draft(InitiativePlanUpdate {
                request_id: "members",
                initiative_id: &draft.initiative_id,
                title: "Initiative",
                description: "Goal",
                members: &[
                    InitiativeMemberRequest {
                        member: InitiativeMemberInput::Change {
                            change_id: first.as_str().to_owned(),
                        },
                        depends_on: vec![],
                    },
                    InitiativeMemberRequest {
                        member: InitiativeMemberInput::Change {
                            change_id: second.as_str().to_owned(),
                        },
                        depends_on: vec![],
                    },
                ],
            })
            .unwrap();
        let initiative = draft.initiative_id.clone();
        (
            initiative,
            self.repository()
                .read_draft(&draft.initiative_id, None)
                .unwrap()
                .current
                .unwrap()
                .version_id,
        )
    }
}

fn member(key: &str, basis: &str, status: &str, reused: bool) -> InitiativeCheckMemberResult {
    InitiativeCheckMemberResult {
        member_key: key.to_owned(),
        basis_fingerprint: basis.to_owned(),
        status: status.to_owned(),
        reused,
        diagnostics: Vec::new(),
    }
}

#[test]
fn whole_graph_results_persist_and_reuse_matching_bases() {
    let fixture = Fixture::new("checks");
    let first = fixture.change("change-a");
    let second = fixture.change("change-b");
    let (initiative, version) = fixture.draft(&first, &second);
    let repository = fixture.repository();
    let recorded = repository
        .record_check(InitiativeCheckRecord {
            initiative_id: &initiative,
            version_id: &version,
            target_commit: "commit:base",
            destination_ref: "refs/heads/main",
            workflow: "sdable-schema-v1",
            fingerprint: "check:one",
            status: "passed",
            members: &[
                member(first.as_str(), "basis:a", "passed", false),
                member(second.as_str(), "basis:b", "passed", false),
            ],
            diagnostics: &[],
        })
        .unwrap();
    assert_eq!(recorded.status, "passed");
    assert_eq!(recorded.progress.total, 2);
    assert_eq!(recorded.progress.passed, 2);
    assert_eq!(recorded.progress.reused, 0);
    assert_eq!(
        repository
            .find_check(&initiative, "check:one")
            .unwrap()
            .unwrap(),
        recorded
    );
    let repeated = repository
        .record_check(InitiativeCheckRecord {
            initiative_id: &initiative,
            version_id: &version,
            target_commit: "commit:base",
            destination_ref: "refs/heads/main",
            workflow: "sdable-schema-v1",
            fingerprint: "check:one",
            status: "passed",
            members: &[member(first.as_str(), "basis:a", "passed", false)],
            diagnostics: &[],
        })
        .unwrap();
    assert_eq!(repeated.check_id, recorded.check_id);
    assert_eq!(repeated.members.len(), 2);
    let reused = repository
        .matching_member_basis(&initiative, "basis:a")
        .unwrap()
        .unwrap();
    assert_eq!(reused.status, "passed");

    let diagnostics = vec![serde_json::json!({
        "target": "domain/cap",
        "requirement": "Base promise",
    })];
    let conflicted = repository
        .record_check(InitiativeCheckRecord {
            initiative_id: &initiative,
            version_id: &version,
            target_commit: "commit:base",
            destination_ref: "refs/heads/main",
            workflow: "sdable-schema-v1",
            fingerprint: "check:two",
            status: "conflict",
            members: &[
                member(first.as_str(), "basis:a", "passed", true),
                member(second.as_str(), "basis:c", "conflict", false),
            ],
            diagnostics: &diagnostics,
        })
        .unwrap();
    assert_eq!(conflicted.status, "conflict");
    assert_eq!(conflicted.progress.reused, 1);
    assert_eq!(conflicted.progress.conflict, 1);
    assert_eq!(conflicted.diagnostics, diagnostics);
    assert_eq!(
        repository.latest_check(&initiative).unwrap().unwrap(),
        conflicted
    );
    assert_eq!(
        repository
            .find_check(&initiative, "check:one")
            .unwrap()
            .unwrap(),
        recorded
    );
}
