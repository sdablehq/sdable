#![cfg(test)]

use super::*;
use sdable_core::initiative_plan::{
    InitiativeConfirmation, InitiativeConfirmationMember, InitiativeMemberInput,
    InitiativeMemberRequest,
};
use sdable_core::session::{DefinitionPlanRepository, SessionStore};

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
        None,
    )
    .unwrap();
    let initiative = created.initiative_id.clone();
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
        None,
    )
    .unwrap();
    let initiative = created.initiative_id.clone();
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
fn final_association_uses_member_changes_and_rejects_a_superseded_candidate() {
    let directory = tempfile::tempdir().unwrap();
    let (database, project) = fixture(&directory);
    let plan_a = plan_version(&database, &project, "plan-a", "Plan A");
    let plan_b = plan_version(&database, &project, "plan-b", "Plan B");
    let repository = repository_for(&database, &project);
    let source = committed_repo();
    let graph_ref = run_git(source.path(), &["symbolic-ref", "HEAD"]);
    let graph_commit = run_git(source.path(), &["rev-parse", "HEAD"]);
    let draft = repository
        .create_draft(InitiativePlanCreate {
            request_id: "create",
            title: "Initiative",
            description: "Two plans",
            target: &InitiativePlanTarget::Create,
            destination_ref: &graph_ref,
            base_commit: &graph_commit,
            members: &[
                plan_member(&plan_a, &[]),
                plan_member(&plan_b, &[&plan_a.0]),
            ],
            source_session: None,
        })
        .unwrap();
    let seen = draft.current.unwrap();
    let plans = DefinitionPlanRepository::open(&database, &project).unwrap();
    let (pending, skipped, resolved) = confirmation::resolve_confirmation_members(
        &repository,
        &plans,
        "group",
        &draft.initiative_id,
        &draft.target,
        &seen.members,
    )
    .unwrap();
    let mut expected = vec![plan_a.0.clone(), plan_b.0.clone()];
    expected.sort();
    let mut actual = pending.clone();
    actual.sort();
    assert_eq!(actual, expected);
    assert!(skipped.is_empty());
    assert!(resolved.is_empty());
    let change_a = create_change(&database, &project, "member-a", "Plan A");
    let change_b = create_change(&database, &project, "member-b", "Plan B");
    let mut members = vec![
        sdable_core::initiative_plan::InitiativeConfirmationMember {
            member_key: plan_a.0.clone(),
            change_id: change_a.clone(),
        },
        sdable_core::initiative_plan::InitiativeConfirmationMember {
            member_key: plan_b.0.clone(),
            change_id: change_b.clone(),
        },
    ];
    let commit =
        |command,
         version: &sdable_core::initiative_plan::InitiativePlanVersion,
         resolved: &mut Vec<sdable_core::initiative_plan::InitiativeConfirmationMember>| {
            repository.confirm_initiative(InitiativeConfirmation {
                command_id: command,
                initiative_plan_id: &draft.initiative_id,
                version_id: &version.version_id,
                fingerprint: &version.fingerprint,
                resolved,
                skipped: &[],
            })
        };

    let newer = repository
        .update_draft(InitiativePlanUpdate {
            request_id: "publish-after-preflight",
            initiative_id: &draft.initiative_id,
            title: "Updated",
            description: "Two plans",
            members: &[
                plan_member(&plan_a, &[]),
                plan_member(&plan_b, &[&plan_a.0]),
            ],
        })
        .unwrap();
    assert!(commit("stale", &seen, &mut members).is_err());
    assert!(repository.read_initiative(&draft.initiative_id).is_err());
    members.pop();
    assert!(commit("current", &newer, &mut members).is_err());
    assert!(repository.read_initiative(&draft.initiative_id).is_err());
    members.push(sdable_core::initiative_plan::InitiativeConfirmationMember {
        member_key: plan_b.0.clone(),
        change_id: change_b.clone(),
    });
    let result = commit("current", &newer, &mut members).unwrap();
    assert_eq!(result.mappings.len(), 2);
    let member = result
        .members
        .iter()
        .find(|member| member.change_id == change_b)
        .unwrap();
    assert_eq!(member.depends_on, [change_a]);
    let replayed = commit("current", &newer, &mut members).unwrap();
    assert_eq!(replayed, result);
    assert!(commit("current", &seen, &mut members).is_err());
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
    let (pending, skipped, resolved) = confirmation::resolve_confirmation_members(
        &repository,
        &plans,
        "group",
        &draft.initiative_id,
        &draft.target,
        &version.members,
    )
    .unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0], plan_a.0);
    assert!(skipped.is_empty());
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].change_id, change_x);

    let mut confirmation = resolved.clone();
    confirmation.push(InitiativeConfirmationMember {
        member_key: plan_a.0.clone(),
        change_id: change_a.clone(),
    });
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
    let (pending, skipped, resolved) = confirmation::resolve_confirmation_members(
        &repository,
        &plans,
        "group",
        &revision.initiative_id,
        &revision.target,
        &revision_version.members,
    )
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
    let (pending, skipped, resolved) = confirmation::resolve_confirmation_members(
        &repository,
        &plans,
        "group",
        &skipped_draft.initiative_id,
        &skipped_draft.target,
        &skipped_version.members,
    )
    .unwrap();
    assert!(pending.is_empty());
    assert_eq!(skipped, vec![plan_b.0.clone()]);
    assert!(resolved.is_empty());

    let individual = plans.project_plan_version(&plan_c.1).unwrap().unwrap();
    let sdable_core::session::ProjectPlanConfirmationRoute::Individual(admission) = plans
        .admit_project_plan_confirmation(
            &plan_c.0,
            &plan_c.1,
            &individual.fingerprint,
            "individual",
        )
        .unwrap()
    else {
        panic!("expected individual confirmation admission");
    };
    assert!(admission.change_id.is_none());
    let conflict_draft = make_draft(
        &database,
        &project,
        "conflict",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan_c, &[])],
    );
    let conflict_version = conflict_draft.current.clone().unwrap();
    let conflict = confirmation::resolve_confirmation_members(
        &repository,
        &plans,
        "group",
        &conflict_draft.initiative_id,
        &conflict_draft.target,
        &conflict_version.members,
    )
    .unwrap_err();
    assert!(format!("{conflict:?}").contains("already admitted for individual confirmation"));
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
fn member_jobs_bind_exact_versions_and_reachable_predecessor_material() {
    let directory = tempfile::tempdir().unwrap();
    let (database, project) = fixture(&directory);
    let plan_a = plan_version(&database, &project, "plan-a", "Plan A");
    let plan_b = plan_version(&database, &project, "plan-b", "Plan B");
    let draft = make_draft(
        &database,
        &project,
        "jobs",
        &InitiativePlanTarget::Create,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
        ],
    );
    let version = draft.current.clone().unwrap();
    let plans = DefinitionPlanRepository::open(&database, &project).unwrap();
    let jobs = confirmation::member_jobs(
        &repository_for(&database, &project),
        &plans,
        &version,
        &[plan_a.0.clone(), plan_b.0.clone()],
        &[],
    )
    .unwrap();
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].version_id, plan_a.1.as_str());
    assert!(jobs[0].predecessors.is_none());
    assert_eq!(jobs[1].version_id, plan_b.1.as_str());
    let ancestors = jobs[1].predecessors.as_ref().unwrap();
    assert_eq!(ancestors.base_commit, draft.base_commit);
    assert_eq!(ancestors.direct_predecessors, [plan_a.0.clone()]);
    assert!(
        ancestors
            .members
            .iter()
            .any(|member| member.member.key() == plan_a.0)
    );
    assert_eq!(confirmation::member_workers(1), 1);
    assert!(confirmation::member_workers(8) >= 2);
}

#[test]
fn abandoned_members_leave_another_members_baseline_and_its_edges() {
    let directory = tempfile::tempdir().unwrap();
    let (database, project) = fixture(&directory);
    let plan_a = plan_version(&database, &project, "plan-a", "Plan A");
    let plan_b = plan_version(&database, &project, "plan-b", "Plan B");
    let plan_c = plan_version(&database, &project, "plan-c", "Plan C");
    let plan_d = plan_version(&database, &project, "plan-d", "Plan D");
    let draft = make_draft(
        &database,
        &project,
        "abandoned-baseline",
        &InitiativePlanTarget::Create,
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_c, &[]),
            plan_member(&plan_b, &[&plan_a.0, &plan_c.0]),
            plan_member(&plan_d, &[&plan_a.0]),
        ],
    );
    let version = draft.current.clone().unwrap();
    let plans = DefinitionPlanRepository::open(&database, &project).unwrap();
    plans.abandon_project_plan(&plan_a.0, |_| {}).unwrap();
    let repository = repository_for(&database, &project);
    let (pending, skipped, _) = confirmation::resolve_confirmation_members(
        &repository,
        &plans,
        "abandoned-group",
        &draft.initiative_id,
        &draft.target,
        &version.members,
    )
    .unwrap();
    assert_eq!(skipped, vec![plan_a.0.clone()]);
    assert!(!pending.contains(&plan_a.0));
    assert!(pending.contains(&plan_b.0));
    assert!(pending.contains(&plan_d.0));
    let jobs =
        confirmation::member_jobs(&repository, &plans, &version, &pending, &skipped).unwrap();
    let mixed = jobs
        .iter()
        .find(|job| job.plan_id == plan_b.0)
        .unwrap()
        .predecessors
        .as_ref()
        .unwrap();
    let checked = checks::effective_members(
        &version.members,
        &std::collections::BTreeSet::from([plan_a.0.clone()]),
    )
    .unwrap();
    let checked_b = checked
        .iter()
        .find(|member| member.member.key() == plan_b.0)
        .unwrap();
    assert_eq!(checked_b.depends_on, [plan_c.0.clone()]);
    assert_eq!(mixed.direct_predecessors, checked_b.depends_on);
    assert!(
        mixed
            .members
            .iter()
            .any(|member| member.member.key() == plan_c.0)
    );
    assert!(
        mixed
            .members
            .iter()
            .all(|member| member.member.key() != plan_a.0),
        "the abandoned Plan must not enter another member's baseline"
    );
    let dropped = jobs.iter().find(|job| job.plan_id == plan_d.0).unwrap();
    assert!(
        dropped.predecessors.is_none(),
        "a member whose predecessors were all abandoned composes no predecessor baseline"
    );
}

#[test]
fn a_group_member_admission_is_not_a_conflict_when_the_group_retries() {
    let directory = tempfile::tempdir().unwrap();
    let (database, project) = fixture(&directory);
    let plan_a = plan_version(&database, &project, "plan-a", "Plan A");
    let draft = make_draft(
        &database,
        &project,
        "retry",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan_a, &[])],
    );
    let version = draft.current.clone().unwrap();
    let plans = DefinitionPlanRepository::open(&database, &project).unwrap();
    let stored = plans.project_plan_version(&plan_a.1).unwrap().unwrap();
    plans
        .admit_initiative_member_confirmation(
            &plan_a.0,
            &plan_a.1,
            &stored.fingerprint,
            &sdable_core::session::ProjectPlanConfirmation::member_command("group", &plan_a.0),
        )
        .unwrap();
    let (pending, skipped, resolved) = confirmation::resolve_confirmation_members(
        &repository_for(&database, &project),
        &plans,
        "group",
        &draft.initiative_id,
        &draft.target,
        &version.members,
    )
    .unwrap();
    assert_eq!(pending, vec![plan_a.0.clone()]);
    assert!(skipped.is_empty());
    assert!(resolved.is_empty());
}

#[test]
fn member_creation_runs_in_parallel_and_settles_every_member_independently() {
    let job = |id: &str| confirmation::MemberJob {
        plan_id: id.to_owned(),
        version_id: format!("version:{id}"),
        fingerprint: "fingerprint".to_owned(),
        predecessors: None,
    };
    let jobs = vec![job("plan:a"), job("plan:b"), job("plan:fail")];
    let started = std::sync::Mutex::new(Vec::<String>::new());
    let barrier = std::sync::Barrier::new(2);
    let result = confirmation::run_members(&jobs, |job| {
        let mut names = started.lock().unwrap();
        names.push(job.plan_id.clone());
        let wait = names.len() <= 2;
        drop(names);
        if wait {
            barrier.wait();
        }
        if job.plan_id == "plan:fail" {
            return Err(ErrorInput::message("member creation failed"));
        }
        Ok(InitiativeConfirmationMember {
            member_key: job.plan_id.clone(),
            change_id: format!("change:{}", job.plan_id),
        })
    });
    let started = started.into_inner().unwrap();
    assert_eq!(started.len(), 3, "every member settled: {started:?}");
    let failure = result.unwrap_err();
    assert!(format!("{failure:?}").contains("member creation failed"));
    let accepted = confirmation::run_members(&jobs[..2], |job| {
        Ok(InitiativeConfirmationMember {
            member_key: job.plan_id.clone(),
            change_id: format!("change:{}", job.plan_id),
        })
    })
    .unwrap();
    assert_eq!(accepted.len(), 2);
}

#[test]
fn progress_read_failure_is_a_structured_command_error() {
    let error = crate::response::CommandError::capture(
        sdable_core::error::ErrorScope::named("read_initiative_confirmation_progress"),
        ErrorInput::message("The initiative candidate version is unavailable"),
    );
    let response = serde_json::to_value(error).unwrap();
    assert_eq!(response["code"], 40_143);
    assert_eq!(response["data"]["module"], "change");
    assert!(
        response["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
}

#[test]
fn confirmation_stage_follows_baseline_members_association_and_completion() {
    assert_eq!(
        confirmation::confirmation_stage(false, 2, 0, false),
        "prepareBaseline"
    );
    assert_eq!(
        confirmation::confirmation_stage(false, 2, 0, true),
        "createMembers"
    );
    assert_eq!(
        confirmation::confirmation_stage(false, 2, 1, true),
        "createMembers"
    );
    assert_eq!(
        confirmation::confirmation_stage(false, 2, 2, true),
        "associate"
    );
    assert_eq!(
        confirmation::confirmation_stage(false, 0, 0, false),
        "associate"
    );
    assert_eq!(
        confirmation::confirmation_stage(true, 2, 2, true),
        "completed"
    );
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
