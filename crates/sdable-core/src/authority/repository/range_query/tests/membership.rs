#![cfg(test)]
use super::*;

#[test]
fn resource_membership_reuses_complete_query_predicate_without_hydrating_payloads() {
    let (_dir, repo) = fixture(6);
    repo.db.execute_batch("UPDATE change_definitions SET documents_json='{}';
        UPDATE changes SET stage='Draft',stage_entered_at_ms=1500,title='ordinary',description='ordinary';
        UPDATE changes SET stage_entered_at_ms=500 WHERE id='change:00000001';
        UPDATE changes SET description='needle%_' WHERE id='change:00000002';
        UPDATE changes SET title='NEEDLE%_' WHERE id='change:00000003';
        UPDATE changes SET stage='Done' WHERE id='change:00000004';
        UPDATE changes SET stage_entered_at_ms=500 WHERE id='change:00000005';
        UPDATE changes SET stage_entered_at_ms=2000 WHERE id='change:00000006';").unwrap();
    let ids: Vec<_> = (1..=6)
        .map(|n| ChangeId::from(format!("change:{n:08}")))
        .collect();
    let q = ChangeListQuery {
        stage: Some(Stage::Draft),
        stage_entered_from_ms: Some(1000),
        stage_entered_before_ms: Some(2000),
        cursor: Some("history".into()),
        limit: 1,
        ..Default::default()
    };
    let search = ChangeListQuery {
        search: Some(" needle%_ ".into()),
        ..q.clone()
    };
    let exclude = ChangeListQuery {
        stage: None,
        exclude_stage: Some(Stage::Draft),
        ..q.clone()
    };
    let active = ChangeListQuery {
        stage: None,
        active_only: true,
        ..q.clone()
    };
    let result = repo
        .match_change_queries(
            &project(),
            &[q.clone(), search.clone(), exclude, active],
            &ids,
        )
        .unwrap();
    assert!(
        repo.match_change_queries(&ProjectId::from("foreign".to_owned()), &[q.clone()], &ids)
            .is_err()
    );
    assert_eq!(
        result,
        vec![
            vec![ids[1].clone(), ids[2].clone()],
            vec![ids[1].clone(), ids[2].clone()],
            vec![ids[3].clone()],
            vec![ids[1].clone(), ids[2].clone()]
        ]
    );
    let miss = ChangeListQuery {
        search: Some("needleX_".into()),
        ..q.clone()
    };
    assert!(
        repo.match_change_queries(&project(), &[miss], &ids)
            .unwrap()[0]
            .is_empty()
    );
    repo.db
        .execute(
            "UPDATE changes SET stage_entered_at_ms=1500 WHERE id=?",
            [ids[0].as_str()],
        )
        .unwrap();
    assert_eq!(
        repo.match_change_queries(&project(), &[q.clone()], &[ids[0].clone()])
            .unwrap()[0],
        vec![ids[0].clone()]
    );
    repo.db.execute_batch("DELETE FROM change_definitions WHERE change_id='change:00000002'; DELETE FROM changes WHERE id='change:00000002';").unwrap();
    assert!(
        repo.match_change_queries(&project(), &[search], &[ids[1].clone()])
            .unwrap()[0]
            .is_empty()
    );
    assert!(
        repo.match_change_queries(&project(), &vec![q.clone(); 101], &[])
            .is_err()
    );
    assert!(
        repo.match_change_queries(&project(), &[q], &vec![ids[0].clone(); 101])
            .is_err()
    );
}
