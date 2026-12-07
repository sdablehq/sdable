#![cfg(test)]

use super::*;
use sdable_core::initiative_plan::{InitiativeMemberInput, InitiativeMemberRequest};
use sdable_core::session::SessionStore;

fn fixture(directory: &tempfile::TempDir) -> (std::path::PathBuf, ProjectId) {
    let database = directory.path().join("project.sqlite3");
    let project = ProjectId::from("project:host-initiative".to_owned());
    let sessions = SessionStore::default();
    SessionStore::create_project_database(&database, &project, &sessions).unwrap();
    (database, project)
}

fn run_git(directory: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .current_dir(directory)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn committed_repo() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    run_git(folder.path(), &["init"]);
    run_git(folder.path(), &["config", "user.name", "Fixture User"]);
    run_git(
        folder.path(),
        &["config", "user.email", "fixture@example.test"],
    );
    std::fs::write(folder.path().join("README.md"), "clean\n").unwrap();
    run_git(folder.path(), &["add", "README.md"]);
    run_git(folder.path(), &["commit", "-m", "initial"]);
    folder
}

fn plan_version(
    database: &Path,
    project: &ProjectId,
    request: &str,
    title: &str,
) -> (String, String) {
    use sdable_core::session::{
        DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission,
    };
    let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
        "version": 1, "locale": "en-US", "title": title,
        "description": format!("{title} intent"),
        "documents": {"proposal":"P","design":"D","tasks":"T","specs":[]}
    }))
    .unwrap();
    let version = DefinitionPlanRepository::open(database, project)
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

fn plan_member(plan: &(String, String), depends_on: &[&str]) -> InitiativeMemberRequest {
    InitiativeMemberRequest {
        member: InitiativeMemberInput::Plan {
            plan_id: plan.0.clone(),
            version_id: plan.1.clone(),
        },
        depends_on: depends_on.iter().map(|item| (*item).to_owned()).collect(),
    }
}

#[test]
fn create_and_update_flow_through_the_host_entry_points() {
    let directory = tempfile::tempdir().unwrap();
    let (database, project) = fixture(&directory);
    let plan_a = plan_version(&database, &project, "a", "Plan A");
    let plan_b = plan_version(&database, &project, "b", "Plan B");
    let created = create_draft(
        &database,
        &project,
        "create",
        "Goal",
        "Goal description",
        &InitiativePlanTarget::Create,
        "refs/heads/main",
        "commit:base",
        &[],
        None,
    )
    .unwrap();
    let initiative = created["initiativeId"].as_str().unwrap().to_owned();
    let updated = update_draft(
        &database,
        &project,
        "members",
        &initiative,
        "Goal",
        "Goal description",
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
        ],
    )
    .unwrap();
    assert_eq!(updated["sequence"].as_i64(), Some(2));
    let read = repository_for(&database, &project)
        .read_draft(&initiative, None)
        .unwrap();
    assert_eq!(read.current.unwrap().members.len(), 2);
    let ancestors = repository_for(&database, &project)
        .read_predecessors(&initiative, &[plan_b.0])
        .unwrap();
    assert_eq!(ancestors.members.len(), 2);
    assert_eq!(ancestors.destination_ref, "refs/heads/main");
    assert_eq!(ancestors.base_commit, "commit:base");
}

fn repository_for(database: &Path, project: &ProjectId) -> InitiativePlanRepository {
    InitiativePlanRepository::open(database, project).unwrap()
}

#[test]
fn host_resolves_the_destination_reference_to_a_fixed_commit() {
    let directory = committed_repo();
    let session = crate::git::test_session();
    let head = run_git(directory.path(), &["rev-parse", "HEAD"]);
    let (destination, base) =
        resolve_base(&session, directory.path(), Some("HEAD".into())).unwrap();
    assert_eq!(destination, "HEAD");
    assert_eq!(base, head);
    let (destination, base) = resolve_base(&session, directory.path(), None).unwrap();
    assert!(!destination.is_empty());
    assert_eq!(base, head);
}

#[test]
fn list_and_abandon_use_the_host_entry_points() {
    let directory = tempfile::tempdir().unwrap();
    let (database, project) = fixture(&directory);
    let created = create_draft(
        &database,
        &project,
        "create",
        "Goal",
        "Goal",
        &InitiativePlanTarget::Create,
        "refs/heads/main",
        "commit:base",
        &[],
        None,
    )
    .unwrap();
    let initiative = created["initiativeId"].as_str().unwrap().to_owned();
    assert_eq!(
        repository_for(&database, &project)
            .list_drafts()
            .unwrap()
            .len(),
        1
    );
    repository_for(&database, &project)
        .abandon_draft(&initiative)
        .unwrap();
    assert!(
        repository_for(&database, &project)
            .list_drafts()
            .unwrap()
            .is_empty()
    );
}

fn create_change(database: &Path, project: &ProjectId, command: &str, title: &str) -> String {
    use sdable_core::authority::{CommandId, CreateChangeInput};
    sdable_core::authority_storage::AuthorityRepository::open_project(database, project)
        .unwrap()
        .create_change(
            project,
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
        .as_str()
        .to_owned()
}

fn make_draft(
    database: &Path,
    project: &ProjectId,
    request: &str,
    target: &InitiativePlanTarget,
    members: &[InitiativeMemberRequest],
) -> sdable_core::initiative_plan::InitiativePlanDraft {
    use sdable_core::initiative_plan::{InitiativePlanCreate, InitiativePlanRepository};
    InitiativePlanRepository::open(database, project)
        .unwrap()
        .create_draft(InitiativePlanCreate {
            request_id: request,
            title: "Initiative",
            description: "Goal",
            target,
            destination_ref: "refs/heads/main",
            base_commit: "commit:base",
            members,
            source_session: None,
        })
        .unwrap()
}

#[test]
fn cleanup_retry_settles_a_committed_delete_from_the_cancelled_stage() {
    use sdable_core::authority::Stage;
    assert!(cleanup_retryable("pending"));
    assert!(cleanup_retryable("failed"));
    assert!(!cleanup_retryable("deleted"));
    assert!(!cleanup_retryable("retained"));
    assert_eq!(
        cleanup_disposition(Stage::Draft, false),
        CleanupDisposition::Delete
    );
    assert_eq!(
        cleanup_disposition(Stage::Cancelled, true),
        CleanupDisposition::Deleted
    );
    assert_eq!(
        cleanup_disposition(Stage::Draft, true),
        CleanupDisposition::Retained("The Change is not eligible for deletion")
    );
    assert_eq!(
        cleanup_disposition(Stage::Running, true),
        CleanupDisposition::Retained("The Change is not eligible for deletion")
    );
    assert_eq!(
        cleanup_disposition(Stage::Ready, false),
        CleanupDisposition::Retained("The Change is not eligible for deletion")
    );
}

#[test]
fn effective_members_drop_skipped_nodes_and_their_edges() {
    use sdable_core::initiative_plan::{InitiativeMemberRef, InitiativePlanMember};
    use std::collections::BTreeSet;
    let members = vec![
        InitiativePlanMember {
            member: InitiativeMemberRef::Plan {
                plan_id: "plan:a".into(),
                version_id: "version:a".into(),
            },
            depends_on: vec![],
        },
        InitiativePlanMember {
            member: InitiativeMemberRef::Plan {
                plan_id: "plan:b".into(),
                version_id: "version:b".into(),
            },
            depends_on: vec!["plan:a".into()],
        },
    ];
    let effective =
        checks::effective_members(&members, &BTreeSet::from(["plan:a".to_owned()])).unwrap();
    assert_eq!(effective.len(), 1);
    assert_eq!(effective[0].member.key(), "plan:b");
    assert!(effective[0].depends_on.is_empty());
    let unknown = checks::effective_members(&members, &BTreeSet::from(["plan:missing".to_owned()]))
        .unwrap_err();
    assert!(format!("{unknown:?}").contains("Unknown candidate member"));
}

#[test]
fn create_member_drafts_with_creates_one_draft_for_each_new_plan() {
    use sdable_core::session::{
        DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission,
    };
    let directory = tempfile::tempdir().unwrap();
    let (database, project) = fixture(&directory);
    let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
        "version": 1, "locale": "en-US", "title": "Plan A",
        "description": "Plan A intent",
        "documents": {"proposal":"P","design":"D","tasks":"T","specs":[]}
    }))
    .unwrap();
    let version = DefinitionPlanRepository::open(&database, &project)
        .unwrap()
        .publish_project_submission(
            ProjectPlanSubmission {
                request_id: "plan-a",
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
    let pending = vec![PendingInitiativeMember {
        key: version.plan_id.clone(),
        plan: version,
    }];
    let mut calls = Vec::new();
    let resolved = create_member_drafts_with(&pending, |key, title, _| {
        calls.push((key.to_owned(), title));
        Ok(format!("change:created:{key}"))
    })
    .unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1, "Plan A");
    assert_eq!(resolved.len(), 1);
    assert_eq!(
        resolved[0].change_id,
        format!("change:created:{}", pending[0].key)
    );
}

#[test]
fn confirmation_resolution_handles_new_plans_abandonment_mappings_and_conflicts() {
    use sdable_core::initiative_plan::InitiativeConfirmation;
    use sdable_core::session::DefinitionPlanRepository;
    let directory = tempfile::tempdir().unwrap();
    let (database, project) = fixture(&directory);
    let plan_a = plan_version(&database, &project, "plan-a", "Plan A");
    let plan_b = plan_version(&database, &project, "plan-b", "Plan B");
    let plan_c = plan_version(&database, &project, "plan-c", "Plan C");
    let change_x = create_change(&database, &project, "change-x", "Change X");
    let change_a = create_change(&database, &project, "change-a", "Change A");
    let plans = DefinitionPlanRepository::open(&database, &project).unwrap();
    let repository = repository_for(&database, &project);

    let draft = make_draft(
        &database,
        &project,
        "create",
        &InitiativePlanTarget::Create,
        &[
            plan_member(&plan_a, &[]),
            InitiativeMemberRequest {
                member: InitiativeMemberInput::Change {
                    change_id: change_x.clone(),
                },
                depends_on: vec![],
            },
        ],
    );
    let version = draft.current.clone().unwrap();
    let (pending, skipped, resolved) =
        resolve_confirmation_members(&repository, &plans, &draft, &version.members).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].key, plan_a.0);
    assert!(skipped.is_empty());
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].change_id, change_x);

    let mut created = Vec::new();
    let new_members = create_member_drafts_with(&pending, |key, title, _| {
        created.push((key.to_owned(), title));
        Ok(change_a.clone())
    })
    .unwrap();
    assert_eq!(created.len(), 1);
    assert_eq!(new_members[0].change_id, change_a);

    let mut confirmation = resolved.clone();
    confirmation.extend(new_members);
    repository
        .confirm_initiative(InitiativeConfirmation {
            command_id: "confirm",
            initiative_plan_id: &draft.initiative_id,
            version_id: &version.version_id,
            fingerprint: &version.fingerprint,
            resolved: &confirmation,
            skipped: &[],
        })
        .unwrap();
    plans.abandon_project_plan(&plan_a.0, |_| {}).unwrap();
    let revision = make_draft(
        &database,
        &project,
        "revision",
        &InitiativePlanTarget::Revise {
            initiative_id: draft.initiative_id.clone(),
        },
        &[plan_member(&plan_a, &[])],
    );
    let revision_version = revision.current.clone().unwrap();
    let (pending, skipped, resolved) =
        resolve_confirmation_members(&repository, &plans, &revision, &revision_version.members)
            .unwrap();
    assert!(pending.is_empty());
    assert!(skipped.is_empty());
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].change_id, change_a);

    let skipped_draft = make_draft(
        &database,
        &project,
        "skipped",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan_b, &[])],
    );
    plans.abandon_project_plan(&plan_b.0, |_| {}).unwrap();
    let skipped_version = skipped_draft.current.clone().unwrap();
    let (pending, skipped, resolved) = resolve_confirmation_members(
        &repository,
        &plans,
        &skipped_draft,
        &skipped_version.members,
    )
    .unwrap();
    assert!(pending.is_empty());
    assert_eq!(skipped, vec![plan_b.0.clone()]);
    assert!(resolved.is_empty());

    {
        let database_handle =
            sdable_core::project_storage::ProjectDatabase::open(&database, &project).unwrap();
        database_handle
            .execute(
                "INSERT INTO definition_plan_project_confirmations
                    (command_id,plan_id,version_id,action_execution_id,change_id)
                 VALUES('individual',?1,?2,'action:individual',?3)",
                (&plan_c.0, &plan_c.1, change_x.as_str()),
            )
            .unwrap();
    }
    let conflict_draft = make_draft(
        &database,
        &project,
        "conflict",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan_c, &[])],
    );
    let conflict_version = conflict_draft.current.clone().unwrap();
    let conflict = resolve_confirmation_members(
        &repository,
        &plans,
        &conflict_draft,
        &conflict_version.members,
    )
    .unwrap_err();
    assert!(format!("{conflict:?}").contains("already confirmed on its own"));
}

fn check_with_status(status: &str) -> sdable_core::initiative_plan::InitiativeCheckResult {
    use sdable_core::initiative_plan::{InitiativeCheckProgress, InitiativeCheckResult};
    InitiativeCheckResult {
        check_id: "check".into(),
        initiative_id: "initiative".into(),
        version_id: "version".into(),
        target_commit: "commit".into(),
        destination_ref: "main".into(),
        workflow: "sdable-schema-v1".into(),
        fingerprint: "fingerprint".into(),
        status: status.into(),
        members: vec![],
        progress: InitiativeCheckProgress {
            total: 0,
            passed: 0,
            conflict: 0,
            not_executed: 0,
            reused: 0,
        },
        diagnostics: vec![],
    }
}

#[test]
fn check_gate_requires_passed_status() {
    assert!(checks::require_passed(&check_with_status("passed")).is_ok());
    assert!(checks::require_passed(&check_with_status("conflict")).is_err());
}

#[path = "tests/graph_checks.rs"]
mod graph_checks;

#[test]
fn real_draft_creation_creates_and_replays_one_member_change() {
    use sdable_core::authority::{CommandId, CreateChangeInput, Stage};
    let directory = committed_repo();
    let project = ProjectId::from("project:real-draft-creation".to_owned());
    let database = directory.path().join("project.sqlite3");
    sdable_core::project_storage::ProjectDatabase::create(&database, &project).unwrap();
    let resources = directory.path().join("resources");
    std::fs::create_dir_all(&resources).unwrap();
    let principles = directory.path().join("principles.json");
    let controller = crate::control_plane::change::ChangeController::new(
        crate::control_plane::behavior::BehaviorController::new(
            crate::config_store::principle_fixture(&principles),
            principles,
            None,
        ),
    );
    controller
        .register(
            project.clone(),
            sdable_core::authority_storage::AuthorityRepository::open_project(&database, &project)
                .unwrap(),
            resources.clone(),
        )
        .unwrap();
    controller
        .behavior
        .register(&project, database.clone())
        .unwrap();
    let input = || CreateChangeInput {
        title: "Plan A".to_owned(),
        description: "Plan A intent".to_owned(),
        ..Default::default()
    };
    let create = |command: &str| {
        crate::commands::change_draft::create_change_in_project(
            &crate::git::test_session(),
            &resources,
            &controller,
            &project,
            directory.path(),
            CommandId::from(command.to_owned()),
            input(),
            None,
        )
        .unwrap()
    };
    let change = create("member-plan-a");
    assert_eq!(change.title, "Plan A");
    assert_eq!(change.stage, Stage::Draft);
    let replay = create("member-plan-a");
    assert_eq!(replay.id, change.id);
    assert_eq!(
        sdable_core::authority_storage::AuthorityRepository::open_project(&database, &project)
            .unwrap()
            .change(&project, &change.id)
            .unwrap()
            .stage,
        Stage::Draft
    );
}
