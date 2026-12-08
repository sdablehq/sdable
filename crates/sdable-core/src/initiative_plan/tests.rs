#![cfg(test)]
use super::*;
use crate::authority::{ChangeId, CommandId, CreateChangeInput};
use crate::authority_storage::AuthorityRepository;
use crate::session::{
    DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission, SessionStore,
};
use std::path::PathBuf;

struct Fixture {
    _directory: tempfile::TempDir,
    database: PathBuf,
    project: ProjectId,
    plans: DefinitionPlanRepository,
    repository: InitiativePlanRepository,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("project.sqlite3");
        let project = ProjectId::from(format!("project:{name}"));
        let sessions = SessionStore::default();
        SessionStore::create_project_database(&database, &project, &sessions).unwrap();
        let plans = DefinitionPlanRepository::open(&database, &project).unwrap();
        let repository = InitiativePlanRepository::open(&database, &project).unwrap();
        Self {
            _directory: directory,
            database,
            project,
            plans,
            repository,
        }
    }

    fn plan(&self, request: &str, title: &str) -> (String, String) {
        let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
            "version": 1,
            "locale": "en-US",
            "title": title,
            "description": format!("{title} intent"),
            "documents": {"proposal": "Proposal", "design": "Design", "tasks": "Tasks", "specs": []}
        }))
        .unwrap();
        let version = self
            .plans
            .publish_project_submission(
                ProjectPlanSubmission {
                    request_id: request,
                    target: None,
                    review: &review,
                    material_commit: "commit:fixture",
                    source_ref: "refs/heads/main",
                    source_session: None,
                    source_turn: None,
                },
                || Ok(()),
                |_, _| {},
            )
            .unwrap();
        (version.plan_id, version.version_id)
    }

    fn change(&self, command: &str, title: &str) -> ChangeId {
        let mut authority =
            AuthorityRepository::open_project(&self.database, &self.project).unwrap();
        authority
            .create_change(
                &self.project,
                CommandId::from(command.to_owned()),
                CreateChangeInput {
                    title: title.to_owned(),
                    description: format!("{title} intent"),
                    destination_ref: Some("refs/heads/main".into()),
                    ..Default::default()
                },
            )
            .unwrap()
            .id
    }

    fn create(
        &self,
        request: &str,
        title: &str,
        target: &InitiativePlanTarget,
        members: &[InitiativeMemberRequest],
    ) -> InitiativePlanDraft {
        self.repository
            .create_draft(InitiativePlanCreate {
                request_id: request,
                title,
                description: "Initiative goal",
                target,
                destination_ref: "refs/heads/main",
                base_commit: "commit:base",
                members,
                source_session: None,
            })
            .unwrap()
    }

    fn update(
        &self,
        request: &str,
        initiative: &str,
        members: &[InitiativeMemberRequest],
    ) -> InitiativePlanVersion {
        self.repository
            .update_draft(InitiativePlanUpdate {
                request_id: request,
                initiative_id: initiative,
                title: "Initiative goal",
                description: "Initiative goal description",
                members,
            })
            .unwrap()
    }
}

fn plan_member(plan: &(String, String), depends_on: &[&str]) -> InitiativeMemberRequest {
    InitiativeMemberRequest {
        member: InitiativeMemberInput::Plan {
            plan_id: plan.0.clone(),
            version_id: plan.1.clone(),
        },
        depends_on: depends_on.iter().map(|item| (*item).to_owned()).collect(),
    }
}

fn change_member(change: &ChangeId, depends_on: &[&str]) -> InitiativeMemberRequest {
    InitiativeMemberRequest {
        member: InitiativeMemberInput::Change {
            change_id: change.as_str().to_owned(),
        },
        depends_on: depends_on.iter().map(|item| (*item).to_owned()).collect(),
    }
}

fn key(member: &InitiativePlanMember) -> &str {
    member.member.key()
}

fn open_after_reopen(fixture: &Fixture) -> InitiativePlanRepository {
    InitiativePlanRepository::open(&fixture.database, &fixture.project).unwrap()
}

#[test]
fn empty_draft_reopens_with_its_target_and_fixed_base() {
    let fixture = Fixture::new("empty-draft");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    assert!(draft.initiative_id.starts_with("initiative:"));
    assert_eq!(draft.base_commit, "commit:base");
    assert_eq!(draft.destination_ref, "refs/heads/main");
    assert_eq!(draft.current.as_ref().unwrap().members.len(), 0);
    assert_eq!(draft.versions.len(), 1);

    let reopened = open_after_reopen(&fixture)
        .read_draft(&draft.initiative_id, None)
        .unwrap();
    assert_eq!(reopened.initiative_id, draft.initiative_id);
    assert_eq!(reopened.base_commit, "commit:base");
    assert_eq!(reopened.target, InitiativePlanTarget::Create);
    assert_eq!(
        reopened.current.as_ref().unwrap().version_id,
        draft.current.as_ref().unwrap().version_id
    );
}

#[test]
fn linking_plans_and_a_change_appends_readable_candidate_versions() {
    let fixture = Fixture::new("linking");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let plan_b = fixture.plan("plan-b", "Plan B");
    let change_c = fixture.change("change-c", "Change C");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);

    assert_eq!(draft.current.as_ref().unwrap().members.len(), 0);
    let v1 = fixture.update(
        "update-a",
        &draft.initiative_id,
        &[plan_member(&plan_a, &[])],
    );
    assert_eq!(v1.sequence, 2);
    let v2 = fixture.update(
        "update-b",
        &draft.initiative_id,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
        ],
    );
    assert_eq!(v2.sequence, 3);
    let v3 = fixture.update(
        "update-c",
        &draft.initiative_id,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
            change_member(&change_c, &[&plan_b.0]),
        ],
    );
    assert_eq!(v3.sequence, 4);
    let record = AuthorityRepository::open_project(&fixture.database, &fixture.project)
        .unwrap()
        .change(&fixture.project, &change_c)
        .unwrap();
    let change = v3
        .members
        .iter()
        .find(|member| member.member.key() == change_c.as_str())
        .unwrap();
    match &change.member {
        InitiativeMemberRef::Change {
            change_id,
            revision,
            definition_fingerprint,
            frozen_revision,
            frozen_fingerprint,
            definition_edit_revision,
        } => {
            assert_eq!(change_id, change_c.as_str());
            assert_eq!(*revision, record.revision);
            assert_eq!(definition_fingerprint, &record.definition_fingerprint);
            assert_eq!(
                *frozen_revision,
                record.frozen_definition.as_ref().map(|item| item.revision)
            );
            assert_eq!(
                frozen_fingerprint,
                &record
                    .frozen_definition
                    .as_ref()
                    .map(|item| item.semantic_fingerprint.clone())
            );
            assert_eq!(*definition_edit_revision, record.definition_edit_revision);
        }
        other => panic!("expected a Change member, found {other:?}"),
    }

    let reopened = open_after_reopen(&fixture)
        .read_draft(&draft.initiative_id, None)
        .unwrap();
    assert_eq!(reopened.versions.len(), 4);
    assert_eq!(reopened.current.as_ref().unwrap().members.len(), 3);
    assert_eq!(
        reopened
            .current
            .as_ref()
            .unwrap()
            .members
            .iter()
            .find(|member| member.member.key() == plan_b.0)
            .unwrap()
            .depends_on,
        vec![plan_a.0.clone()]
    );
}

#[test]
fn ancestors_are_ordered_reachable_and_include_each_exact_version() {
    let fixture = Fixture::new("ancestors");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let plan_b = fixture.plan("plan-b", "Plan B");
    let plan_d = fixture.plan("plan-d", "Unrelated Plan D");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    fixture.update(
        "members",
        &draft.initiative_id,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
            plan_member(&plan_d, &[]),
        ],
    );
    let ancestors = fixture
        .repository
        .read_predecessors(&draft.initiative_id, &[plan_b.0.clone()])
        .unwrap();
    assert_eq!(ancestors.base_commit, "commit:base");
    assert_eq!(ancestors.destination_ref, "refs/heads/main");
    let order = ancestors.members.iter().map(key).collect::<Vec<_>>();
    assert_eq!(order, vec![plan_a.0.as_str(), plan_b.0.as_str()]);
    assert!(ancestors.members[1].depends_on.contains(&plan_a.0));
    assert!(!order.contains(&plan_d.0.as_str()));
    for member in &ancestors.members {
        match &member.member {
            InitiativeMemberRef::Plan {
                plan_id,
                version_id,
            } => {
                let expected = if plan_id == &plan_a.0 {
                    &plan_a.1
                } else {
                    &plan_b.1
                };
                assert_eq!(version_id, expected);
            }
            other => panic!("expected a Plan member, found {other:?}"),
        }
    }
}

#[test]
fn predecessor_reading_is_bound_to_the_requested_candidate_version() {
    let fixture = Fixture::new("predecessor-version");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let plan_b = fixture.plan("plan-b", "Plan B");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    let first = fixture.update("first", &draft.initiative_id, &[plan_member(&plan_a, &[])]);
    fixture.update(
        "second",
        &draft.initiative_id,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
        ],
    );
    let exact = fixture
        .repository
        .read_predecessors_at(
            &draft.initiative_id,
            &first.version_id,
            std::slice::from_ref(&plan_a.0),
        )
        .unwrap();
    let order = exact.members.iter().map(key).collect::<Vec<_>>();
    assert_eq!(order, vec![plan_a.0.as_str()]);

    let latest = fixture
        .repository
        .read_predecessors(&draft.initiative_id, std::slice::from_ref(&plan_b.0))
        .unwrap();
    let order = latest.members.iter().map(key).collect::<Vec<_>>();
    assert_eq!(order, vec![plan_a.0.as_str(), plan_b.0.as_str()]);
    let missing = fixture
        .repository
        .read_predecessors_at(&draft.initiative_id, "initiative-plan-version:missing", &[])
        .unwrap_err();
    assert!(format!("{missing}").contains("version"));
}

#[test]
fn pending_can_be_rehearsed_from_its_direct_predecessors() {
    let fixture = Fixture::new("pending-c");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let plan_b = fixture.plan("plan-b", "Plan B");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    fixture.update(
        "members",
        &draft.initiative_id,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
        ],
    );
    let rehearsal = fixture
        .repository
        .read_predecessors(&draft.initiative_id, &[plan_b.0.clone()])
        .unwrap();
    let order = rehearsal.members.iter().map(key).collect::<Vec<_>>();
    assert_eq!(order, vec![plan_a.0.as_str(), plan_b.0.as_str()]);
    let stored = fixture
        .repository
        .read_draft(&draft.initiative_id, None)
        .unwrap();
    assert!(
        stored
            .current
            .unwrap()
            .members
            .iter()
            .all(|member| member.member.key() != "initiative:c")
    );
}

#[test]
fn invalid_relationships_are_rejected_and_the_original_graph_reads_back() {
    let fixture = Fixture::new("invalid");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let plan_b = fixture.plan("plan-b", "Plan B");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    fixture.update(
        "valid",
        &draft.initiative_id,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
        ],
    );

    let missing = fixture
        .repository
        .update_draft(InitiativePlanUpdate {
            request_id: "missing",
            initiative_id: &draft.initiative_id,
            title: "Goal",
            description: "Goal",
            members: &[plan_member(&plan_a, &["plan:missing"])],
        })
        .unwrap_err();
    assert!(format!("{missing}").contains("predecessor"));

    let cycle = fixture
        .repository
        .update_draft(InitiativePlanUpdate {
            request_id: "cycle",
            initiative_id: &draft.initiative_id,
            title: "Goal",
            description: "Goal",
            members: &[
                plan_member(&plan_a, &[&plan_b.0]),
                plan_member(&plan_b, &[&plan_a.0]),
            ],
        })
        .unwrap_err();
    assert!(format!("{cycle}").contains("cycle"));

    let cross = fixture
        .repository
        .update_draft(InitiativePlanUpdate {
            request_id: "cross",
            initiative_id: &draft.initiative_id,
            title: "Goal",
            description: "Goal",
            members: &[InitiativeMemberRequest {
                member: InitiativeMemberInput::Change {
                    change_id: "change:from-another-project".into(),
                },
                depends_on: vec![],
            }],
        })
        .unwrap_err();
    assert!(format!("{cross}").contains("unavailable"));

    let original = fixture
        .repository
        .read_draft(&draft.initiative_id, None)
        .unwrap();
    assert_eq!(original.versions.len(), 2);
    assert_eq!(original.current.unwrap().members.len(), 2);
}

#[test]
fn request_identity_replays_the_original_candidate_and_rejects_changed_content() {
    let fixture = Fixture::new("replay");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    let first = fixture.update("update", &draft.initiative_id, &[plan_member(&plan_a, &[])]);
    let replayed = fixture.update("update", &draft.initiative_id, &[plan_member(&plan_a, &[])]);
    assert_eq!(first.version_id, replayed.version_id);
    assert_eq!(
        fixture
            .repository
            .read_draft(&draft.initiative_id, None)
            .unwrap()
            .versions
            .len(),
        2
    );
    let mismatch = fixture
        .repository
        .update_draft(InitiativePlanUpdate {
            request_id: "update",
            initiative_id: &draft.initiative_id,
            title: "Different goal",
            description: "Goal",
            members: &[],
        })
        .unwrap_err();
    assert!(format!("{mismatch}").contains("different"));
}

#[test]
fn two_admitted_updates_append_adjacent_versions() {
    let fixture = Fixture::new("concurrent");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let plan_b = fixture.plan("plan-b", "Plan B");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    let first = fixture.update("first", &draft.initiative_id, &[plan_member(&plan_a, &[])]);
    let second = fixture.update(
        "second",
        &draft.initiative_id,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
        ],
    );
    assert_eq!(first.sequence + 1, second.sequence);
    let versions = fixture
        .repository
        .read_draft(&draft.initiative_id, None)
        .unwrap()
        .versions;
    assert_eq!(versions.len(), 3);
    assert_eq!(versions[1].version_id, first.version_id);
    assert_eq!(versions[2].version_id, second.version_id);
}

#[test]
fn same_session_drafts_stay_independent_through_replay_abandon_and_confirmation() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("session.sqlite3");
    let project = ProjectId::from("project:multi-draft-session".to_owned());
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_global_session(
            &project,
            crate::session::SessionSpace::Changes,
            "codex".into(),
            "one".into(),
        )
        .unwrap();
    SessionStore::create_project_database(&database, &project, &sessions).unwrap();
    let change = |command: &str, title: &str| {
        AuthorityRepository::open_project(&database, &project)
            .unwrap()
            .create_change(
                &project,
                CommandId::from(command.to_owned()),
                CreateChangeInput {
                    title: title.to_owned(),
                    description: format!("{title} intent"),
                    destination_ref: Some("refs/heads/main".into()),
                    ..Default::default()
                },
            )
            .unwrap()
            .id
    };
    let member_a = change("change-a", "Change A");
    let member_b = change("change-b", "Change B");
    let member_c = change("change-c", "Change C");
    let create = |request: &str, title: &str| {
        InitiativePlanRepository::open(&database, &project)
            .unwrap()
            .create_draft(InitiativePlanCreate {
                request_id: request,
                title,
                description: "Initiative goal",
                target: &InitiativePlanTarget::Create,
                destination_ref: "refs/heads/main",
                base_commit: "commit:base",
                members: &[],
                source_session: Some(session.id.as_str()),
            })
            .unwrap()
    };
    let draft_a = create("create-a", "Goal A");
    let draft_b = create("create-b", "Goal B");
    assert_ne!(draft_a.initiative_id, draft_b.initiative_id);

    let repository = InitiativePlanRepository::open(&database, &project).unwrap();
    let update = |request: &str, initiative: &str, members: &[InitiativeMemberRequest]| {
        repository
            .update_draft(InitiativePlanUpdate {
                request_id: request,
                initiative_id: initiative,
                title: "Initiative goal",
                description: "Initiative goal description",
                members,
            })
            .unwrap()
    };
    let version_a = update(
        "update-a",
        &draft_a.initiative_id,
        &[change_member(&member_a, &[])],
    );
    let version_b = update(
        "update-b",
        &draft_b.initiative_id,
        &[change_member(&member_b, &[])],
    );

    let reopened = InitiativePlanRepository::open(&database, &project).unwrap();
    let read_a = reopened.read_draft(&draft_a.initiative_id, None).unwrap();
    let read_b = reopened.read_draft(&draft_b.initiative_id, None).unwrap();
    assert_eq!(
        read_a.current.as_ref().unwrap().version_id,
        version_a.version_id
    );
    assert_eq!(
        read_b.current.as_ref().unwrap().version_id,
        version_b.version_id
    );
    assert_eq!(
        read_a
            .current
            .as_ref()
            .unwrap()
            .members
            .iter()
            .map(key)
            .collect::<Vec<_>>(),
        vec![member_a.as_str()]
    );
    assert_eq!(
        read_b
            .current
            .as_ref()
            .unwrap()
            .members
            .iter()
            .map(key)
            .collect::<Vec<_>>(),
        vec![member_b.as_str()]
    );

    let replayed_b = reopened
        .create_draft(InitiativePlanCreate {
            request_id: "create-b",
            title: "Goal B",
            description: "Initiative goal",
            target: &InitiativePlanTarget::Create,
            destination_ref: "refs/heads/main",
            base_commit: "commit:base",
            members: &[],
            source_session: Some(session.id.as_str()),
        })
        .unwrap();
    assert_eq!(replayed_b.initiative_id, draft_b.initiative_id);
    assert_eq!(
        replayed_b.current.as_ref().unwrap().version_id,
        draft_b.current.as_ref().unwrap().version_id
    );
    assert_eq!(reopened.list_drafts().unwrap().len(), 2);

    reopened.abandon_draft(&draft_a.initiative_id).unwrap();
    reopened.abandon_draft(&draft_a.initiative_id).unwrap();
    let active = reopened.list_drafts().unwrap();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].initiative_id, draft_b.initiative_id);
    let session_versions = reopened
        .session_draft_versions(session.id.as_str())
        .unwrap();
    assert_eq!(session_versions.len(), 1);
    assert_eq!(session_versions[0].initiative_id, draft_b.initiative_id);

    let expanded_b = reopened
        .update_draft(InitiativePlanUpdate {
            request_id: "update-b-more",
            initiative_id: &draft_b.initiative_id,
            title: "Initiative goal",
            description: "Initiative goal description",
            members: &[change_member(&member_b, &[]), change_member(&member_c, &[])],
        })
        .unwrap();
    let seen = reopened
        .read_draft(&draft_b.initiative_id, Some(&expanded_b.version_id))
        .unwrap()
        .current
        .unwrap();
    let (target, candidate) = reopened
        .current_confirmation_candidate(&draft_b.initiative_id, &seen.version_id, &seen.fingerprint)
        .unwrap();
    assert_eq!(target, InitiativePlanTarget::Create);
    assert_eq!(candidate.version_id, seen.version_id);
    let resolved = [
        InitiativeConfirmationMember {
            member_key: member_b.as_str().to_owned(),
            change_id: member_b.as_str().to_owned(),
        },
        InitiativeConfirmationMember {
            member_key: member_c.as_str().to_owned(),
            change_id: member_c.as_str().to_owned(),
        },
    ];
    let confirmed = reopened
        .confirm_initiative(InitiativeConfirmation {
            command_id: "confirm-b",
            initiative_plan_id: &draft_b.initiative_id,
            version_id: &seen.version_id,
            fingerprint: &seen.fingerprint,
            resolved: &resolved,
            skipped: &[],
        })
        .unwrap();
    assert_eq!(confirmed.initiative_id, draft_b.initiative_id);
    assert_eq!(confirmed.source.initiative_plan_id, draft_b.initiative_id);
    assert_eq!(confirmed.source.version_id, seen.version_id);
    let confirmed_members = confirmed
        .members
        .iter()
        .map(|member| member.change_id.as_str())
        .collect::<Vec<_>>();
    assert!(confirmed_members.contains(&member_b.as_str()));
    assert!(confirmed_members.contains(&member_c.as_str()));
    assert!(!confirmed_members.contains(&member_a.as_str()));
}

#[test]
fn session_materials_reopen_the_current_candidate_and_its_members() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("materials.sqlite3");
    let project = ProjectId::from("project:initiative-materials".to_owned());
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_global_session(
            &project,
            crate::session::SessionSpace::Changes,
            "codex".into(),
            "one".into(),
        )
        .unwrap();
    SessionStore::create_project_database(&database, &project, &sessions).unwrap();
    let plans = DefinitionPlanRepository::open(&database, &project).unwrap();
    let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
        "version": 1,
        "locale": "zh-CN",
        "title": "成员方案",
        "description": "成员方案目标",
        "documents": {"proposal": "P", "design": "D", "tasks": "T", "specs": []}
    }))
    .unwrap();
    let plan = plans
        .publish_project_submission(
            ProjectPlanSubmission {
                request_id: "materials-plan",
                target: None,
                review: &review,
                material_commit: "commit:fixture",
                source_ref: "refs/heads/main",
                source_session: Some(session.id.as_str()),
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    let repository = InitiativePlanRepository::open(&database, &project).unwrap();
    let draft = repository
        .create_draft(InitiativePlanCreate {
            request_id: "materials-draft",
            title: "专项目标",
            description: "专项说明",
            target: &InitiativePlanTarget::Create,
            destination_ref: "refs/heads/main",
            base_commit: "commit:base",
            members: &[InitiativeMemberRequest {
                member: InitiativeMemberInput::Plan {
                    plan_id: plan.plan_id.clone(),
                    version_id: plan.version_id.clone(),
                },
                depends_on: vec![],
            }],
            source_session: Some(session.id.as_str()),
        })
        .unwrap();
    drop(repository);
    let repository = InitiativePlanRepository::open(&database, &project).unwrap();
    let recovered = repository
        .session_draft_versions(session.id.as_str())
        .unwrap();
    assert_eq!(recovered, vec![draft.current.clone().unwrap()]);
    assert!(
        repository
            .session_draft_versions("unrelated-session")
            .unwrap()
            .is_empty()
    );
    let materials = repository.session_materials(session.id.as_str()).unwrap();
    assert_eq!(materials.proposals.len(), 1);
    let proposal = &materials.proposals[0];
    assert_eq!(proposal.initiative_id, draft.initiative_id);
    assert_eq!(proposal.versions.len(), 1);
    let version = &proposal.versions[0];
    assert_eq!(version.title, "专项目标");
    assert_eq!(version.members.len(), 1);
    assert_eq!(version.members[0].title.as_deref(), Some("成员方案"));
    assert_eq!(
        version.members[0].description.as_deref(),
        Some("成员方案目标")
    );
    assert!(materials.initiatives.is_empty());
}

#[test]
fn duplicate_members_and_missing_plan_versions_are_rejected() {
    let fixture = Fixture::new("duplicate");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    let duplicate = fixture
        .repository
        .update_draft(InitiativePlanUpdate {
            request_id: "duplicate",
            initiative_id: &draft.initiative_id,
            title: "Goal",
            description: "Goal",
            members: &[plan_member(&plan_a, &[]), plan_member(&plan_a, &[])],
        })
        .unwrap_err();
    assert!(format!("{duplicate}").contains("only once"));
    let missing_plan = fixture
        .repository
        .update_draft(InitiativePlanUpdate {
            request_id: "missing-plan",
            initiative_id: &draft.initiative_id,
            title: "Goal",
            description: "Goal",
            members: &[InitiativeMemberRequest {
                member: InitiativeMemberInput::Plan {
                    plan_id: plan_a.0.clone(),
                    version_id: "project-plan-version:missing".into(),
                },
                depends_on: vec![],
            }],
        })
        .unwrap_err();
    assert!(format!("{missing_plan}").contains("unavailable"));
}

#[test]
fn historical_candidate_versions_read_by_identity() {
    let fixture = Fixture::new("history");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let plan_b = fixture.plan("plan-b", "Plan B");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    let first = fixture.update("first", &draft.initiative_id, &[plan_member(&plan_a, &[])]);
    fixture.update(
        "second",
        &draft.initiative_id,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
        ],
    );
    let history = open_after_reopen(&fixture)
        .read_draft(&draft.initiative_id, Some(&first.version_id))
        .unwrap();
    assert_eq!(history.versions.len(), 3);
    let current = history.current.unwrap();
    assert_eq!(current.version_id, first.version_id);
    assert_eq!(current.members.len(), 1);
    assert_eq!(current.members[0].member.key(), plan_a.0);
}

#[test]
fn an_incomplete_current_database_is_rejected() {
    let fixture = Fixture::new("baseline");
    drop(fixture.repository);
    let database =
        crate::project_storage::ProjectDatabase::open(&fixture.database, &fixture.project).unwrap();
    database
        .execute_batch(
            "DROP TABLE initiative_plan_members;
             DROP TABLE initiative_plan_receipts;
             DROP TABLE initiative_plan_session_links;
             DROP TABLE initiative_plan_versions;
             DROP TABLE initiative_plan_drafts;",
        )
        .unwrap();
    database.close().unwrap();
    assert!(
        crate::project_storage::ProjectDatabase::open(&fixture.database, &fixture.project).is_err()
    );
}

#[test]
fn concurrent_updates_commit_distinct_adjacent_versions() {
    let fixture = Fixture::new("concurrent-thread");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let plan_b = fixture.plan("plan-b", "Plan B");
    let draft = fixture.create("create", "Goal", &InitiativePlanTarget::Create, &[]);
    let database = fixture.database.clone();
    let project = fixture.project.clone();
    let initiative = draft.initiative_id.clone();
    let first_member = plan_member(&plan_a, &[]);
    let second_members = vec![
        plan_member(&plan_a, &[]),
        plan_member(&plan_b, &[&plan_a.0]),
    ];
    let run = |request: &'static str, members: Vec<InitiativeMemberRequest>| {
        let database = database.clone();
        let project = project.clone();
        let initiative = initiative.clone();
        std::thread::spawn(move || {
            InitiativePlanRepository::open(&database, &project)
                .unwrap()
                .update_draft(InitiativePlanUpdate {
                    request_id: request,
                    initiative_id: &initiative,
                    title: "Goal",
                    description: "Goal",
                    members: &members,
                })
                .unwrap()
        })
    };
    let first = run("thread-a", vec![first_member]);
    let second = run("thread-b", second_members);
    let first = first.join().unwrap();
    let second = second.join().unwrap();
    let mut sequences = [first.sequence, second.sequence];
    sequences.sort_unstable();
    assert_eq!(sequences, [2, 3]);
    assert_ne!(first.version_id, second.version_id);
    assert_eq!(
        fixture
            .repository
            .read_draft(&draft.initiative_id, None)
            .unwrap()
            .versions
            .len(),
        3
    );
}

#[test]
fn host_json_shapes_are_stable() {
    let target: InitiativePlanTarget =
        serde_json::from_str(r#"{"kind":"revise","initiativeId":"initiative:x"}"#).unwrap();
    assert_eq!(
        target,
        InitiativePlanTarget::Revise {
            initiative_id: "initiative:x".into()
        }
    );
    assert_eq!(
        serde_json::to_value(InitiativePlanTarget::Create).unwrap(),
        serde_json::json!({"kind": "create"})
    );
    let request: InitiativeMemberRequest = serde_json::from_str(
        r#"{"member":{"kind":"change","changeId":"change:c"},"dependsOn":["plan:p"]}"#,
    )
    .unwrap();
    assert_eq!(
        request.member,
        InitiativeMemberInput::Change {
            change_id: "change:c".into()
        }
    );
    assert_eq!(request.depends_on, vec!["plan:p".to_owned()]);
    let json = serde_json::to_value(&request).unwrap();
    assert_eq!(json["dependsOn"][0], "plan:p");
    assert!(
        serde_json::from_str::<InitiativeMemberRequest>(
            r#"{"member":{"kind":"change","changeId":"change:c"},"depends_on":[]}"#
        )
        .is_err()
    );
}
