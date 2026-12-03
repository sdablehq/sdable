#![cfg(test)]
use super::*;

#[test]
fn navigation_pages_reach_oldest_with_bounded_reads_and_stable_ties() {
    let fixture = Fixture::new(1);
    let before = fixture.all();
    let mut populated = before.clone();
    let mut expected = std::collections::BTreeSet::new();
    for i in 0..121 {
        let id = open_session(
            &mut populated,
            &fixture.project,
            &format!("page-global:{i}"),
        );
        populated.seed_test_anchor(
            &id,
            &format!("page-anchor:{i}"),
            SessionAnchorKind::HumanCommand,
            None,
        );
        expected.insert(id);
    }
    populated
        .persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    let mut cursor = None;
    let mut seen = std::collections::BTreeSet::new();
    let mut sizes = Vec::new();
    let mut second_cursor = None;
    loop {
        let scope = SessionReadScope::NavigationPage(cursor.clone());
        let selected = fixture.read(scope);
        assert!(selected.sessions.len() <= 51);
        let (rows, next) = selected.navigation_page(&fixture.project, cursor.as_ref());
        sizes.push(rows.len());
        for row in rows {
            assert!(seen.insert(row.id));
        }
        if sizes.len() == 1 {
            second_cursor = next.clone();
        }
        if next.is_none() {
            break;
        }
        cursor = next;
    }
    assert_eq!(sizes, vec![50, 50, 21]);
    assert_eq!(seen, expected);
    let cursor = second_cursor.unwrap();
    let scope = SessionReadScope::NavigationPage(Some(cursor.clone()));
    let (second, _) = fixture
        .read(scope.clone())
        .navigation_page(&fixture.project, Some(&cursor));
    let target = second[0].id.as_str();
    let db = open_project(&fixture.path, &fixture.project, true).unwrap();
    let original: String = db
        .query_row("SELECT status FROM sessions WHERE id=?", [target], |row| {
            row.get(0)
        })
        .unwrap();
    db.execute(
        "UPDATE sessions SET status='broken-page-status' WHERE id=?",
        [target],
    )
    .unwrap();
    assert!(SessionStore::read_project_scope(&fixture.path, &fixture.project, &scope).is_err());
    db.execute(
        "UPDATE sessions SET status=?1 WHERE id=?2",
        (&original, target),
    )
    .unwrap();
    let (retried, _) = fixture
        .read(scope)
        .navigation_page(&fixture.project, Some(&cursor));
    assert_eq!(
        retried.iter().map(|s| &s.id).collect::<Vec<_>>(),
        second.iter().map(|s| &s.id).collect::<Vec<_>>()
    );
    let navigation = fixture.read(SessionReadScope::Navigation(vec![]));
    assert_eq!(
        navigation
            .navigation_sessions(&fixture.project, &Default::default(), 50)
            .len(),
        50
    );
}
