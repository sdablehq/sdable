#![cfg(test)]
use super::*;
use crate::commands::definition_materials::temporary::MaterialContext;
use crate::commands::definition_materials::{DirectSteps, validate_with_steps};
use crate::commands::trial_archive::archive_and_read_back;
use sdable_core::authority::{
    DefinitionContextDocument, DefinitionDocuments, DefinitionSpecDocument,
};
use sdable_core::initiative_plan::{
    InitiativeMemberInput, InitiativeMemberRequest, InitiativePlanCreate, InitiativePlanRepository,
    InitiativePlanTarget,
};
use sdable_core::session::{
    DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission, SessionStore,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Fixture {
    directory: tempfile::TempDir,
    database: PathBuf,
    project: ProjectId,
    base: String,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        git(root, &["init", "-b", "main"]);
        git(root, &["config", "user.name", "Predecessor sync test"]);
        git(
            root,
            &["config", "user.email", "predecessor-sync@example.invalid"],
        );
        fs::write(root.join(".gitignore"), ".sdable/\n").unwrap();
        fs::create_dir_all(root.join("openspec/specs")).unwrap();
        fs::write(
            root.join("openspec/config.yaml"),
            "schema: sdable-schema-v1\n",
        )
        .unwrap();
        git(root, &["add", ".gitignore", "openspec"]);
        git(root, &["commit", "-m", "fixed material"]);
        let base = git(root, &["rev-parse", "HEAD"]);
        fs::create_dir_all(root.join(".sdable/data")).unwrap();
        let database = root.join(".sdable/data/project.sqlite3");
        let project = ProjectId::from("project:predecessor-sync".to_owned());
        SessionStore::create_project_database(&database, &project, &SessionStore::default())
            .unwrap();
        Self {
            directory,
            database,
            project,
            base,
        }
    }

    fn root(&self) -> &Path {
        self.directory.path()
    }

    fn plan(&self, request: &str, title: &str, documents: DefinitionDocuments) -> (String, String) {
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

    fn draft(&self, request: &str, members: &[InitiativeMemberRequest]) -> String {
        InitiativePlanRepository::open(&self.database, &self.project)
            .unwrap()
            .create_draft(InitiativePlanCreate {
                request_id: request,
                title: "Initiative",
                description: "Predecessor baseline",
                target: &InitiativePlanTarget::Create,
                destination_ref: "refs/heads/main",
                base_commit: &self.base,
                members,
                source_session: None,
            })
            .unwrap()
            .initiative_id
    }

    fn baseline(
        &self,
        initiative: &str,
        predecessors: &[String],
    ) -> Result<serde_json::Value, ErrorInput> {
        let git = crate::git::test_session();
        let resources =
            PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES"));
        let node = PathBuf::from(std::env::var("SDABLE_TEST_NODE").expect("SDABLE_TEST_NODE"));
        read_baseline(
            &BaselineInputs {
                git: &git,
                source: self.root(),
                database: &self.database,
                project: &self.project,
                resources: &resources,
                node: Some(&node),
            },
            initiative,
            predecessors,
        )
    }
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(root)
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

fn context_document(name: &str) -> DefinitionContextDocument {
    DefinitionContextDocument {
        context: "domain".to_owned(),
        content: format!("name: {name}\nowns: Predecessor material\nboundary: Test material\n"),
    }
}

fn documents(
    specs: &[(&str, String)],
    contexts: Vec<DefinitionContextDocument>,
) -> DefinitionDocuments {
    DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts,
        proposal: "## Why\n\nPredecessor material.\n\n## What Changes\n\n- Apply the delta.\n"
            .to_owned(),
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
        "## ADDED Requirements\n\n### Requirement: {requirement}\n\nThe system SHALL {promise}.\n\n#### Scenario: {requirement}\n\n- **WHEN** the predecessor is read\n- **THEN** the {promise} holds\n"
    )
}

fn modified(requirement: &str, promise: &str) -> String {
    format!(
        "## MODIFIED Requirements\n\n### Requirement: {requirement}\n\nThe system SHALL {promise}.\n\n#### Scenario: {requirement}\n\n- **WHEN** the predecessor is read\n- **THEN** the {promise} holds\n"
    )
}

fn member(plan: &(String, String), depends_on: &[&str]) -> InitiativeMemberRequest {
    InitiativeMemberRequest {
        member: InitiativeMemberInput::Plan {
            plan_id: plan.0.clone(),
            version_id: plan.1.clone(),
        },
        depends_on: depends_on
            .iter()
            .map(|dependency| (*dependency).to_owned())
            .collect(),
    }
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn chain_predecessors_compose_the_complete_requirement() {
    let fixture = Fixture::new();
    let plan_a = fixture.plan(
        "plan-a",
        "Plan A",
        documents(
            &[(
                "domain/cap",
                added("Base promise", "keep the original promise"),
            )],
            vec![context_document("domain")],
        ),
    );
    let plan_b = fixture.plan(
        "plan-b",
        "Plan B",
        documents(
            &[(
                "domain/cap",
                modified("Base promise", "keep the reviewed promise"),
            )],
            Vec::new(),
        ),
    );
    let plan_c = fixture.plan("plan-c", "Plan C", documents(&[], Vec::new()));
    let initiative = fixture.draft(
        "draft-chain",
        &[
            member(&plan_a, &[]),
            member(&plan_b, &[&plan_a.0]),
            member(&plan_c, &[&plan_b.0]),
        ],
    );
    let baseline = fixture.baseline(&initiative, &[plan_b.0.clone()]).unwrap();
    let specs = baseline["specs"].as_array().unwrap();
    assert_eq!(specs.len(), 1);
    assert_eq!(specs[0]["capability"], "domain/cap");
    let content = specs[0]["content"].as_str().unwrap();
    assert!(content.contains("reviewed promise"), "{content}");
    assert!(!content.contains("original promise"), "{content}");
    let contexts = baseline["contexts"].as_array().unwrap();
    assert_eq!(contexts.len(), 1);
    assert_eq!(contexts[0]["context"], "domain");
    assert!(
        contexts[0]["content"]
            .as_str()
            .unwrap()
            .contains("name: domain")
    );
    assert_eq!(baseline["baseCommit"], fixture.base);
    assert_eq!(baseline["destinationRef"], "refs/heads/main");
    assert!(
        baseline["fingerprint"]
            .as_str()
            .unwrap()
            .starts_with("sha256:")
    );
    let members = baseline["members"].as_array().unwrap();
    assert_eq!(members.len(), 2);
    assert!(members.iter().all(|member| member["applied"] == true));
    assert_eq!(
        fs::read_dir(fixture.root().join("openspec/specs"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(
        git(fixture.root(), &["rev-parse", "refs/heads/main"]),
        fixture.base
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn branches_merge_their_own_ancestors_once() {
    let fixture = Fixture::new();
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
            &[(
                "domain/cap",
                added("Branch promise", "keep the branch promise"),
            )],
            Vec::new(),
        ),
    );
    let plan_c = fixture.plan(
        "plan-c",
        "Plan C",
        documents(
            &[(
                "domain/cap",
                added("Other promise", "keep the other promise"),
            )],
            Vec::new(),
        ),
    );
    let initiative = fixture.draft(
        "draft-diamond",
        &[
            member(&plan_a, &[]),
            member(&plan_b, &[&plan_a.0]),
            member(&plan_c, &[&plan_a.0]),
        ],
    );
    let baseline = fixture
        .baseline(&initiative, &[plan_b.0.clone(), plan_c.0.clone()])
        .unwrap();
    let content = baseline["specs"][0]["content"].as_str().unwrap();
    assert!(content.contains("Base promise"), "{content}");
    assert!(content.contains("Branch promise"), "{content}");
    assert!(content.contains("Other promise"), "{content}");
    let members = baseline["members"].as_array().unwrap();
    assert_eq!(members.len(), 3);
    assert!(members.iter().all(|member| member["applied"] == true));
    assert_eq!(
        git(fixture.root(), &["rev-parse", "refs/heads/main"]),
        fixture.base
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn parallel_requirement_writes_report_the_conflicting_branches() {
    let fixture = Fixture::new();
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
    let initiative = fixture.draft(
        "draft-conflict",
        &[
            member(&plan_a, &[]),
            member(&plan_b, &[&plan_a.0]),
            member(&plan_c, &[&plan_a.0]),
        ],
    );
    let error = fixture
        .baseline(&initiative, &[plan_b.0.clone(), plan_c.0.clone()])
        .unwrap_err();
    assert!(error.is_rejection(), "{error:?}");
    let rejection = error
        .find_source::<sdable_core::error::OperationRejection>()
        .unwrap();
    let data = rejection.data.as_ref().unwrap();
    assert_eq!(data["reason"], "initiative-predecessor-spec-conflict");
    let conflicts = data["conflicts"].as_array().unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0]["stage"], "merge");
    assert_eq!(conflicts[0]["targetKind"], "requirement");
    assert_eq!(conflicts[0]["capability"], "domain/cap");
    assert_eq!(conflicts[0]["requirement"], "Base promise");
    let branches = conflicts[0]["branches"].as_array().unwrap();
    assert_eq!(branches.len(), 2);
    let versions = branches
        .iter()
        .map(|branch| branch["versionId"].as_str().unwrap().to_owned())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        versions,
        [plan_b.1.clone(), plan_c.1.clone()]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
    );
    assert_eq!(
        fs::read_dir(fixture.root().join("openspec/specs"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(
        git(fixture.root(), &["rev-parse", "refs/heads/main"]),
        fixture.base
    );
    let again = fixture
        .baseline(&initiative, &[plan_b.0.clone(), plan_c.0.clone()])
        .unwrap_err();
    let again_rejection = again
        .find_source::<sdable_core::error::OperationRejection>()
        .unwrap();
    let again_data = again_rejection.data.as_ref().unwrap();
    assert_eq!(again_data["reason"], data["reason"]);
    assert_eq!(again_data["conflicts"], data["conflicts"]);
}

fn review(title: &str, documents: DefinitionDocuments) -> DefinitionReviewBundle {
    DefinitionReviewBundle {
        legacy_scope: None,
        version: 1,
        locale: "en-US".to_owned(),
        title: Some(title.to_owned()),
        destination_ref: None,
        description: format!("{title} intent"),
        documents,
        schema_binding: None,
    }
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn member_baseline_resolves_a_predecessor_requirement_for_the_submission() {
    let fixture = Fixture::new();
    let plan_a = fixture.plan(
        "plan-a",
        "Plan A",
        documents(
            &[(
                "domain/cap",
                added("Base promise", "keep the original promise"),
            )],
            vec![context_document("domain")],
        ),
    );
    let initiative = fixture.draft("draft-member", &[member(&plan_a, &[])]);
    let review_b = review(
        "Plan B",
        documents(
            &[(
                "domain/cap",
                modified("Base promise", "keep the reviewed promise"),
            )],
            Vec::new(),
        ),
    );
    let resources =
        PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES"));
    let node = PathBuf::from(std::env::var("SDABLE_TEST_NODE").expect("SDABLE_TEST_NODE"));
    let git = crate::git::test_session();
    let submit = |predecessors: &[String]| {
        let request = uuid::Uuid::new_v4().to_string();
        let owner = format!("member-submission:{request}");
        let context = MaterialContext {
            on_started: None,
            project_id: &fixture.project,
            change_id: None,
            database_path: &fixture.database,
            owner: &owner,
            request_id: &request,
        };
        super::super::definition_materials::temporary::with_material(
            &git,
            fixture.root(),
            &context,
            &fixture.base,
            "refs/heads/main",
            |_git, workspace, executor| {
                compose_member_baseline(
                    &BaselineInputs {
                        git: &git,
                        source: fixture.root(),
                        database: &fixture.database,
                        project: &fixture.project,
                        resources: &resources,
                        node: Some(&node),
                    },
                    InitiativePlanRepository::open(&fixture.database, &fixture.project)
                        .and_then(|repository| {
                            repository.read_predecessors(&initiative, predecessors)
                        })
                        .map_err(ErrorInput::source)?,
                    workspace,
                    executor,
                )?;
                validate_with_steps(
                    executor,
                    workspace,
                    &resources,
                    Some(&node),
                    "member-submission",
                    "Plan B",
                    &review_b,
                    &DirectSteps,
                    None,
                )?;
                archive_and_read_back(
                    executor,
                    workspace,
                    &resources,
                    Some(&node),
                    "member-submission",
                    &["domain/cap".to_owned()],
                    &[],
                )?;
                let requirement =
                    std::fs::read_to_string(workspace.join("openspec/specs/domain/cap/spec.md"))
                        .map_err(ErrorInput::from)?;
                assert!(
                    requirement.contains("keep the reviewed promise"),
                    "{requirement}"
                );
                assert!(
                    !requirement.contains("keep the original promise"),
                    "{requirement}"
                );
                Ok(())
            },
        )
    };
    submit(std::slice::from_ref(&plan_a.0)).unwrap();
    let error = submit(&[]).unwrap_err();
    assert!(
        format!("{error:?}").contains("target spec does not exist"),
        "{error:?}"
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn identical_inputs_replay_the_same_complete_baseline() {
    let fixture = Fixture::new();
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
            &[(
                "domain/cap",
                modified("Base promise", "keep the replayed promise"),
            )],
            Vec::new(),
        ),
    );
    let initiative = fixture.draft(
        "draft-replay",
        &[member(&plan_a, &[]), member(&plan_b, &[&plan_a.0])],
    );
    let first = fixture.baseline(&initiative, &[plan_b.0.clone()]).unwrap();
    let second = fixture.baseline(&initiative, &[plan_b.0.clone()]).unwrap();
    assert_eq!(first["specs"], second["specs"]);
    assert_eq!(first["contexts"], second["contexts"]);
    assert_eq!(first["fingerprint"], second["fingerprint"]);
    assert_eq!(
        git(fixture.root(), &["rev-parse", "refs/heads/main"]),
        fixture.base
    );
    assert_eq!(git(fixture.root(), &["status", "--porcelain"]), "");
}
