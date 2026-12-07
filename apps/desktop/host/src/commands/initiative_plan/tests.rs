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

struct MaterialFixture {
    directory: tempfile::TempDir,
    database: std::path::PathBuf,
    project: ProjectId,
    base: String,
}

impl MaterialFixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        run_git(root, &["init", "-b", "main"]);
        run_git(root, &["config", "user.name", "Checks fixture"]);
        run_git(root, &["config", "user.email", "checks@example.invalid"]);
        std::fs::write(root.join(".gitignore"), ".sdable/\n").unwrap();
        std::fs::create_dir_all(root.join("openspec/specs")).unwrap();
        std::fs::write(
            root.join("openspec/config.yaml"),
            "schema: sdable-schema-v1\n",
        )
        .unwrap();
        run_git(root, &["add", ".gitignore", "openspec"]);
        run_git(root, &["commit", "-m", "fixed material"]);
        let base = run_git(root, &["rev-parse", "HEAD"]);
        std::fs::create_dir_all(root.join(".sdable/data")).unwrap();
        let database = root.join(".sdable/data/project.sqlite3");
        let project = ProjectId::from("project:host-checks".to_owned());
        SessionStore::create_project_database(&database, &project, &SessionStore::default())
            .unwrap();
        Self {
            directory,
            database,
            project,
            base,
        }
    }

    fn plan(
        &self,
        request: &str,
        title: &str,
        documents: sdable_core::authority::DefinitionDocuments,
    ) -> (String, String) {
        use sdable_core::session::{
            DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission,
        };
        let review = DefinitionReviewBundle {
            version: 1,
            locale: "en-US".to_owned(),
            title: Some(title.to_owned()),
            destination_ref: None,
            description: format!("{title} intent"),
            documents,
            schema_binding: None,
        };
        let version = DefinitionPlanRepository::open(&self.database, &self.project)
            .unwrap()
            .publish_project_submission(
                ProjectPlanSubmission {
                    request_id: request,
                    target: None,
                    review: &review,
                    material_commit: &self.base,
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

    fn draft(&self, request: &str, members: &[InitiativeMemberRequest]) -> (String, String) {
        use sdable_core::initiative_plan::{InitiativePlanCreate, InitiativePlanRepository};
        let draft = InitiativePlanRepository::open(&self.database, &self.project)
            .unwrap()
            .create_draft(InitiativePlanCreate {
                request_id: request,
                title: "Initiative",
                description: "Goal",
                target: &InitiativePlanTarget::Create,
                destination_ref: "refs/heads/main",
                base_commit: &self.base,
                members,
                source_session: None,
            })
            .unwrap();
        let version = draft.current.unwrap();
        (draft.initiative_id, version.version_id)
    }

    #[allow(clippy::too_many_arguments)]
    fn admit(
        &self,
        request: &str,
        edit: Option<&str>,
        title: &str,
        documents: sdable_core::authority::DefinitionDocuments,
        initiative: &str,
        predecessors: &[String],
        basis_tag: &str,
    ) -> (String, String) {
        use sdable_core::initiative_plan::{
            InitiativeMemberAdmission, InitiativeMemberBasis, InitiativePlanRepository,
        };
        use sdable_core::session::{
            DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission,
        };
        let review = DefinitionReviewBundle {
            version: 1,
            locale: "en-US".to_owned(),
            title: Some(title.to_owned()),
            destination_ref: None,
            description: format!("{title} intent"),
            documents,
            schema_binding: None,
        };
        let current = InitiativePlanRepository::open(&self.database, &self.project)
            .unwrap()
            .read_draft(initiative, None)
            .unwrap()
            .current
            .unwrap();
        let basis = InitiativeMemberBasis {
            initiative_id: initiative.to_owned(),
            version_id: current.version_id,
            destination_ref: "refs/heads/main".to_owned(),
            base_commit: self.base.clone(),
            direct_predecessors: predecessors.to_vec(),
            fingerprint: format!("sha256:{basis_tag}"),
        };
        let version = DefinitionPlanRepository::open(&self.database, &self.project)
            .unwrap()
            .publish_project_submission_with_initiative(
                ProjectPlanSubmission {
                    request_id: request,
                    target: edit,
                    review: &review,
                    material_commit: &self.base,
                    source_ref: "refs/heads/main",
                    source_session: None,
                    source_turn: None,
                },
                Some(InitiativeMemberAdmission {
                    initiative_plan_id: initiative,
                    direct_predecessors: predecessors,
                    basis: &basis,
                }),
                || Ok(()),
                |_, _| {},
            )
            .unwrap();
        (version.plan_id, version.version_id)
    }

    fn update(
        &self,
        request: &str,
        initiative: &str,
        members: &[InitiativeMemberRequest],
    ) -> String {
        use sdable_core::initiative_plan::{InitiativePlanRepository, InitiativePlanUpdate};
        InitiativePlanRepository::open(&self.database, &self.project)
            .unwrap()
            .update_draft(InitiativePlanUpdate {
                request_id: request,
                initiative_id: initiative,
                title: "Initiative",
                description: "Goal",
                members,
            })
            .unwrap()
            .version_id
    }

    fn evaluate(
        &self,
        initiative: &str,
        version: Option<&str>,
        skip: &[String],
    ) -> Result<sdable_core::initiative_plan::InitiativeCheckResult, ErrorInput> {
        let git = crate::git::test_session();
        let resources = std::path::PathBuf::from(
            std::env::var("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES"),
        );
        let node =
            std::path::PathBuf::from(std::env::var("SDABLE_TEST_NODE").expect("SDABLE_TEST_NODE"));
        checks::evaluate_with(
            &checks::CheckEnvironment {
                git: &git,
                source: self.directory.path(),
                database: &self.database,
                project: &self.project,
                resources: &resources,
                node: Some(&node),
            },
            initiative,
            version,
            skip,
        )
    }
}

fn context_document(name: &str) -> sdable_core::authority::DefinitionContextDocument {
    sdable_core::authority::DefinitionContextDocument {
        context: "domain".to_owned(),
        content: format!("name: {name}\nowns: Check material\nboundary: Test material\n"),
    }
}

fn documents(
    specs: &[(&str, String)],
    contexts: Vec<sdable_core::authority::DefinitionContextDocument>,
) -> sdable_core::authority::DefinitionDocuments {
    use sdable_core::authority::{DefinitionDocuments, DefinitionSpecDocument};
    DefinitionDocuments {
        files: Vec::new(),
        contexts,
        proposal: "## Why\n\nCheck material.\n\n## What Changes\n\n- Apply the delta.\n".to_owned(),
        design: "## Decisions\n\nApply the delta in the isolated baseline.\n".to_owned(),
        tasks: "## 1. Verify\n\n- [ ] 1.1 Verify.\n".to_owned(),
        specs: specs
            .iter()
            .map(|(capability, content)| DefinitionSpecDocument {
                capability: (*capability).to_owned(),
                content: content.clone(),
            })
            .collect(),
    }
}

fn added(requirement: &str, promise: &str) -> String {
    format!(
        "## ADDED Requirements\n\n### Requirement: {requirement}\n\nThe system SHALL {promise}.\n\n#### Scenario: {requirement}\n\n- **WHEN** the check runs\n- **THEN** the {promise} holds\n"
    )
}

fn modified(requirement: &str, promise: &str) -> String {
    format!(
        "## MODIFIED Requirements\n\n### Requirement: {requirement}\n\nThe system SHALL {promise}.\n\n#### Scenario: {requirement}\n\n- **WHEN** the check runs\n- **THEN** the {promise} holds\n"
    )
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn final_branch_composition_passes_two_independent_leaves() {
    let fixture = MaterialFixture::new();
    let plan_a = fixture.plan(
        "plan-a",
        "Plan A",
        documents(
            &[("domain/left", added("Promise A", "keep promise A"))],
            vec![context_document("domain")],
        ),
    );
    let plan_b = fixture.plan(
        "plan-b",
        "Plan B",
        documents(
            &[("domain/right", added("Promise B", "keep promise B"))],
            vec![context_document("domain")],
        ),
    );
    let (initiative, version) = fixture.draft(
        "draft-pass",
        &[plan_member(&plan_a, &[]), plan_member(&plan_b, &[])],
    );
    let check = fixture.evaluate(&initiative, Some(&version), &[]).unwrap();
    assert_eq!(check.status, "passed");
    assert_eq!(check.version_id, version);
    assert_eq!(check.members.len(), 2);
    assert_eq!(check.progress.total, 2);
    assert_eq!(check.progress.passed, 2);
    assert_eq!(check.progress.conflict, 0);
    assert!(check.members.iter().all(|member| member.status == "passed"));

    let plan_c = fixture.plan(
        "plan-c",
        "Plan C",
        documents(
            &[("domain/extra", added("Promise C", "keep promise C"))],
            vec![context_document("domain")],
        ),
    );
    let (skipped_initiative, skipped_version) = fixture.draft(
        "draft-skip",
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[]),
            plan_member(&plan_c, &[]),
        ],
    );
    sdable_core::session::DefinitionPlanRepository::open(&fixture.database, &fixture.project)
        .unwrap()
        .abandon_project_plan(&plan_c.0, |_| {})
        .unwrap();
    let skipped = fixture
        .evaluate(
            &skipped_initiative,
            Some(&skipped_version),
            std::slice::from_ref(&plan_c.0),
        )
        .unwrap();
    assert_eq!(skipped.status, "passed");
    assert_eq!(skipped.progress.total, 2);
    let keys = skipped
        .members
        .iter()
        .map(|member| member.member_key.clone())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        keys,
        [plan_a.0.clone(), plan_b.0.clone()].into_iter().collect()
    );
    assert!(!keys.contains(&plan_c.0));
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn checks_bind_the_requested_version_and_report_merge_conflicts() {
    let fixture = MaterialFixture::new();
    let plan_a = fixture.plan(
        "plan-a",
        "Plan A",
        documents(
            &[("domain/cap", added("Base promise", "keep the base promise"))],
            vec![context_document("domain")],
        ),
    );
    let plan_b = fixture.plan(
        "plan-b",
        "Plan B",
        documents(
            &[("domain/cap", modified("Base promise", "keep branch B"))],
            Vec::new(),
        ),
    );
    let plan_c = fixture.plan(
        "plan-c",
        "Plan C",
        documents(
            &[("domain/cap", modified("Base promise", "keep branch C"))],
            Vec::new(),
        ),
    );
    let (initiative, first) = fixture.draft(
        "draft-conflict",
        &[
            plan_member(&plan_a, &[]),
            plan_member(&plan_b, &[&plan_a.0]),
            plan_member(&plan_c, &[&plan_a.0]),
        ],
    );
    let check = fixture.evaluate(&initiative, Some(&first), &[]).unwrap();
    assert_eq!(check.status, "conflict");
    assert_eq!(check.version_id, first);
    assert_eq!(
        check.diagnostics[0]["reason"],
        "initiative-predecessor-spec-conflict"
    );
    let conflicts = check.diagnostics[0]["conflicts"].as_array().unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0]["targetKind"], "requirement");
    assert_eq!(conflicts[0]["capability"], "domain/cap");
    assert_eq!(conflicts[0]["requirement"], "Base promise");
    let conflicted = check
        .members
        .iter()
        .filter(|member| member.status == "conflict")
        .map(|member| member.member_key.clone())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        conflicted,
        [plan_b.0.clone(), plan_c.0.clone()].into_iter().collect()
    );

    let second = fixture.update("trim", &initiative, &[plan_member(&plan_a, &[])]);
    let latest = fixture.evaluate(&initiative, None, &[]).unwrap();
    assert_eq!(latest.status, "passed");
    assert_eq!(latest.version_id, second);
    assert_eq!(latest.members.len(), 1);

    let old = fixture.evaluate(&initiative, Some(&first), &[]).unwrap();
    assert_eq!(old.status, "conflict");
    assert_eq!(old.version_id, first);
    assert_ne!(old.check_id, latest.check_id);
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn resubmitting_a_predecessor_forces_the_successor_to_recheck() {
    let fixture = MaterialFixture::new();
    let (initiative, _) = fixture.draft("draft-stale", &[]);
    let plan_a = fixture.admit(
        "plan-a",
        None,
        "Plan A",
        documents(
            &[("domain/cap", added("Base promise", "keep the base promise"))],
            vec![context_document("domain")],
        ),
        &initiative,
        &[],
        "a1",
    );
    let plan_b = fixture.admit(
        "plan-b",
        None,
        "Plan B",
        documents(
            &[("domain/cap", modified("Base promise", "keep branch B"))],
            Vec::new(),
        ),
        &initiative,
        std::slice::from_ref(&plan_a.0),
        "b1",
    );
    let first = fixture.evaluate(&initiative, None, &[]).unwrap();
    assert_eq!(first.status, "passed");
    assert!(first.members.iter().all(|member| member.status == "passed"));

    let second_plan_a = fixture.admit(
        "plan-a-v2",
        Some(&plan_a.0),
        "Plan A v2",
        documents(
            &[("domain/cap", added("Other promise", "keep another promise"))],
            vec![context_document("domain")],
        ),
        &initiative,
        &[],
        "a2",
    );
    assert_eq!(second_plan_a.0, plan_a.0);
    let second = fixture.evaluate(&initiative, None, &[]).unwrap();
    assert_eq!(second.status, "conflict");
    assert_ne!(second.version_id, first.version_id);
    assert_eq!(
        second.diagnostics[0]["reason"],
        "initiative-predecessor-apply-failed"
    );
    let member_b = second
        .members
        .iter()
        .find(|member| member.member_key == plan_b.0)
        .unwrap();
    assert_eq!(member_b.status, "conflict");
    assert!(!member_b.reused);
}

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
