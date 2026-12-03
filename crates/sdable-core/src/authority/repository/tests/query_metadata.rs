#![cfg(test)]
use super::*;

#[test]
fn running_count_tracks_membership_without_a_stop_hint() {
    let (_dir, mut repository, draft) = repo();
    let running = run(&mut repository, &draft);
    let query = ChangeListQuery {
        stage: Some(Stage::Running),
        limit: 1,
        ..Default::default()
    };
    let first = repository
        .query_change_counts(&p(), &[query.clone()], "metadata")
        .unwrap();
    assert_eq!(first[0].has_stoppable_changes, None);
    assert_eq!(first[0].matched_count, 1);
    repository
        .db
        .execute(
            "UPDATE changes SET stage='Done' WHERE id=?",
            [running.id.as_str()],
        )
        .unwrap();
    let left = repository
        .query_change_counts(&p(), &[query], "metadata")
        .unwrap();
    assert_eq!(left[0].has_stoppable_changes, None);
    assert_eq!(left[0].matched_count, 0);
}
