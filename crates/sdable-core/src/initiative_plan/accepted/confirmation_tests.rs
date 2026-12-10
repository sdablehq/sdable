#![cfg(test)]
use super::*;

#[test]
fn revision_requires_an_established_target_and_creation_closes_after_confirmation() {
    let fixture = Fixture::new("revision-target");
    let repository = fixture.repository();
    let missing = repository
        .create_draft(InitiativePlanCreate {
            request_id: "missing-target",
            title: "Goal",
            description: "Goal",
            target: &InitiativePlanTarget::Revise {
                initiative_id: "initiative:missing".into(),
            },
            destination_ref: "refs/heads/main",
            base_commit: "commit:base",
            members: &[],
            source_session: None,
        })
        .unwrap_err();
    assert!(format!("{missing}").contains("unavailable"));
    let original = fixture.create("create", &InitiativePlanTarget::Create, &[]);
    let revise = || {
        repository.create_draft(InitiativePlanCreate {
            request_id: "revision",
            title: "Goal revision",
            description: "Goal revision",
            target: &InitiativePlanTarget::Revise {
                initiative_id: original.initiative_id.clone(),
            },
            destination_ref: "refs/heads/main",
            base_commit: "commit:revision",
            members: &[],
            source_session: None,
        })
    };
    assert!(format!("{}", revise().unwrap_err()).contains("unavailable"));
    let version = original.current.as_ref().unwrap();
    let confirm = || {
        repository.confirm_initiative(InitiativeConfirmation {
            command_id: "confirm-original",
            initiative_plan_id: &original.initiative_id,
            version_id: &version.version_id,
            fingerprint: &version.fingerprint,
            resolved: &[],
            skipped: &[],
        })
    };
    let accepted = confirm().unwrap();
    let edit = repository.update_draft(InitiativePlanUpdate {
        request_id: "edit-confirmed-create",
        initiative_id: &original.initiative_id,
        title: "New title",
        description: "",
        members: &[],
    });
    assert!(format!("{}", edit.unwrap_err()).contains("already confirmed"));
    assert_eq!(confirm().unwrap(), accepted);
    let revision = revise().unwrap();
    assert_eq!(
        revision.target,
        InitiativePlanTarget::Revise {
            initiative_id: original.initiative_id
        }
    );
    assert_eq!(revision.base_commit, "commit:revision");
}

#[test]
fn confirmation_rejects_a_superseded_candidate_before_creating_the_group() {
    let fixture = Fixture::new("superseded");
    let draft = fixture.create("create", &InitiativePlanTarget::Create, &[]);
    let old = draft.current.unwrap();
    let current = fixture.update("new-version", &draft.initiative_id, &[]);
    let repository = fixture.repository();
    assert!(
        repository
            .current_confirmation_candidate(&draft.initiative_id, &old.version_id, &old.fingerprint)
            .is_err()
    );
    assert!(
        repository
            .confirm_initiative(InitiativeConfirmation {
                command_id: "stale-confirm",
                initiative_plan_id: &draft.initiative_id,
                version_id: &old.version_id,
                fingerprint: &old.fingerprint,
                resolved: &[],
                skipped: &[],
            })
            .is_err()
    );
    assert!(
        repository
            .replayed_initiative_command("stale-confirm")
            .unwrap()
            .is_none()
    );
    assert!(
        repository
            .current_confirmation_candidate(
                &draft.initiative_id,
                &current.version_id,
                &current.fingerprint
            )
            .is_ok()
    );
}

#[test]
fn a_member_admitted_by_the_group_command_is_not_an_individual_conflict() {
    let fixture = Fixture::new("member-command");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let draft = fixture.create(
        "member-group",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan_a, &[])],
    );
    let version = draft.current.as_ref().unwrap();
    let plans = DefinitionPlanRepository::open(&fixture.database, &fixture.project).unwrap();
    let plan_version = plans.project_plan_version(&plan_a.1).unwrap().unwrap();
    let group = "member-group-confirm";
    let member_command = crate::session::ProjectPlanConfirmation::member_command(group, &plan_a.0);
    let admitted = plans
        .admit_initiative_member_confirmation(
            &plan_a.0,
            &plan_a.1,
            &plan_version.fingerprint,
            &member_command,
        )
        .unwrap();
    assert!(admitted.change_id.is_none());
    let replayed = plans
        .admit_initiative_member_confirmation(
            &plan_a.0,
            &plan_a.1,
            &plan_version.fingerprint,
            &member_command,
        )
        .unwrap();
    assert_eq!(replayed.command_id, admitted.command_id);
    assert_eq!(replayed.version.version_id, admitted.version.version_id);
    assert!(
        plans
            .admit_initiative_member_confirmation(
                &plan_a.0,
                &plan_a.1,
                &plan_version.fingerprint,
                "initiative-plan-save:other:plan-a",
            )
            .is_err()
    );
    let change = fixture.change("member-change", "Plan A");
    let accepted = fixture.confirm(
        group,
        &draft,
        &[(plan_a.0.clone(), change.as_str().to_owned())],
    );
    assert_eq!(accepted.mappings[0].change_id, change.as_str());

    let other = fixture.create(
        "other-group",
        &InitiativePlanTarget::Create,
        &[plan_member(&plan_a, &[])],
    );
    let other_version = other.current.as_ref().unwrap();
    let conflict = fixture
        .repository()
        .confirm_initiative(InitiativeConfirmation {
            command_id: "other-group-confirm",
            initiative_plan_id: &other.initiative_id,
            version_id: &other_version.version_id,
            fingerprint: &other_version.fingerprint,
            resolved: &[InitiativeConfirmationMember {
                member_key: plan_a.0.clone(),
                change_id: change.as_str().to_owned(),
            }],
            skipped: &[],
        })
        .unwrap_err();
    assert!(
        format!("{conflict:?}").contains("already admitted for individual confirmation"),
        "{conflict:?}"
    );
}

#[test]
fn confirmation_records_members_mappings_and_replays() {
    let fixture = Fixture::new("confirm");
    let plan_a = fixture.plan("plan-a", "Plan A");
    let change_b = fixture.change("change-b", "Change B");
    let draft = fixture.create(
        "create",
        &InitiativePlanTarget::Create,
        &[
            plan_member(&plan_a, &[]),
            change_member(&change_b, &[&plan_a.0]),
        ],
    );
    let created_c = fixture.change("change-c", "Created C");
    let resolved = vec![
        (plan_a.0.clone(), created_c.as_str().to_owned()),
        (change_b.as_str().to_owned(), change_b.as_str().to_owned()),
    ];
    let previous =
        SessionStore::read_project_snapshot(&fixture.database, &fixture.project).unwrap();
    let mut sessions = previous.clone();
    let session = sessions
        .open_global_session(
            &fixture.project,
            crate::session::SessionSpace::Changes,
            "codex".into(),
            "review".into(),
        )
        .unwrap();
    sessions
        .persist_project_delta(&fixture.database, &fixture.project, &previous)
        .unwrap();
    fixture
        .repository()
        .link_session(&draft.initiative_id, session.id.as_str())
        .unwrap();
    let read_entry = || {
        AuthorityRepository::open_project(&fixture.database, &fixture.project)
            .unwrap()
            .project_plan_reader_entry(&fixture.project, session.id.as_str())
            .unwrap()
            .initiative_entries
    };
    assert!(!read_entry()[0].complete);
    let initiative = fixture.confirm("confirm", &draft, &resolved);
    assert!(read_entry()[0].complete);
    assert_eq!(initiative.initiative_id, draft.initiative_id);
    assert!(!initiative.abandoned);
    assert_eq!(initiative.mappings.len(), 1);
    assert_eq!(initiative.mappings[0].plan_id, plan_a.0);
    assert_eq!(
        initiative.mappings[0].change_id,
        created_c.as_str().to_owned()
    );
    assert_eq!(initiative.versions.len(), 1);
    let member_b = initiative
        .members
        .iter()
        .find(|member| member.change_id == change_b.as_str())
        .unwrap();
    assert_eq!(member_b.depends_on, vec![created_c.as_str().to_owned()]);
    let current = initiative.current_version.as_ref().unwrap();
    assert_eq!(current.members, initiative.members);
    assert_eq!(
        current.draft_version_id,
        draft.current.as_ref().unwrap().version_id
    );

    let replayed = fixture.confirm("confirm", &draft, &resolved);
    assert_eq!(replayed, initiative);
    assert_eq!(
        fixture
            .repository()
            .read_initiative(&draft.initiative_id)
            .unwrap()
            .versions
            .len(),
        1
    );

    let revision_draft = fixture.create(
        "revision",
        &InitiativePlanTarget::Revise {
            initiative_id: draft.initiative_id.clone(),
        },
        &[change_member(&change_b, &[])],
    );
    fixture
        .repository()
        .link_session(&revision_draft.initiative_id, session.id.as_str())
        .unwrap();
    let pending = read_entry();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].initiative_id, draft.initiative_id);
    assert_eq!(pending[0].initiative_plan_id, revision_draft.initiative_id);
    assert!(!pending[0].complete);
    let revised = fixture.confirm(
        "confirm-revision",
        &revision_draft,
        &[(change_b.as_str().to_owned(), change_b.as_str().to_owned())],
    );
    assert!(read_entry()[0].complete);
    assert_eq!(revised.initiative_id, draft.initiative_id);
    assert_eq!(revised.versions.len(), 2);
    assert_eq!(revised.members, vec![accepted(change_b.as_str(), &[])]);
    assert_eq!(fixture.record(&created_c).stage, Stage::Draft);

    let plan_revision = fixture.create(
        "plan-revision",
        &InitiativePlanTarget::Revise {
            initiative_id: draft.initiative_id.clone(),
        },
        &[plan_member(&plan_a, &[])],
    );
    let remapped = fixture.confirm(
        "confirm-plan-revision",
        &plan_revision,
        &[(plan_a.0.clone(), created_c.as_str().to_owned())],
    );
    assert_eq!(remapped.mappings.len(), 1);
    assert_eq!(
        remapped.mappings[0].change_id,
        created_c.as_str().to_owned()
    );
    assert_eq!(remapped.members, vec![accepted(created_c.as_str(), &[])]);
}

#[test]
fn initiative_review_scope_uses_current_members_and_the_same_candidate_for_confirmation() {
    let fixture = Fixture::new("review-scope");
    let repository = fixture.repository();
    let previous =
        SessionStore::read_project_snapshot(&fixture.database, &fixture.project).unwrap();
    let mut sessions = previous.clone();
    let mut open = |title: &str| {
        sessions
            .open_global_session(
                &fixture.project,
                crate::session::SessionSpace::Changes,
                "codex".into(),
                title.into(),
            )
            .unwrap()
            .id
    };
    let a_session = open("A only");
    let first_session = open("first review");
    let second_session = open("second review");
    sessions
        .persist_project_delta(&fixture.database, &fixture.project, &previous)
        .unwrap();
    let a = fixture.plan("a", "Plan A");
    // Link the already registered Plan to its source reader. No initiative source
    // link exists for this session: its eligibility is solely through membership.
    DefinitionPlanRepository::open(&fixture.database, &fixture.project).unwrap()
        .publish_project_submission(ProjectPlanSubmission {
            request_id: "link-a", target: Some(&a.0),
            review: &serde_json::from_value(serde_json::json!({
                "version":1,"locale":"en-US","title":"Plan A","description":"Plan A intent",
                "documents":{"proposal":"Proposal","design":"Design","tasks":"Tasks","specs":[]},
            })).unwrap(),
            material_commit: "commit:fixture", source_ref: "refs/heads/main",
            source_session: Some(a_session.as_str()), source_turn: None,
        }, || Ok(()), |_, _| {}).unwrap();
    let b = fixture.change("b", "Member B");
    let draft = fixture.create(
        "draft",
        &InitiativePlanTarget::Create,
        &[plan_member(&a, &[]), change_member(&b, &[])],
    );
    repository
        .link_session(&draft.initiative_id, first_session.as_str())
        .unwrap();
    let entry = |session: &crate::session::SessionId| {
        AuthorityRepository::open_project(&fixture.database, &fixture.project)
            .unwrap()
            .project_plan_reader_entry(&fixture.project, session.as_str())
            .unwrap()
            .initiative_entries
    };
    assert_eq!(entry(&a_session).len(), 1);
    assert!(repository.membership_for_plan(&a.0).unwrap().is_some());
    let edited = fixture.update("remove-a", &draft.initiative_id, &[change_member(&b, &[])]);
    assert!(entry(&a_session).is_empty());
    assert!(repository.membership_for_plan(&a.0).unwrap().is_none());
    assert!(
        repository
            .review_sessions(&draft.initiative_id)
            .unwrap()
            .contains(&a_session.as_str().to_owned())
    );
    let mut draft = draft;
    draft.current = Some(edited);
    let accepted = fixture.confirm("accept", &draft, &[(b.as_str().into(), b.as_str().into())]);

    repository.abandon_draft(&draft.initiative_id).unwrap();
    assert!(entry(&first_session)[0].complete);
    assert!(entry(&second_session).is_empty());

    let target = InitiativePlanTarget::Revise {
        initiative_id: draft.initiative_id.clone(),
    };
    let first = fixture.create("first", &target, &[change_member(&b, &[])]);
    repository
        .link_session(&first.initiative_id, second_session.as_str())
        .unwrap();
    let old = first.current.unwrap();
    assert_eq!(entry(&first_session)[0].version_id, old.version_id);
    assert!(!entry(&first_session)[0].complete);
    let mut second = repository
        .create_draft(InitiativePlanCreate {
            request_id: "second",
            title: "Latest revision from another session",
            description: "Replace the current review material",
            target: &target,
            destination_ref: "refs/heads/main",
            base_commit: "commit:fixture",
            members: &[change_member(&b, &[])],
            source_session: None,
        })
        .unwrap();
    repository
        .link_session(&second.initiative_id, second_session.as_str())
        .unwrap();
    let new = second.current.take().unwrap();
    for session in [&first_session, &second_session] {
        let entries = entry(session);
        assert_eq!(entries[0].version_id, new.version_id);
        assert_eq!(entries[0].title, new.title);
        assert!(!entries[0].complete);
        let materials = repository.session_materials(session.as_str()).unwrap();
        assert!(
            materials
                .proposals
                .iter()
                .any(|proposal| proposal.initiative_id == second.initiative_id
                    && proposal.versions[0].version_id == new.version_id)
        );
    }
    assert!(
        repository
            .current_confirmation_candidate(&first.initiative_id, &old.version_id, &old.fingerprint)
            .is_err()
    );
    assert!(
        repository
            .current_confirmation_candidate(
                &second.initiative_id,
                &new.version_id,
                &new.fingerprint
            )
            .is_ok()
    );
    let original = draft.current.unwrap();
    assert_eq!(
        repository
            .confirmation_receipt(
                "accept",
                &draft.initiative_id,
                &original.version_id,
                &original.fingerprint
            )
            .unwrap(),
        Some(accepted)
    );

    second.current = Some(new);
    let updated = fixture.confirm("update", &second, &[(b.as_str().into(), b.as_str().into())]);
    let approved_version = updated.current_version.unwrap().version_id;
    for session in [&first_session, &second_session] {
        let entries = entry(session);
        assert_eq!(entries[0].version_id, approved_version);
        assert!(entries[0].complete);
    }

    repository
        .abandon_initiative(InitiativeAbandonment {
            command_id: "abandon",
            initiative_id: &draft.initiative_id,
            cleanup: None,
        })
        .unwrap();
    assert!(entry(&first_session).is_empty());
    assert!(entry(&second_session).is_empty());
}

#[test]
fn established_member_review_survives_draft_release_and_uses_the_active_graph() {
    let fixture = Fixture::new("established-review");
    let repository = fixture.repository();
    let previous =
        SessionStore::read_project_snapshot(&fixture.database, &fixture.project).unwrap();
    let mut sessions = previous.clone();
    let mut open = |title: &str| {
        sessions
            .open_global_session(
                &fixture.project,
                crate::session::SessionSpace::Changes,
                "codex".into(),
                title.into(),
            )
            .unwrap()
            .id
    };
    let origin = open("Origin");
    let member = open("Member");
    sessions
        .persist_project_delta(&fixture.database, &fixture.project, &previous)
        .unwrap();
    let plan = fixture.plan("a", "Plan A historical revision");
    let plans = DefinitionPlanRepository::open(&fixture.database, &fixture.project).unwrap();
    let latest_plan = plans.publish_project_submission(ProjectPlanSubmission {
        request_id: "new-version",
        target: Some(&plan.0),
        review: &serde_json::from_value(serde_json::json!({
            "version":1,"locale":"en-US","title":"Plan A current revision","description":"Updated",
            "documents":{"proposal":"Proposal","design":"Design","tasks":"Tasks","specs":[]},
        })).unwrap(),
        material_commit: "commit:new", source_ref: "refs/heads/main",
        source_session: Some(member.as_str()), source_turn: None,
    }, || Ok(()), |_, _| {}).unwrap();

    let a = fixture.change("a", "Plan A Change");
    let b = fixture.change("b", "Predecessor Change");
    let draft = fixture.create(
        "original",
        &InitiativePlanTarget::Create,
        &[change_member(&b, &[]), plan_member(&plan, &[b.as_str()])],
    );
    repository
        .link_session(&draft.initiative_id, origin.as_str())
        .unwrap();
    let accepted = fixture.confirm(
        "accept",
        &draft,
        &[
            (plan.0.clone(), a.as_str().into()),
            (b.as_str().into(), b.as_str().into()),
        ],
    );
    let approved = accepted.current_version.unwrap().version_id;
    repository.abandon_draft(&draft.initiative_id).unwrap();
    let authority = AuthorityRepository::open_project(&fixture.database, &fixture.project).unwrap();
    for session in [&origin, &member] {
        let entries = authority
            .project_plan_reader_entry(&fixture.project, session.as_str())
            .unwrap()
            .initiative_entries;
        assert_eq!(entries.len(), 1);
        assert!(entries[0].complete);
        assert_eq!(entries[0].version_id, approved);
    }
    let target = InitiativePlanTarget::Revise {
        initiative_id: draft.initiative_id.clone(),
    };
    let revision = fixture.create("revision", &target, &[change_member(&b, &[])]);
    repository
        .link_session(&revision.initiative_id, origin.as_str())
        .unwrap();
    let entries = authority
        .project_plan_reader_entry(&fixture.project, member.as_str())
        .unwrap()
        .initiative_entries;
    assert_eq!(entries[0].initiative_plan_id, revision.initiative_id);
    assert!(!entries[0].complete);
    let materials = repository.session_materials(member.as_str()).unwrap();
    let current = materials
        .proposals
        .iter()
        .find(|proposal| proposal.confirmed)
        .unwrap();
    let displayed = &current.versions[0];
    assert_eq!(displayed.version_id, approved);
    assert!(!displayed.can_confirm);
    let mapped = displayed
        .members
        .iter()
        .find(|member| member.member.key() == plan.0)
        .unwrap();
    assert_eq!(
        mapped.member,
        InitiativeMemberRef::Plan {
            plan_id: plan.0.clone(),
            version_id: plan.1.clone()
        }
    );
    assert_eq!(mapped.title.as_deref(), Some("Plan A historical revision"));
    assert_eq!(mapped.depends_on, [b.as_str()]);
    let attribution = repository.membership_for_plan(&plan.0).unwrap().unwrap();
    assert_eq!(attribution.kind, "initiative");
    assert_eq!(attribution.version_id.as_deref(), Some(approved.as_str()));
    let crate::session::ProjectPlanConfirmationRoute::Initiative(redirect) = plans
        .admit_project_plan_confirmation(
            &plan.0,
            &latest_plan.version_id,
            &latest_plan.fingerprint,
            "individual",
        )
        .unwrap()
    else {
        panic!("expected established initiative navigation");
    };
    assert_eq!(redirect, attribution);
    assert!(
        plans
            .project_plan_confirmation("individual")
            .unwrap()
            .is_none()
    );

    fixture.confirm(
        "revise",
        &revision,
        &[(b.as_str().into(), b.as_str().into())],
    );
    assert!(repository.membership_for_plan(&plan.0).unwrap().is_none());
    assert!(
        repository
            .session_materials(member.as_str())
            .unwrap()
            .initiatives
            .is_empty()
    );
    repository
        .abandon_initiative(InitiativeAbandonment {
            command_id: "abandon",
            initiative_id: &draft.initiative_id,
            cleanup: None,
        })
        .unwrap();
    assert!(
        authority
            .project_plan_reader_entry(&fixture.project, origin.as_str())
            .unwrap()
            .initiative_entries
            .is_empty()
    );
}
