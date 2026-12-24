#![cfg(test)]
use super::*;
use sdable_core::initiative_plan::InitiativeConfirmation;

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
            legacy_scope: None,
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
            legacy_scope: None,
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
                None,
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
        references: Vec::new(),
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
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn canvas_check_reads_the_exact_unpublished_graph_without_replacing_plan_checks() {
    use sdable_core::initiative_plan::{InitiativeMember, InitiativeUpdate};

    let fixture = MaterialFixture::new();
    let (initiative_id, version_id) = fixture.draft("canvas", &[]);
    let plan_check = fixture
        .evaluate(&initiative_id, Some(&version_id), &[])
        .unwrap();
    let repository = InitiativePlanRepository::open(&fixture.database, &fixture.project).unwrap();
    let draft = repository
        .read_draft(&initiative_id, Some(&version_id))
        .unwrap()
        .current
        .unwrap();
    let initiative = repository
        .confirm_initiative(InitiativeConfirmation {
            command_id: "canvas-confirm",
            initiative_plan_id: &initiative_id,
            version_id: &version_id,
            fingerprint: &draft.fingerprint,
            resolved: &[],
            skipped: &[],
        })
        .unwrap();
    let a = create_change(&fixture.database, &fixture.project, "canvas-a", "A");
    let b = create_change(&fixture.database, &fixture.project, "canvas-b", "B");
    let original = vec![
        InitiativeMember {
            change_id: a.clone(),
            depends_on: vec![],
        },
        InitiativeMember {
            change_id: b,
            depends_on: vec![],
        },
    ];
    repository
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "canvas-initial",
            initiative_id: &initiative.initiative_id,
            title: &initiative.title,
            description: &initiative.description,
            members: &original,
        })
        .unwrap();
    let mut candidate = original.clone();
    candidate[1].depends_on = vec![a];

    let git = crate::git::test_session();
    let resources = std::path::PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").unwrap());
    let node = std::path::PathBuf::from(std::env::var("SDABLE_TEST_NODE").unwrap());
    let environment = checks::CheckEnvironment {
        git: &git,
        source: fixture.directory.path(),
        database: &fixture.database,
        project: &fixture.project,
        resources: &resources,
        node: Some(&node),
    };
    let check = |graph, read_only| {
        checks::candidate_with(&environment, &initiative.initiative_id, graph, read_only).unwrap()
    };
    assert!(check(&candidate, true).is_none());
    let result = check(&candidate, false).unwrap();
    assert_eq!(result.progress.total, 2);
    assert_eq!(check(&candidate, true).unwrap().check_id, result.check_id);
    assert!(check(&original, true).is_none());
    assert_eq!(
        repository.latest_check(&initiative_id).unwrap().unwrap(),
        plan_check
    );
    assert!(
        repository
            .read_initiative(&initiative.initiative_id)
            .unwrap()
            .members
            .iter()
            .all(|member| member.depends_on.is_empty())
    );
}
