#![cfg(test)]
use super::*;
use crate::{
    authority::DefinitionDocuments,
    orchestration::{Delegation, OperationState, POLICY},
};

fn qualify(authority: &mut AuthorityRepository, fixture: &Fixture, change: &ChangeId) {
    let documents = DefinitionDocuments {
        proposal: "Proposal".into(),
        design: "Design".into(),
        tasks: "Tasks".into(),
        files: Vec::new(),
        contexts: Vec::new(),
        specs: Vec::new(),
    };
    let fingerprint = crate::authority::definition_documents_fingerprint(&documents);
    authority
        .record_definition(
            &fixture.project,
            change,
            CommandId::from(format!("definition:{}", change.as_str())),
            fixture.record(change).revision,
            "refs/heads/main".into(),
            "head".into(),
            fingerprint,
            documents,
            Vec::new(),
            Vec::new(),
        )
        .unwrap();
}

fn done(authority: &AuthorityRepository, change: &ChangeId) {
    authority
        .db
        .execute(
            "UPDATE changes SET stage='Done' WHERE id=?1",
            [change.as_str()],
        )
        .unwrap();
    authority.db.execute(
        "INSERT INTO change_accept_progress(change_id,revision,command_id,failed,done,steps_json)
         VALUES(?1,1,?2,0,1,?3)",
        (
            change.as_str(),
            format!("accepted-{}", change.as_str()),
            serde_json::json!([{
                "step": "fastForwardDestination", "state": "completed", "result": "merged-a",
                "receiptId": null, "error": null
            }]).to_string(),
        ),
    ).unwrap();
}

#[test]
fn initiative_construction_context_follows_the_current_direct_member_links() {
    let fixture = Fixture::new("initiative-construction");
    let initiative = fixture.confirmed("initiative");
    let (a, b, c, d) = (
        fixture.change("a", "A"),
        fixture.change("b", "B"),
        fixture.change("c", "C"),
        fixture.change("d", "D"),
    );
    let canvas = fixture.repository();
    let save = |command_id: &str, members: &[InitiativeMember]| {
        canvas
            .update_initiative(InitiativeUpdate {
                command_id,
                initiative_id: &initiative.initiative_id,
                title: &initiative.title,
                description: &initiative.description,
                members,
                basis: None,
            })
            .unwrap()
    };
    save(
        "add-members",
        &[
            accepted(a.as_str(), &[]),
            accepted(b.as_str(), &[a.as_str()]),
            accepted(c.as_str(), &[]),
            accepted(d.as_str(), &[b.as_str(), c.as_str()]),
        ],
    );
    let authority = AuthorityRepository::open_project(&fixture.database, &fixture.project).unwrap();
    let read = || authority.initiative_construction_context(&d).unwrap();
    let initial = read().unwrap();
    assert_eq!(initial.goal.title, initiative.title);
    assert_eq!(initial.goal.description, initiative.description);
    assert_eq!(
        initial
            .direct_predecessors
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        [b.clone(), c].into_iter().collect()
    );
    save(
        "remove-c",
        &[
            accepted(a.as_str(), &[]),
            accepted(b.as_str(), &[a.as_str()]),
            accepted(d.as_str(), &[b.as_str()]),
        ],
    );
    assert_eq!(read().unwrap().direct_predecessors, vec![b]);
    save("remove-d", &[accepted(a.as_str(), &[])]);
    assert!(read().is_none());
}

#[test]
fn a_joining_member_waits_for_all_current_direct_predecessors() {
    let fixture = Fixture::new("initiative-join");
    let initiative = fixture.confirmed("initiative");
    let (ancestor, b, c, d) = (
        fixture.change("ancestor", "Ancestor"),
        fixture.change("b", "B"),
        fixture.change("c", "C"),
        fixture.change("d", "D"),
    );
    let canvas = fixture.repository();
    let save = |command_id: &str, members: &[InitiativeMember]| {
        canvas
            .update_initiative(InitiativeUpdate {
                command_id,
                initiative_id: &initiative.initiative_id,
                title: &initiative.title,
                description: &initiative.description,
                members,
                basis: None,
            })
            .unwrap();
    };
    save(
        "initial",
        &[
            accepted(ancestor.as_str(), &[]),
            accepted(b.as_str(), &[ancestor.as_str()]),
            accepted(c.as_str(), &[]),
            accepted(d.as_str(), &[b.as_str(), c.as_str()]),
        ],
    );
    let project = &fixture.project;
    let mut authority = AuthorityRepository::open_project(&fixture.database, project).unwrap();
    qualify(&mut authority, &fixture, &d);
    authority
        .set_initiative_prepared(project, &initiative.initiative_id, true, "mark-all")
        .unwrap();
    done(&authority, &b);
    authority
        .db
        .execute("UPDATE changes SET stage='Ready' WHERE id=?1", [c.as_str()])
        .unwrap();
    assert!(
        authority
            .orchestration_read()
            .next_prepared_candidate(project)
            .unwrap()
            .is_none()
    );
    assert_eq!(fixture.record(&d).stage, Stage::Draft);
    assert!(
        authority
            .orchestration_read()
            .prepared_markers(std::slice::from_ref(&d))
            .unwrap()[0]
            .marked
    );
    done(&authority, &c);
    let candidate = authority
        .orchestration_read()
        .next_prepared_candidate(project)
        .unwrap()
        .unwrap();
    assert_eq!(candidate.id, d);
    assert_eq!(candidate.initiative.unwrap().predecessors.len(), 2);

    authority
        .db
        .execute(
            "UPDATE changes SET stage='Cancelled' WHERE id=?1",
            [c.as_str()],
        )
        .unwrap();
    assert!(
        authority
            .orchestration_read()
            .next_prepared_candidate(project)
            .unwrap()
            .is_none()
    );
    save(
        "unlink-c",
        &[
            accepted(ancestor.as_str(), &[]),
            accepted(b.as_str(), &[ancestor.as_str()]),
            accepted(d.as_str(), &[b.as_str()]),
        ],
    );
    let candidate = authority
        .orchestration_read()
        .next_prepared_candidate(project)
        .unwrap()
        .unwrap();
    assert_eq!(candidate.id, d);
    assert_eq!(
        candidate.initiative.unwrap().predecessors,
        vec![(b, "merged-a".into())]
    );
}

#[test]
fn initiative_preparation_updates_only_current_editable_drafts_and_replays_original_result() {
    let fixture = Fixture::new("initiative-preparation");
    let initiative = fixture.confirmed("initiative");
    let id = &initiative.initiative_id;
    let canvas = fixture.repository();
    let read = || canvas.read_initiative_material(id).unwrap();
    assert!(!read().ready);

    let b = fixture.change("b", "B");
    let c = fixture.change("c", "C");
    let pending_accept = fixture.change("pending", "Pending acceptance");
    let mut authority =
        AuthorityRepository::open_project(&fixture.database, &fixture.project).unwrap();
    authority
        .db
        .execute(
            "UPDATE changes SET stage='Ready' WHERE id=?1",
            [pending_accept.as_str()],
        )
        .unwrap();
    canvas
        .update_initiative(InitiativeUpdate {
            command_id: "add-members",
            initiative_id: id,
            title: &initiative.title,
            description: &initiative.description,
            members: &[
                accepted(b.as_str(), &[]),
                accepted(c.as_str(), &[]),
                accepted(pending_accept.as_str(), &[]),
            ],
            basis: None,
        })
        .unwrap();

    let marked = authority
        .set_initiative_prepared(&fixture.project, id, true, "mark")
        .unwrap();
    assert_eq!(marked.len(), 2);
    assert!(read().ready);
    let b_marker = marked.iter().find(|marker| marker.change_id == b).unwrap();
    authority
        .set_change_prepared(&fixture.project, &b, b_marker.revision, false, "unmark-b")
        .unwrap();
    assert!(!read().ready);
    assert_eq!(
        authority
            .set_initiative_prepared(&fixture.project, id, true, "mark")
            .unwrap(),
        marked
    );
    assert!(!read().ready);
    let cleared = authority
        .set_initiative_prepared(&fixture.project, id, false, "unmark")
        .unwrap();
    assert_eq!(cleared.len(), 1);
    assert_eq!(cleared[0].change_id, c);
    let markers = authority
        .orchestration_read()
        .prepared_markers(&[b, c, pending_accept])
        .unwrap();
    assert_eq!(markers.len(), 2);
    assert!(markers.iter().all(|marker| !marker.marked));
}

#[test]
fn initiative_preparation_admits_only_after_all_members_are_ready_and_isolates_plan_failure() {
    let fixture = Fixture::new("initiative-schedule");
    let initiative = fixture.confirmed("initiative");
    let (a, b, c) = (
        fixture.change("a", "A"),
        fixture.change("b", "B"),
        fixture.change("c", "C"),
    );
    let mut authority =
        AuthorityRepository::open_project(&fixture.database, &fixture.project).unwrap();
    qualify(&mut authority, &fixture, &b);
    qualify(&mut authority, &fixture, &c);
    fixture
        .repository()
        .update_initiative(InitiativeUpdate {
            command_id: "add-members",
            initiative_id: &initiative.initiative_id,
            title: &initiative.title,
            description: &initiative.description,
            members: &[
                accepted(a.as_str(), &[]),
                accepted(b.as_str(), &[a.as_str()]),
                accepted(c.as_str(), &[a.as_str()]),
            ],
            basis: None,
        })
        .unwrap();
    authority
        .db
        .execute(
            "UPDATE changes SET created_at_ms=1 WHERE id=?1",
            [c.as_str()],
        )
        .unwrap();
    authority
        .db
        .execute(
            "UPDATE changes SET created_at_ms=2 WHERE id=?1",
            [b.as_str()],
        )
        .unwrap();
    let project = &fixture.project;
    authority
        .orchestration()
        .configure_orchestration(project, 0, 1, 0)
        .unwrap();
    let revision = authority
        .orchestration_read()
        .orchestration_snapshot(project)
        .unwrap()
        .configuration
        .revision;
    authority
        .orchestration()
        .play_orchestration(
            project,
            revision,
            Delegation {
                id: "confirmed-play".into(),
                policy: POLICY.into(),
                granted_at_ms: 1,
            },
        )
        .unwrap();
    authority
        .db
        .execute("UPDATE changes SET stage='Ready' WHERE id=?1", [a.as_str()])
        .unwrap();
    assert!(
        authority
            .orchestration_read()
            .adoption_candidates(project)
            .unwrap()
            .is_empty()
    );
    assert!(
        authority
            .orchestration()
            .adopt_orchestration_change(project, &a, "adopt", 1)
            .is_err()
    );
    authority
        .set_change_prepared(project, &b, 0, true, "mark-b")
        .unwrap();
    let basis = |change: &crate::authority::ChangeRecord| {
        Ok(serde_json::json!({"revision": change.revision, "commit": "head"}))
    };
    assert!(
        authority
            .orchestration()
            .admit_next_prepared(project, "only-b", basis)
            .unwrap()
            .is_none()
    );
    authority
        .set_change_prepared(project, &c, 0, true, "mark-c")
        .unwrap();
    assert!(
        authority
            .orchestration()
            .admit_next_prepared(project, "waiting-a", basis)
            .unwrap()
            .is_none()
    );

    done(&authority, &a);
    let start = authority
        .orchestration()
        .admit_next_prepared(project, "invalidation-c", basis)
        .unwrap()
        .unwrap();
    assert_eq!(start.change(), &c);
    assert_eq!(
        start.link().basis["initiative"]["predecessors"],
        serde_json::json!([[a.as_str(), "merged-a"]])
    );
    let blocked = serde_json::json!({"components": [], "checks": [{
        "id": crate::action::startup::DRAFT_OPENSPEC_CHECK,
        "title": "OpenSpec", "state": {"status": "settled", "conclusion": {
            "kind": "blocked", "reason": {"code": "definitionNeedsRevision", "message": "C needs revision", "details": []}
        }}
    }]});
    let selected = serde_json::from_value(start.link().basis["initiative"].clone()).unwrap();
    authority
        .set_change_prepared(project, &b, 1, false, "unmark-b")
        .unwrap();
    let transaction = authority.begin_change(project, &c, &[], &[]).unwrap();
    assert!(!transaction.matches_initiative_start(&c, &selected).unwrap());
    drop(transaction);
    let mut stale = blocked.clone();
    stale["checks"][0]["state"]["conclusion"]["reason"]["code"] = "initiativeStartChanged".into();
    authority
        .orchestration()
        .settle_orchestration_operation(
            project,
            "invalidation-c",
            OperationState::Failed,
            Some(stale),
        )
        .unwrap();
    assert!(
        authority
            .orchestration()
            .admit_next_prepared(project, "still-unready", basis)
            .unwrap()
            .is_none()
    );
    authority
        .set_change_prepared(project, &b, 2, true, "mark-b-again")
        .unwrap();
    let retried = authority
        .orchestration()
        .admit_next_prepared(project, "start-c", basis)
        .unwrap()
        .unwrap();
    assert_eq!(retried.change(), &c);
    for _ in 0..2 {
        authority
            .orchestration()
            .settle_orchestration_operation(
                project,
                "start-c",
                OperationState::Failed,
                Some(blocked.clone()),
            )
            .unwrap();
    }
    let snapshot = authority
        .orchestration_read()
        .orchestration_snapshot(project)
        .unwrap();
    assert_eq!(snapshot.work_count(), 0);
    assert_eq!(snapshot.blocked_count(), 0);
    let settled = authority
        .orchestration_read()
        .orchestration_operation("start-c")
        .unwrap()
        .unwrap();
    assert_eq!(settled.state, OperationState::Failed);
    assert_eq!(settled.result, Some(blocked));
    let next = authority
        .orchestration()
        .admit_next_prepared(project, "start-b", basis)
        .unwrap()
        .unwrap();
    assert_eq!(next.change(), &b);
    assert!(
        authority
            .orchestration()
            .admit_next_prepared(project, "duplicate", basis)
            .unwrap()
            .is_none()
    );

    fixture
        .repository()
        .abandon_initiative(InitiativeAbandonment {
            command_id: "abandon",
            initiative_id: &initiative.initiative_id,
            cleanup: None,
        })
        .unwrap();
    assert!(
        authority
            .orchestration_read()
            .next_prepared_candidate(project)
            .unwrap()
            .is_none()
    );
    assert!(
        authority
            .orchestration_read()
            .prepared_markers(&[b.clone(), c])
            .unwrap()
            .iter()
            .all(|marker| marker.marked)
    );
    authority
        .orchestration()
        .settle_orchestration_operation(project, "start-b", OperationState::Succeeded, None)
        .unwrap();
    let settled = authority
        .orchestration_read()
        .orchestration_operation("start-b")
        .unwrap()
        .unwrap();
    assert_eq!(settled.state, OperationState::Succeeded);
    assert!(
        authority
            .orchestration()
            .admit_orchestration_operation(
                project,
                "start-b",
                "accept-after-abandon",
                crate::orchestration::OperationKind::Accept,
                serde_json::json!({}),
            )
            .unwrap()
            .is_none()
    );
}
