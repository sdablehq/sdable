#![cfg(test)]
use super::super::*;
use crate::authority::{AttemptId, ChangeId, CommandId, CreateChangeInput, Stage};
use crate::authority_storage::AuthorityRepository;
use crate::session::{
    DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission, SessionStore,
};
use std::path::{Path, PathBuf};

#[path = "confirmation_tests.rs"]
mod confirmation_tests;
#[path = "delete_tests.rs"]
mod delete_tests;

#[path = "readiness_tests.rs"]
mod readiness_tests;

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

    fn plan(&self, request: &str, title: &str) -> (String, String) {
        let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
            "version": 1,
            "locale": "en-US",
            "title": title,
            "description": format!("{title} intent"),
            "documents": {"proposal": "Proposal", "design": "Design", "tasks": "Tasks", "specs": []}
        }))
        .unwrap();
        let version = DefinitionPlanRepository::open(&self.database, &self.project)
            .unwrap()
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
        AuthorityRepository::open_project(&self.database, &self.project)
            .unwrap()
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

    fn record(&self, change: &ChangeId) -> crate::authority::ChangeRecord {
        AuthorityRepository::open_project(&self.database, &self.project)
            .unwrap()
            .change(&self.project, change)
            .unwrap()
    }

    fn start(&self, change: &ChangeId) {
        let record = self.record(change);
        let mut authority =
            AuthorityRepository::open_project(&self.database, &self.project).unwrap();
        let command = CommandId::from(format!("run:{}", change.as_str()));
        authority
            .update_change(&self.project, change, &[command.clone()], &[], |store| {
                store
                    .begin_running_with_basis(
                        &self.project,
                        change,
                        command.clone(),
                        record.revision,
                        AttemptId::from("attempt:fixture".to_owned()),
                        record.workspace.id.clone().unwrap(),
                        "refs/heads/main".into(),
                        "head".into(),
                        "fingerprint".into(),
                        vec![],
                    )
                    .map_err(crate::error::ErrorInput::from)
            })
            .unwrap();
    }

    fn create(
        &self,
        request: &str,
        target: &InitiativePlanTarget,
        members: &[InitiativeMemberRequest],
    ) -> InitiativePlanDraft {
        self.repository()
            .create_draft(InitiativePlanCreate {
                request_id: request,
                title: "Initiative goal",
                description: "Initiative goal description",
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
        self.repository()
            .update_draft(InitiativePlanUpdate {
                request_id: request,
                initiative_id: initiative,
                title: "Initiative goal",
                description: "Initiative goal description",
                members,
            })
            .unwrap()
    }

    fn confirmed(&self, request: &str) -> Initiative {
        let draft = self.create(request, &InitiativePlanTarget::Create, &[]);
        self.confirm(&format!("{request}-confirm"), &draft, &[])
    }

    fn confirm(
        &self,
        command: &str,
        draft: &InitiativePlanDraft,
        resolved: &[(String, String)],
    ) -> Initiative {
        let version = draft.current.as_ref().unwrap();
        self.repository()
            .confirm_initiative(InitiativeConfirmation {
                command_id: command,
                initiative_plan_id: &draft.initiative_id,
                version_id: &version.version_id,
                fingerprint: &version.fingerprint,
                resolved: &resolved
                    .iter()
                    .map(|(member_key, change_id)| InitiativeConfirmationMember {
                        member_key: member_key.clone(),
                        change_id: change_id.clone(),
                    })
                    .collect::<Vec<_>>(),
                skipped: &[],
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

fn accepted(change_id: &str, depends_on: &[&str]) -> InitiativeMember {
    InitiativeMember {
        change_id: change_id.to_owned(),
        depends_on: depends_on.iter().map(|item| (*item).to_owned()).collect(),
    }
}

#[test]
fn plan_confirmation_can_navigate_to_its_pending_or_accepted_initiative() {
    let fixture = Fixture::new("navigation");
    let plan = fixture.plan("plan-a", "Plan A");
    let draft = fixture.create(
        "create",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan, &[])],
    );
    let pending = fixture
        .repository()
        .membership_for_plan(&plan.0)
        .unwrap()
        .unwrap();
    assert_eq!(pending.kind, "draft");
    assert_eq!(pending.initiative_id, draft.initiative_id);
    assert_eq!(
        pending.version_id.as_deref(),
        Some(draft.current.as_ref().unwrap().version_id.as_str())
    );

    fixture
        .repository()
        .abandon_draft(&draft.initiative_id)
        .unwrap();
    assert!(
        fixture
            .repository()
            .membership_for_plan(&plan.0)
            .unwrap()
            .is_none()
    );

    let group = fixture.create(
        "group",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan, &[])],
    );
    let version = group.current.clone().unwrap();
    let change = fixture.change("change-a", "Change A");
    fixture
        .repository()
        .confirm_initiative(InitiativeConfirmation {
            command_id: "confirm-navigation",
            initiative_plan_id: &group.initiative_id,
            version_id: &version.version_id,
            fingerprint: &version.fingerprint,
            resolved: &[InitiativeConfirmationMember {
                member_key: plan.0.clone(),
                change_id: change.as_str().to_owned(),
            }],
            skipped: &[],
        })
        .unwrap();
    let accepted = fixture
        .repository()
        .membership_for_plan(&plan.0)
        .unwrap()
        .unwrap();
    assert_eq!(accepted.kind, "initiative");
    assert_eq!(accepted.initiative_id, group.initiative_id);
    assert!(accepted.version_id.is_some());
    assert_eq!(accepted.initiative_plan_id, group.initiative_id);
    assert_eq!(accepted.initiative_plan_version_id, version.version_id);

    let unrelated = fixture.plan("plan-other", "Plan Other");
    assert!(
        fixture
            .repository()
            .membership_for_plan(&unrelated.0)
            .unwrap()
            .is_none()
    );
}

#[test]
fn abandoned_plan_members_leave_the_confirmed_graph() {
    let fixture = Fixture::new("skipped");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let plan_b = fixture.plan("plan-b", "Plan B");
    let change = fixture.change("change-a", "Change A");
    let draft = fixture.create(
        "create",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan_a, &[]), plan_member(&plan_b, &[])],
    );
    let version = draft.current.clone().unwrap();
    let resolved = vec![(plan_a.0.clone(), change.as_str().to_owned())];
    let initiative = fixture
        .repository()
        .confirm_initiative(InitiativeConfirmation {
            command_id: "confirm-skipped",
            initiative_plan_id: &draft.initiative_id,
            version_id: &version.version_id,
            fingerprint: &version.fingerprint,
            resolved: &resolved
                .iter()
                .map(|(member_key, change_id)| InitiativeConfirmationMember {
                    member_key: member_key.clone(),
                    change_id: change_id.clone(),
                })
                .collect::<Vec<_>>(),
            skipped: std::slice::from_ref(&plan_b.0),
        })
        .unwrap();
    assert_eq!(initiative.members, vec![accepted(change.as_str(), &[])]);
    assert_eq!(initiative.mappings.len(), 1);
    assert_eq!(
        fixture
            .repository()
            .initiative_for_change(change.as_str())
            .unwrap(),
        Some(initiative.initiative_id.clone())
    );

    let second = fixture.create(
        "other",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan_a, &[])],
    );
    let second_version = second.current.clone().unwrap();
    let unknown = fixture
        .repository()
        .confirm_initiative(InitiativeConfirmation {
            command_id: "confirm-unknown-skip",
            initiative_plan_id: &second.initiative_id,
            version_id: &second_version.version_id,
            fingerprint: &second_version.fingerprint,
            resolved: &[],
            skipped: &["plan:missing".to_owned()],
        })
        .unwrap_err();
    assert!(format!("{unknown}").contains("not in the candidate"));
}

#[test]
fn individually_confirmed_plan_members_block_group_confirmation() {
    let fixture = Fixture::new("individual-conflict");
    let plan = fixture.plan("plan-a", "Plan A");
    use crate::session::ProjectPlanConfirmationRoute;
    let repository = fixture.repository();
    let plans = DefinitionPlanRepository::open(&fixture.database, &fixture.project).unwrap();
    let plan_version = plans.project_plan_version(&plan.1).unwrap().unwrap();
    let admit = |command| {
        plans
            .admit_project_plan_confirmation(&plan.0, &plan.1, &plan_version.fingerprint, command)
            .unwrap()
    };
    let member = plan_member(&plan, &[]);
    let pending = fixture.create(
        "pending",
        &InitiativePlanTarget::Create,
        std::slice::from_ref(&member),
    );
    let ProjectPlanConfirmationRoute::Initiative(link) = plans
        .project_plan_confirmation_route(&plan.0, &plan.1, &plan_version.fingerprint)
        .unwrap()
    else {
        panic!("expected pending initiative from the qualification read");
    };
    assert_eq!(link.initiative_id, pending.initiative_id);
    assert_eq!(link.kind, "draft");
    let ProjectPlanConfirmationRoute::Initiative(redirect) = admit("blocked") else {
        panic!("expected pending initiative from the write boundary");
    };
    assert_eq!(redirect, link);
    assert!(
        plans
            .project_plan_confirmation("blocked")
            .unwrap()
            .is_none()
    );
    repository.abandon_draft(&pending.initiative_id).unwrap();

    let individual = || {
        let ProjectPlanConfirmationRoute::Individual(save) = admit("individual") else {
            panic!("expected individual confirmation admission");
        };
        save
    };
    assert!(individual().change_id.is_none());
    let draft = fixture.create("create", &InitiativePlanTarget::Create, &[member]);
    let version = draft.current.as_ref().unwrap();
    let grouped = fixture.change("change-grouped", "Grouped");
    let error = fixture
        .repository()
        .confirm_initiative(InitiativeConfirmation {
            command_id: "group-confirm",
            initiative_plan_id: &draft.initiative_id,
            version_id: &version.version_id,
            fingerprint: &version.fingerprint,
            resolved: &[InitiativeConfirmationMember {
                member_key: plan.0.clone(),
                change_id: grouped.as_str().to_owned(),
            }],
            skipped: &[],
        })
        .unwrap_err();
    assert!(format!("{error}").contains("already admitted for individual confirmation"));
    assert!(
        fixture
            .repository()
            .read_initiative(&draft.initiative_id)
            .is_err()
    );
    assert!(individual().change_id.is_none());
    let bound = fixture.change("change-individual", "Individual");
    plans
        .bind_project_plan_confirmation_target("individual", &bound)
        .unwrap();
    assert_eq!(individual().change_id, Some(bound));
}

#[test]
fn schema_records_initiative_entities_and_the_unique_member_constraint() {
    let fixture = Fixture::new("schema");
    let database = crate::project_storage::ProjectDatabase::open(
        Path::new(&fixture.database),
        &fixture.project,
    )
    .unwrap();
    for table in [
        "initiative_plan_drafts",
        "initiative_plan_versions",
        "initiative_plan_members",
        "initiative_plan_member_bases",
        "initiative_plan_receipts",
        "initiative_plan_session_links",
        "initiatives",
        "initiative_members",
        "initiative_membership",
        "initiative_versions",
        "initiative_member_mappings",
        "initiative_command_receipts",
        "initiative_checks",
        "initiative_check_members",
    ] {
        let exists: bool = database
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        assert!(exists, "missing table {table}");
    }
    let plan = fixture.plan("plan", "Plan");
    let draft = fixture.create("create", &InitiativePlanTarget::Create, &[]);
    let version = fixture.update("members", &draft.initiative_id, &[plan_member(&plan, &[])]);
    let duplicate = database.execute(
        "INSERT INTO initiative_plan_members
            (version_id,member_key,member_kind,plan_id,plan_version_id,depends_json)
         VALUES(?1,?2,'plan',?3,?4,'[]')",
        (&version.version_id, &plan.0, &plan.0, &plan.1),
    );
    assert!(duplicate.is_err());
}

#[test]
fn an_active_change_belongs_to_only_one_initiative() {
    let fixture = Fixture::new("membership");
    let change = fixture.change("change-x", "Change X");
    let first = fixture.confirmed("first");
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "first-graph",
            initiative_id: &first.initiative_id,
            title: "First",
            description: "First",
            members: &[accepted(change.as_str(), &[])],
        })
        .unwrap();
    let second = fixture.confirmed("second");
    let conflict = fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "second-graph",
            initiative_id: &second.initiative_id,
            title: "Second",
            description: "Second",
            members: &[accepted(change.as_str(), &[])],
        })
        .unwrap_err();
    let message = format!("{conflict}");
    assert!(message.contains("already belongs"), "{message}");
    assert!(message.contains(&first.initiative_id), "{message}");

    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "first-release",
            initiative_id: &first.initiative_id,
            title: "First",
            description: "First",
            members: &[],
        })
        .unwrap();
    assert_eq!(
        fixture
            .repository()
            .initiative_for_change(change.as_str())
            .unwrap(),
        None
    );
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "second-admit",
            initiative_id: &second.initiative_id,
            title: "Second",
            description: "Second",
            members: &[accepted(change.as_str(), &[])],
        })
        .unwrap();
    assert_eq!(
        fixture
            .repository()
            .initiative_for_change(change.as_str())
            .unwrap(),
        Some(second.initiative_id)
    );
}

#[test]
fn concurrent_admission_admits_one_initiative_and_reports_the_existing_one() {
    let fixture = Fixture::new("membership-race");
    let change = fixture.change("change-x", "Change X");
    let first = fixture.confirmed("first");
    let second = fixture.confirmed("second");
    let database = fixture.database.clone();
    let project = fixture.project.clone();
    let run = |command: &'static str, initiative: String, other: String| {
        let database = database.clone();
        let project = project.clone();
        let change = change.as_str().to_owned();
        std::thread::spawn(move || {
            InitiativePlanRepository::open(&database, &project)
                .unwrap()
                .update_initiative(InitiativeUpdate {
                    basis: None,
                    command_id: command,
                    initiative_id: &initiative,
                    title: "Goal",
                    description: "Goal",
                    members: &[accepted(&change, &[])],
                })
                .map(|_| other)
        })
    };
    let left = run(
        "left",
        first.initiative_id.clone(),
        second.initiative_id.clone(),
    );
    let right = run(
        "right",
        second.initiative_id.clone(),
        first.initiative_id.clone(),
    );
    let left = left.join().unwrap();
    let right = right.join().unwrap();
    let successes = [left.is_ok(), right.is_ok()]
        .into_iter()
        .filter(|ok| *ok)
        .count();
    assert_eq!(successes, 1);
    let failure = left.err().or_else(|| right.err()).unwrap();
    let message = format!("{failure}");
    assert!(message.contains("already belongs"), "{message}");
    let owner = fixture
        .repository()
        .initiative_for_change(change.as_str())
        .unwrap()
        .unwrap();
    assert!(owner == first.initiative_id || owner == second.initiative_id);
}

#[test]
fn graph_edits_validate_endpoints_and_only_change_the_relation() {
    let fixture = Fixture::new("graph");
    let change_x = fixture.change("change-x", "Change X");
    let change_y = fixture.change("change-y", "Change Y");
    let initiative = fixture.confirmed("create");
    let initiative = fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "graph",
            initiative_id: &initiative.initiative_id,
            title: "Renamed",
            description: "Goal",
            members: &[
                accepted(change_x.as_str(), &[]),
                accepted(change_y.as_str(), &[change_x.as_str()]),
            ],
        })
        .unwrap();
    assert_eq!(initiative.title, "Renamed");
    assert_eq!(initiative.members.len(), 2);

    let missing = fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "missing",
            initiative_id: &initiative.initiative_id,
            title: "Renamed",
            description: "Goal",
            members: &[accepted(change_x.as_str(), &["change:missing"])],
        })
        .unwrap_err();
    assert!(format!("{missing}").contains("predecessor"));

    let cycle = fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "cycle",
            initiative_id: &initiative.initiative_id,
            title: "Renamed",
            description: "Goal",
            members: &[
                accepted(change_x.as_str(), &[change_y.as_str()]),
                accepted(change_y.as_str(), &[change_x.as_str()]),
            ],
        })
        .unwrap_err();
    assert!(format!("{cycle}").contains("cycle"));

    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "remove-y",
            initiative_id: &initiative.initiative_id,
            title: "Renamed",
            description: "Goal",
            members: &[accepted(change_x.as_str(), &[])],
        })
        .unwrap();
    let stored = fixture
        .repository()
        .read_initiative(&initiative.initiative_id)
        .unwrap();
    assert_eq!(stored.members, vec![accepted(change_x.as_str(), &[])]);
    assert_eq!(
        fixture
            .repository()
            .initiative_for_change(change_y.as_str())
            .unwrap(),
        None
    );
    assert_eq!(fixture.record(&change_y).stage, Stage::Draft);
}

#[test]
fn abandoning_without_cleanup_keeps_the_graph_and_releases_ownership() {
    let fixture = Fixture::new("abandon");
    let change = fixture.change("change-x", "Change X");
    let initiative = fixture.confirmed("create");
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "graph",
            initiative_id: &initiative.initiative_id,
            title: "Goal",
            description: "Goal",
            members: &[accepted(change.as_str(), &[])],
        })
        .unwrap();
    let result = fixture
        .repository()
        .abandon_initiative(InitiativeAbandonment {
            command_id: "abandon",
            initiative_id: &initiative.initiative_id,
            cleanup: None,
        })
        .unwrap();
    assert_eq!(result.status, InitiativeStatus::Abandoned);
    assert!(!result.cleanup_requested);
    assert!(result.cleanup.is_empty());
    let stored = fixture
        .repository()
        .read_initiative(&initiative.initiative_id)
        .unwrap();
    assert_eq!(stored.status, InitiativeStatus::Abandoned);
    assert_eq!(stored.members, vec![accepted(change.as_str(), &[])]);
    assert_eq!(
        fixture
            .repository()
            .initiative_for_change(change.as_str())
            .unwrap(),
        None
    );
    assert_eq!(fixture.record(&change).stage, Stage::Draft);
    let terminal = fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "late",
            initiative_id: &initiative.initiative_id,
            title: "Goal",
            description: "Goal",
            members: &[],
        })
        .unwrap_err();
    assert!(format!("{terminal}").contains("no longer active"));
}

#[test]
fn unavailable_cleanup_targets_are_retained_with_a_reason() {
    let fixture = Fixture::new("cleanup-missing");
    let initiative = fixture.confirmed("create");
    let cleanup = vec!["change:missing".to_owned()];
    let result = fixture
        .repository()
        .abandon_initiative(InitiativeAbandonment {
            command_id: "abandon",
            initiative_id: &initiative.initiative_id,
            cleanup: Some(&cleanup),
        })
        .unwrap();
    assert_eq!(result.status, InitiativeStatus::Abandoned);
    assert_eq!(result.cleanup.len(), 1);
    assert_eq!(result.cleanup[0].status, "retained");
    assert!(
        result.cleanup[0]
            .reason
            .as_deref()
            .unwrap()
            .contains("unavailable")
    );
    assert_eq!(
        fixture
            .repository()
            .read_initiative(&initiative.initiative_id)
            .unwrap()
            .status,
        InitiativeStatus::Abandoned
    );
}

#[test]
fn abandonment_cleanup_reports_eligibility_and_resumes_the_original_request() {
    let fixture = Fixture::new("abandon-cleanup");
    let draft_change = fixture.change("change-draft", "Draft Change");
    let started = fixture.change("change-started", "Started Change");
    let initiative = fixture.confirmed("create");
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "graph",
            initiative_id: &initiative.initiative_id,
            title: "Goal",
            description: "Goal",
            members: &[
                accepted(draft_change.as_str(), &[]),
                accepted(started.as_str(), &[]),
            ],
        })
        .unwrap();
    let cleanup_candidates = || {
        fixture
            .repository()
            .read_initiative_material(&initiative.initiative_id)
            .unwrap()
            .members
            .into_iter()
            .filter(|member| member.can_cleanup)
            .map(|member| member.change_id)
            .collect::<Vec<_>>()
    };
    let cleanup = cleanup_candidates();
    assert_eq!(cleanup.len(), 2);
    let draft_index = cleanup
        .iter()
        .position(|id| id == draft_change.as_str())
        .unwrap();
    let started_index = cleanup
        .iter()
        .position(|id| id == started.as_str())
        .unwrap();
    fixture.start(&started);
    assert_eq!(cleanup_candidates(), [draft_change.as_str()]);
    let result = fixture
        .repository()
        .abandon_initiative(InitiativeAbandonment {
            command_id: "abandon",
            initiative_id: &initiative.initiative_id,
            cleanup: Some(&cleanup),
        })
        .unwrap();
    assert_eq!(result.cleanup.len(), 2);
    assert_eq!(result.cleanup[draft_index].status, "pending");
    assert_eq!(result.cleanup[started_index].status, "retained");
    assert_eq!(fixture.record(&started).stage, Stage::Running);

    let updated = fixture
        .repository()
        .record_cleanup_result("abandon", draft_change.as_str(), "deleted", None)
        .unwrap();
    assert_eq!(updated.cleanup[draft_index].status, "deleted");
    assert_eq!(
        fixture
            .repository()
            .read_abandonment("abandon")
            .unwrap()
            .unwrap(),
        updated
    );
    let replayed = fixture
        .repository()
        .abandon_initiative(InitiativeAbandonment {
            command_id: "abandon",
            initiative_id: &initiative.initiative_id,
            cleanup: Some(&cleanup),
        })
        .unwrap();
    assert_eq!(replayed, updated);
    let unknown = fixture
        .repository()
        .record_cleanup_result("abandon", "change:unknown", "deleted", None)
        .unwrap_err();
    assert!(format!("{unknown}").contains("not part"));
}

#[test]
fn empty_initiatives_are_projected_only_while_true_membership_is_absent() {
    let fixture = Fixture::new("empty-initiatives");
    let initiative = fixture.confirmed("empty");
    let change = fixture.change("member", "Member Change");
    let summary = EmptyInitiativeSummary {
        initiative_id: initiative.initiative_id.clone(),
        number: initiative.creation_sequence,
        title: "Initiative goal".to_owned(),
    };
    assert_eq!(
        fixture.repository().empty_initiatives().unwrap(),
        [summary]
    );
    for (command, members, expected) in [
        ("add", vec![accepted(change.as_str(), &[])], 0),
        ("remove", Vec::new(), 1),
    ] {
        fixture
            .repository()
            .update_initiative(InitiativeUpdate {
                basis: None,
                command_id: command,
                initiative_id: &initiative.initiative_id,
                title: "Initiative goal",
                description: "Initiative goal description",
                members: &members,
            })
            .unwrap();
        assert_eq!(fixture.repository().empty_initiatives().unwrap().len(), expected);
    }
}

#[test]
fn a_change_entering_done_completes_an_active_initiative() {
    let fixture = Fixture::new("done-completes");
    let change = fixture.change("member", "Member Change");
    let initiative = fixture.confirmed("create");
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "graph",
            initiative_id: &initiative.initiative_id,
            title: "Initiative goal",
            description: "Initiative goal description",
            members: &[accepted(change.as_str(), &[])],
        })
        .unwrap();
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute(
        "UPDATE changes SET stage='Done' WHERE id=?1",
        [change.as_str()],
    )
    .unwrap();
    settle_for_change(&db, &fixture.project, change.as_str()).unwrap();
    let stored = fixture
        .repository()
        .read_initiative(&initiative.initiative_id)
        .unwrap();
    assert_eq!(stored.status, InitiativeStatus::Done);
    assert_eq!(stored.members, vec![accepted(change.as_str(), &[])]);
    assert_eq!(
        fixture
            .repository()
            .initiative_for_change(change.as_str())
            .unwrap(),
        None
    );
    assert!(fixture.repository().empty_initiatives().unwrap().is_empty());
    let queued: i64 = db
        .query_row(
            "SELECT count(*) FROM orchestration_queue_entries
             WHERE object_kind='initiative' AND object_id=?1",
            [&initiative.initiative_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(queued, 0);
}

#[test]
fn an_edit_that_leaves_only_done_members_completes_the_initiative() {
    let fixture = Fixture::new("edit-completes");
    let first = fixture.change("first", "First Change");
    let second = fixture.change("second", "Second Change");
    let initiative = fixture.confirmed("create");
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "graph",
            initiative_id: &initiative.initiative_id,
            title: "Initiative goal",
            description: "Initiative goal description",
            members: &[
                accepted(first.as_str(), &[]),
                accepted(second.as_str(), &[]),
            ],
        })
        .unwrap();
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute(
        "UPDATE changes SET stage='Done' WHERE id IN (?1,?2)",
        (first.as_str(), second.as_str()),
    )
    .unwrap();
    drop(db);
    let stored = fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "remove-first",
            initiative_id: &initiative.initiative_id,
            title: "Initiative goal",
            description: "Initiative goal description",
            members: &[accepted(second.as_str(), &[])],
        })
        .unwrap();
    assert_eq!(stored.status, InitiativeStatus::Done);
    assert_eq!(stored.members, vec![accepted(second.as_str(), &[])]);
    assert_eq!(
        fixture
            .repository()
            .initiative_for_change(second.as_str())
            .unwrap(),
        None
    );
    assert!(
        fixture
            .repository()
            .update_initiative(InitiativeUpdate {
                basis: None,
                command_id: "after-done",
                initiative_id: &initiative.initiative_id,
                title: "Initiative goal",
                description: "Initiative goal description",
                members: &[accepted(second.as_str(), &[])],
            })
            .is_err()
    );
}

#[test]
fn delete_impact_reports_only_a_removal_that_completes_the_initiative() {
    let fixture = Fixture::new("delete-impact");
    let pending = fixture.change("pending", "Pending Change");
    let done = fixture.change("done", "Done Change");
    let initiative = fixture.confirmed("create");
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "graph",
            initiative_id: &initiative.initiative_id,
            title: "Initiative goal",
            description: "Initiative goal description",
            members: &[accepted(pending.as_str(), &[]), accepted(done.as_str(), &[])],
        })
        .unwrap();
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute(
        "UPDATE changes SET stage='Done' WHERE id=?1",
        [done.as_str()],
    )
    .unwrap();
    drop(db);
    let impact = fixture
        .repository()
        .change_delete_impact(pending.as_str())
        .unwrap()
        .unwrap();
    assert_eq!(impact.initiative_id, initiative.initiative_id);
    assert_eq!(impact.title, "Initiative goal");
    assert!(impact.completes);
    let remaining = fixture
        .repository()
        .change_delete_impact(done.as_str())
        .unwrap()
        .unwrap();
    assert!(!remaining.completes);
}

#[test]
fn deleting_the_last_incomplete_member_completes_the_initiative() {
    let fixture = Fixture::new("delete-completes");
    let target = fixture.change("target", "Target Change");
    let done = fixture.change("done", "Done Change");
    let initiative = fixture.confirmed("create");
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "graph",
            initiative_id: &initiative.initiative_id,
            title: "Initiative goal",
            description: "Initiative goal description",
            members: &[accepted(target.as_str(), &[]), accepted(done.as_str(), &[])],
        })
        .unwrap();
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute("UPDATE changes SET stage='Done' WHERE id=?1", [done.as_str()])
        .unwrap();
    unlink_cancelled_member(&db, &fixture.project, target.as_str()).unwrap();
    let stored = fixture
        .repository()
        .read_initiative(&initiative.initiative_id)
        .unwrap();
    assert_eq!(stored.status, InitiativeStatus::Done);
    assert_eq!(stored.members, vec![accepted(done.as_str(), &[])]);
    assert_eq!(
        fixture
            .repository()
            .initiative_for_change(done.as_str())
            .unwrap(),
        None
    );
    assert_eq!(
        fixture
            .repository()
            .initiative_for_change(target.as_str())
            .unwrap(),
        None
    );
}

#[test]
fn update_rejects_a_basis_with_stale_member_stages() {
    use std::collections::BTreeMap;

    let fixture = Fixture::new("stale-stages");
    let target = fixture.change("target", "Target Change");
    let done = fixture.change("done", "Done Change");
    let initiative = fixture.confirmed("create");
    let members = vec![accepted(target.as_str(), &[]), accepted(done.as_str(), &[])];
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "graph",
            initiative_id: &initiative.initiative_id,
            title: "Initiative goal",
            description: "Initiative goal description",
            members: &members,
        })
        .unwrap();
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute("UPDATE changes SET stage='Done' WHERE id=?1", [done.as_str()])
        .unwrap();
    drop(db);
    let stale = InitiativeEditBasis {
        title: "Initiative goal".to_owned(),
        description: "Initiative goal description".to_owned(),
        members: members.clone(),
        member_stages: Some(BTreeMap::from([
            (target.as_str().to_owned(), Some("Draft".to_owned())),
            (done.as_str().to_owned(), Some("Draft".to_owned())),
        ])),
    };
    let conflict = fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: Some(&stale),
            command_id: "stale-remove",
            initiative_id: &initiative.initiative_id,
            title: "Initiative goal",
            description: "Initiative goal description",
            members: &[accepted(done.as_str(), &[])],
        })
        .unwrap_err();
    assert!(format!("{conflict}").contains("changed after editing began"));
    let fresh = InitiativeEditBasis {
        title: "Initiative goal".to_owned(),
        description: "Initiative goal description".to_owned(),
        members,
        member_stages: Some(BTreeMap::from([
            (target.as_str().to_owned(), Some("Draft".to_owned())),
            (done.as_str().to_owned(), Some("Done".to_owned())),
        ])),
    };
    let stored = fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            basis: Some(&fresh),
            command_id: "fresh-remove",
            initiative_id: &initiative.initiative_id,
            title: "Initiative goal",
            description: "Initiative goal description",
            members: &[accepted(done.as_str(), &[])],
        })
        .unwrap();
    assert_eq!(stored.status, InitiativeStatus::Done);
}

#[path = "canvas_tests.rs"]
mod canvas_tests;
