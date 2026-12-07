#![cfg(test)]
use super::super::*;
use super::*;
use crate::session::{
    DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission, SessionStore,
};
use std::path::PathBuf;

struct Fixture {
    _directory: tempfile::TempDir,
    database: PathBuf,
    project: ProjectId,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("project.sqlite3");
        let project = ProjectId::from("project:admission".to_owned());
        SessionStore::create_project_database(&database, &project, &SessionStore::default())
            .unwrap();
        Self {
            _directory: directory,
            database,
            project,
        }
    }

    fn initiative(&self) -> InitiativePlanRepository {
        InitiativePlanRepository::open(&self.database, &self.project).unwrap()
    }

    fn plans(&self) -> DefinitionPlanRepository {
        DefinitionPlanRepository::open(&self.database, &self.project).unwrap()
    }

    fn draft(&self) -> InitiativePlanDraft {
        self.initiative()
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
            .unwrap()
    }

    fn current(&self, initiative: &str) -> InitiativePlanVersion {
        self.initiative()
            .read_draft(initiative, None)
            .unwrap()
            .current
            .unwrap()
    }

    fn publish(
        &self,
        request: &str,
        title: &str,
        admission: Option<InitiativeMemberAdmission<'_>>,
    ) -> Result<crate::session::ProjectPlanVersion, crate::project_storage::ProjectStorageError>
    {
        self.publish_target(request, title, None, admission)
    }

    fn publish_edit(
        &self,
        request: &str,
        plan: &str,
        title: &str,
        admission: Option<InitiativeMemberAdmission<'_>>,
    ) -> Result<crate::session::ProjectPlanVersion, crate::project_storage::ProjectStorageError>
    {
        self.publish_target(request, title, Some(plan), admission)
    }

    fn publish_target(
        &self,
        request: &str,
        title: &str,
        target: Option<&str>,
        admission: Option<InitiativeMemberAdmission<'_>>,
    ) -> Result<crate::session::ProjectPlanVersion, crate::project_storage::ProjectStorageError>
    {
        let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
            "version": 1,
            "locale": "en-US",
            "title": title,
            "description": format!("{title} intent"),
            "documents": {"proposal": "P", "design": "D", "tasks": "T", "specs": []}
        }))
        .unwrap();
        self.plans().publish_project_submission_with_initiative(
            ProjectPlanSubmission {
                request_id: request,
                target,
                review: &review,
                material_commit: "commit:base",
                source_ref: "refs/heads/main",
                source_session: None,
                source_turn: None,
            },
            admission,
            || Ok(()),
            |_, _| {},
        )
    }
}

fn basis(
    initiative: &str,
    version: &str,
    predecessors: &[&str],
    tag: &str,
) -> InitiativeMemberBasis {
    InitiativeMemberBasis {
        initiative_id: initiative.to_owned(),
        version_id: version.to_owned(),
        destination_ref: "refs/heads/main".to_owned(),
        base_commit: "commit:base".to_owned(),
        direct_predecessors: predecessors.iter().map(|item| (*item).to_owned()).collect(),
        fingerprint: format!("sha256:{tag}"),
    }
}

#[test]
fn member_submission_commits_the_plan_member_and_basis_together() {
    let fixture = Fixture::new();
    let draft = fixture.draft();
    let initiative = draft.initiative_id.clone();
    let version = draft.current.as_ref().unwrap().version_id.clone();
    let basis_a = basis(&initiative, &version, &[], "a");
    let plan_a = fixture
        .publish(
            "plan-a",
            "Plan A",
            Some(InitiativeMemberAdmission {
                initiative_plan_id: &initiative,
                direct_predecessors: &[],
                basis: &basis_a,
            }),
        )
        .unwrap();
    let current = fixture.current(&initiative);
    assert_eq!(current.members.len(), 1);
    assert_eq!(current.members[0].member.key(), plan_a.plan_id);

    let basis_b = basis(&initiative, &current.version_id, &[&plan_a.plan_id], "b");
    let plan_b = fixture
        .publish(
            "plan-b",
            "Plan B",
            Some(InitiativeMemberAdmission {
                initiative_plan_id: &initiative,
                direct_predecessors: std::slice::from_ref(&plan_a.plan_id),
                basis: &basis_b,
            }),
        )
        .unwrap();
    let current = fixture.current(&initiative);
    assert_eq!(current.members.len(), 2);
    let member_b = current
        .members
        .iter()
        .find(|member| member.member.key() == plan_b.plan_id)
        .unwrap();
    assert_eq!(member_b.depends_on, vec![plan_a.plan_id.clone()]);
    assert_eq!(
        member_basis(
            &crate::project_storage::ProjectDatabase::open(&fixture.database, &fixture.project)
                .unwrap(),
            &current.version_id,
            &plan_b.plan_id,
        )
        .unwrap(),
        Some(basis_b.clone())
    );
    let bases = fixture
        .initiative()
        .member_bases(&current.version_id)
        .unwrap();
    assert_eq!(bases.get(&plan_a.plan_id), Some(&basis_a.fingerprint));
    assert_eq!(bases.get(&plan_b.plan_id), Some(&basis_b.fingerprint));

    let missing_basis = basis(&initiative, &current.version_id, &["plan:missing"], "c");
    let missing = fixture
        .publish(
            "plan-c",
            "Plan C",
            Some(InitiativeMemberAdmission {
                initiative_plan_id: &initiative,
                direct_predecessors: &["plan:missing".to_owned()],
                basis: &missing_basis,
            }),
        )
        .unwrap_err();
    assert!(format!("{missing}").contains("predecessor"));
    assert!(
        fixture
            .plans()
            .replay_project_submission(
                "plan-c",
                None,
                &serde_json::from_value(serde_json::json!({
                    "version": 1, "locale": "en-US", "title": "Plan C",
                    "description": "Plan C intent",
                    "documents": {"proposal": "P", "design": "D", "tasks": "T", "specs": []}
                }))
                .unwrap()
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(fixture.current(&initiative).members.len(), 2);

    let retry_basis = basis(
        &initiative,
        &fixture.current(&initiative).version_id,
        &[&plan_b.plan_id],
        "c2",
    );
    let plan_c = fixture
        .publish(
            "plan-c",
            "Plan C",
            Some(InitiativeMemberAdmission {
                initiative_plan_id: &initiative,
                direct_predecessors: std::slice::from_ref(&plan_b.plan_id),
                basis: &retry_basis,
            }),
        )
        .unwrap();
    let latest = fixture.current(&initiative);
    assert_eq!(latest.members.len(), 3);
    assert_eq!(plan_c.sequence, 1);
    let bases = fixture
        .initiative()
        .member_bases(&latest.version_id)
        .unwrap();
    assert_eq!(bases.len(), 3);
    assert_eq!(bases.get(&plan_c.plan_id), Some(&retry_basis.fingerprint));

    let replay = fixture
        .publish(
            "plan-b",
            "Plan B",
            Some(InitiativeMemberAdmission {
                initiative_plan_id: &initiative,
                direct_predecessors: std::slice::from_ref(&plan_a.plan_id),
                basis: &basis_b,
            }),
        )
        .unwrap();
    assert_eq!(replay.version_id, plan_b.version_id);
    assert_eq!(fixture.current(&initiative).members.len(), 3);
    let receipt = fixture
        .initiative()
        .member_registration(&initiative, &replay.plan_id, &replay.version_id)
        .unwrap();
    assert_ne!(receipt.initiative_plan_version_id, latest.version_id);
    assert_eq!(receipt.basis, basis_b);
    assert_eq!(
        receipt.direct_predecessors,
        vec![InitiativeMemberRef::Plan {
            plan_id: plan_a.plan_id,
            version_id: plan_a.version_id,
        }]
    );
}

#[test]
fn resubmitting_a_predecessor_drops_stale_successor_bases() {
    let fixture = Fixture::new();
    let draft = fixture.draft();
    let initiative = draft.initiative_id.clone();
    let basis_a1 = basis(
        &initiative,
        &draft.current.as_ref().unwrap().version_id,
        &[],
        "a1",
    );
    let plan_a = fixture
        .publish(
            "plan-a",
            "Plan A",
            Some(InitiativeMemberAdmission {
                initiative_plan_id: &initiative,
                direct_predecessors: &[],
                basis: &basis_a1,
            }),
        )
        .unwrap();
    let current = fixture.current(&initiative);
    let basis_b = basis(&initiative, &current.version_id, &[&plan_a.plan_id], "b1");
    let plan_b = fixture
        .publish(
            "plan-b",
            "Plan B",
            Some(InitiativeMemberAdmission {
                initiative_plan_id: &initiative,
                direct_predecessors: std::slice::from_ref(&plan_a.plan_id),
                basis: &basis_b,
            }),
        )
        .unwrap();
    let current = fixture.current(&initiative);
    let bases = fixture
        .initiative()
        .member_bases(&current.version_id)
        .unwrap();
    assert_eq!(bases.get(&plan_a.plan_id), Some(&basis_a1.fingerprint));
    assert_eq!(bases.get(&plan_b.plan_id), Some(&basis_b.fingerprint));

    let basis_a2 = basis(&initiative, &current.version_id, &[], "a2");
    let plan_a2 = fixture
        .publish_edit(
            "plan-a-v2",
            &plan_a.plan_id,
            "Plan A v2",
            Some(InitiativeMemberAdmission {
                initiative_plan_id: &initiative,
                direct_predecessors: &[],
                basis: &basis_a2,
            }),
        )
        .unwrap();
    assert_eq!(plan_a2.plan_id, plan_a.plan_id);
    let latest = fixture.current(&initiative);
    let bases = fixture
        .initiative()
        .member_bases(&latest.version_id)
        .unwrap();
    assert_eq!(bases.get(&plan_a.plan_id), Some(&basis_a2.fingerprint));
    assert!(!bases.contains_key(&plan_b.plan_id));
    let member_a = latest
        .members
        .iter()
        .find(|member| member.member.key() == plan_a.plan_id)
        .unwrap();
    assert_eq!(member_a.depends_on, Vec::<String>::new());
    let member_b = latest
        .members
        .iter()
        .find(|member| member.member.key() == plan_b.plan_id)
        .unwrap();
    assert_eq!(member_b.depends_on, vec![plan_a.plan_id.clone()]);
}
