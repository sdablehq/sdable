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
            None,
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
                .unwrap(),
                Some((&initiative, &["plan:missing".to_owned()])),
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(fixture.current(&initiative).version_id, current.version_id);
    let read_plan_b = || {
        fixture
            .plans()
            .latest_project_plan_version(&plan_b.plan_id)
            .unwrap()
            .unwrap()
    };
    let assert_original_b = || {
        let recorded = read_plan_b();
        assert_eq!(recorded.version_id, plan_b.version_id);
        assert_eq!(recorded.fingerprint, plan_b.fingerprint);
        assert_eq!(recorded.review, plan_b.review);
        let registration = fixture
            .initiative()
            .member_registration(&initiative, &plan_b.plan_id, &plan_b.version_id)
            .unwrap();
        assert_eq!(registration.initiative_plan_version_id, current.version_id);
        assert_eq!(registration.basis, basis_b);
    };
    assert_original_b();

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
    assert_original_b();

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
    let repo = fixture.plans();
    let replayed = repo
        .replay_project_submission(
            "plan-b",
            None,
            &plan_b.review,
            Some((&initiative, std::slice::from_ref(&plan_a.plan_id))),
        )
        .unwrap()
        .unwrap();
    assert_eq!(replayed.version.version_id, plan_b.version_id);
    assert_eq!(
        replayed.initiative_plan_id.as_deref(),
        Some(initiative.as_str())
    );
    for changed in [None, Some((initiative.as_str(), &[][..]))] {
        let conflict = repo
            .replay_project_submission("plan-b", None, &plan_b.review, changed)
            .unwrap_err();
        assert!(
            conflict
                .to_string()
                .contains("different content, target or initiative parameters")
        );
    }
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

#[test]
fn changed_predecessor_version_rejects_a_checked_edit_without_replacing_its_receipt() {
    let fixture = Fixture::new();
    let draft = fixture.draft();
    let initiative = &draft.initiative_id;
    let plan_a1 = fixture.publish("first-a", "A1", None).unwrap();
    let plan_a2 = fixture
        .publish_edit("second-a", &plan_a1.plan_id, "A2", None)
        .unwrap();
    let plan_b = fixture.publish("original-b", "Original B", None).unwrap();
    let replace_a = |request, a: &crate::session::ProjectPlanVersion| {
        fixture
            .initiative()
            .update_draft(InitiativePlanUpdate {
                request_id: request,
                initiative_id: initiative,
                title: "Initiative",
                description: "Goal",
                members: &[InitiativeMemberRequest {
                    member: InitiativeMemberInput::Plan {
                        plan_id: a.plan_id.clone(),
                        version_id: a.version_id.clone(),
                    },
                    depends_on: vec![],
                }],
            })
            .unwrap()
    };
    let checked = replace_a("choose-a1", &plan_a1);
    let predecessors = std::slice::from_ref(&plan_a1.plan_id);
    let old_basis = basis(
        initiative,
        &checked.version_id,
        &[&plan_a1.plan_id],
        "checked-a1",
    );
    let replacement = replace_a("choose-a2", &plan_a2);
    let attempt = |basis| {
        fixture.publish_edit(
            "edit-b",
            &plan_b.plan_id,
            "Revised B",
            Some(InitiativeMemberAdmission {
                initiative_plan_id: initiative,
                direct_predecessors: predecessors,
                basis,
            }),
        )
    };
    let error = crate::error::ErrorInput::source(attempt(&old_basis).unwrap_err());
    let rejection = error
        .find_source::<crate::error::OperationRejection>()
        .unwrap();
    assert_eq!(
        rejection.data.as_ref().unwrap()["reason"],
        "initiative-basis-stale"
    );
    assert_eq!(
        fixture.current(initiative).version_id,
        replacement.version_id
    );
    let repo = fixture.plans();
    let visible = repo.project_plan_versions(&plan_b.plan_id).unwrap().1;
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].version_id, plan_b.version_id);
    assert_eq!(visible[0].fingerprint, plan_b.fingerprint);
    let refreshed = basis(
        initiative,
        &replacement.version_id,
        &[&plan_a1.plan_id],
        "checked-a2",
    );
    let edit = attempt(&refreshed).unwrap();
    assert_eq!(edit.sequence, 2);
    let receipt = fixture
        .initiative()
        .member_registration(initiative, &edit.plan_id, &edit.version_id)
        .unwrap();
    assert_eq!(receipt.basis, refreshed);
    assert_eq!(
        receipt.direct_predecessors,
        [InitiativeMemberRef::Plan {
            plan_id: plan_a2.plan_id,
            version_id: plan_a2.version_id,
        }]
    );
}
