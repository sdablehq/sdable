#![cfg(test)]
use super::*;
use crate::session::SessionStore;
fn project() -> ProjectId {
    ProjectId::from("query-test".to_string())
}
fn fixture(size: usize) -> (tempfile::TempDir, AuthorityRepository) {
    let dir = tempfile::tempdir().unwrap();
    let mut repo =
        AuthorityRepository::create_project(&dir.path().join("authority.sqlite3"), &project())
            .unwrap();
    let seed = repo
        .create_change(
            &project(),
            CommandId::from("seed".to_string()),
            CreateChangeInput {
                title: "Seed".into(),
                description: "Query fixture".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let columns: Vec<String> = repo
        .db
        .prepare("PRAGMA table_info(changes)")
        .unwrap()
        .query_map([], |r| r.get(1))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let select: Vec<String> = columns
        .iter()
        .map(|column| match column.as_str() {
            "id" => "printf('change:%08d',x)".into(),
            "workspace_id" => "printf('workspace-%08d',x)".into(),
            "stage_entered_at_ms" => "CASE WHEN x%11=0 THEN NULL ELSE 1000+x/3 END".into(),
            "stage" => "'Done'".into(),
            _ => format!("c.{column}"),
        })
        .collect();
    repo.db.execute_batch(&format!("BEGIN; WITH RECURSIVE seq(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM seq WHERE x<{size}) INSERT INTO changes({}) SELECT {} FROM seq CROSS JOIN changes c WHERE c.id='{}'; INSERT INTO change_definitions(change_id,fingerprint,documents_json,spec_impacts_json) SELECT id,NULL,NULL,'[]' FROM changes WHERE id<>'{}'; DELETE FROM change_definitions WHERE change_id='{}'; DELETE FROM changes WHERE id='{}'; COMMIT;", columns.join(","), select.join(","), seed.id.as_str(),seed.id.as_str(),seed.id.as_str(),seed.id.as_str())).unwrap();
    (dir, repo)
}
fn page(
    repo: &AuthorityRepository,
    q: &ChangeListQuery,
) -> Result<ChangeQueryPage, crate::error::ErrorInput> {
    repo.query_change_page(&project(), q, "test-epoch", &SessionStore::default())
}
#[test]
fn ranges_are_half_open_and_unknown_times_only_match_all() {
    let (_dir, repo) = fixture(36);
    for (from, before) in [
        (None, None),
        (Some(1003), None),
        (None, Some(1008)),
        (Some(1003), Some(1008)),
    ] {
        let q = ChangeListQuery {
            stage_entered_from_ms: from,
            stage_entered_before_ms: before,
            ..Default::default()
        };
        let result = page(&repo, &q).unwrap();
        let expected = (1..=36)
            .filter(|n| {
                let t = 1000 + n / 3;
                if n % 11 == 0 {
                    from.is_none() && before.is_none()
                } else {
                    from.is_none_or(|v| t >= v) && before.is_none_or(|v| t < v)
                }
            })
            .count();
        assert_eq!(result.items.len(), expected);
        assert_eq!(result.matched_count, expected as u64);
        assert_eq!(result.total_count, 36);
    }
    assert_eq!(
        page(
            &repo,
            &ChangeListQuery {
                active_only: true,
                ..Default::default()
            }
        )
        .unwrap()
        .matched_count,
        0
    );
    assert!(
        repo.query_change_page(
            &ProjectId::from("another".to_string()),
            &Default::default(),
            "test-epoch",
            &SessionStore::default(),
        )
        .is_err()
    );
}
#[test]
fn tied_and_unknown_rows_paginate_without_loss_or_duplication() {
    let (_dir, repo) = fixture(205);
    let mut q = ChangeListQuery {
        limit: 7,
        stage: Some(Stage::Done),
        ..Default::default()
    };
    let mut found = Vec::new();
    loop {
        let result = page(&repo, &q).unwrap();
        assert!(result.items.len() <= 7);
        found.extend(result.items.into_iter().map(|item| {
            (
                item.change.stage_entered_at_ms,
                item.change.id.as_str().to_string(),
            )
        }));
        q.cursor = result.next_cursor;
        if q.cursor.is_none() {
            break;
        }
    }
    assert_eq!(found.len(), 205);
    let mut expected = found.clone();
    expected.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    assert_eq!(found, expected);
    assert_eq!(
        found
            .iter()
            .map(|i| &i.1)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        205
    );
}
#[test]
fn invalid_scope_and_changed_database_invalidate_cursors() {
    let (_dir, repo) = fixture(20);
    let mut q = ChangeListQuery {
        limit: 1,
        ..Default::default()
    };
    q.cursor = page(&repo, &q).unwrap().next_cursor;
    let mut other = q.clone();
    other.stage_entered_from_ms = Some(0);
    assert!(
        page(&repo, &other)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("does not belong")
    );
    other = q.clone();
    other.limit = 101;
    assert!(page(&repo, &other).is_err());
    other = q.clone();
    other.cursor = Some("broken".into());
    assert!(page(&repo, &other).is_err());
    repo.db
        .execute(
            "UPDATE changes SET stage='Cancelled' WHERE id='change:00000001'",
            [],
        )
        .unwrap();
    assert!(
        page(&repo, &q)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("CHANGE_CURSOR_EXPIRED")
    );
    q.cursor = None;
    assert_eq!(page(&repo, &q).unwrap().total_count, 20);
    q.stage_entered_from_ms = Some(10);
    q.stage_entered_before_ms = Some(10);
    assert!(page(&repo, &q).is_err());
}
#[test]
fn external_delete_invalidates_cursor_and_refreshes_counts() {
    let (dir, repo) = fixture(20);
    let mut query = ChangeListQuery {
        limit: 2,
        ..Default::default()
    };
    query.cursor = page(&repo, &query).unwrap().next_cursor;
    let other = rusqlite::Connection::open(dir.path().join("authority.sqlite3")).unwrap();
    other
        .execute(
            "DELETE FROM change_definitions WHERE change_id='change:00000001'",
            [],
        )
        .unwrap();
    other
        .execute("DELETE FROM changes WHERE id='change:00000001'", [])
        .unwrap();
    assert!(
        page(&repo, &query)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("CHANGE_CURSOR_EXPIRED")
    );
    query.cursor = None;
    assert_eq!(page(&repo, &query).unwrap().total_count, 19);
    for from in 0..40 {
        query.stage_entered_from_ms = Some(from);
        page(&repo, &query).unwrap();
        assert!(repo.range_counts.borrow().len() <= 16);
    }
}

#[test]
fn query_plans_seek_both_time_and_tied_identity() {
    let (_dir, repo) = fixture(10);
    for (filter, order, params) in [
        (
            format!("stage=? AND {SORT_KEY}=? AND id>?"),
            "id".to_string(),
            vec![
                SqlValue::Text("Done".into()),
                SqlValue::Integer(-1001),
                SqlValue::Text("change:00000001".into()),
                SqlValue::Integer(51),
            ],
        ),
        (
            format!("stage=? AND {SORT_KEY}>?"),
            format!("{SORT_KEY},id"),
            vec![
                SqlValue::Text("Done".into()),
                SqlValue::Integer(-1001),
                SqlValue::Integer(51),
            ],
        ),
    ] {
        let plans: Vec<String> = repo
            .db
            .prepare(&format!(
                "EXPLAIN QUERY PLAN {}",
                window_sql(&filter, &order)
            ))
            .unwrap()
            .query_map(rusqlite::params_from_iter(params), |r| r.get(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let plan = plans.join(";");
        assert!(
            plan.contains("SEARCH changes USING") && plan.contains("changes_stage_time"),
            "{plan}"
        );
        assert!(plan.contains("<expr>"), "{plan}");
        assert!(!plan.contains("TEMP B-TREE"), "{plan}");
    }
}
#[test]
#[ignore = "production-size isolated database measurement"]
fn large_history_keeps_first_and_deep_pages_bounded() {
    for size in [100_000, 1_000_000] {
        let (_dir, repo) = fixture(size);
        let q = ChangeListQuery {
            stage: Some(Stage::Done),
            ..Default::default()
        };
        let started = std::time::Instant::now();
        let first = page(&repo, &q).unwrap();
        let first_ms = started.elapsed().as_millis();
        assert_eq!(first.items.len(), 50);
        assert_eq!(first.matched_count, size as u64);
        let mut cursor: Cursor = serde_json::from_str(first.next_cursor.as_ref().unwrap()).unwrap();
        cursor.key = -1001;
        cursor.id = "change:00000003".into();
        let deep = ChangeListQuery {
            cursor: Some(serde_json::to_string(&cursor).unwrap()),
            ..q
        };
        let started = std::time::Instant::now();
        let result = page(&repo, &deep).unwrap();
        assert_eq!(result.items.len(), 50);
        eprintln!(
            "history={size} first_ms={first_ms} deep_ms={} rows={} payload_bytes={} count_cache_entries={}",
            started.elapsed().as_millis(),
            result.items.len(),
            serde_json::to_vec(&result).unwrap().len(),
            repo.range_counts.borrow().len()
        );
        assert!(repo.range_counts.borrow().len() <= 16);
    }
}

#[test]
fn search_intersects_time_before_paging_and_binds_cursor() {
    let (_dir, repo) = fixture(36);
    repo.db.execute("UPDATE changes SET title='Needle 100%_literal' WHERE id IN ('change:00000003','change:00000006')", []).unwrap();
    repo.db
        .execute(
            "UPDATE changes SET description='中文 needle' WHERE id='change:00000009'",
            [],
        )
        .unwrap();
    let query = ChangeListQuery {
        search: Some("NEEDLE".into()),
        stage_entered_from_ms: Some(1001),
        stage_entered_before_ms: Some(1004),
        limit: 1,
        ..Default::default()
    };
    let first = page(&repo, &query).unwrap();
    assert_eq!(first.matched_count, 3);
    assert_eq!(first.total_count, 36);
    assert_eq!(first.items.len(), 1);
    let second_query = ChangeListQuery {
        cursor: first.next_cursor,
        ..query.clone()
    };
    let second = page(&repo, &second_query).unwrap();
    assert_eq!(second.matched_count, 3);
    assert_ne!(first.items[0].change.id, second.items[0].change.id);
    assert!(
        page(
            &repo,
            &ChangeListQuery {
                search: Some("different".into()),
                ..second_query
            }
        )
        .is_err()
    );
    assert_eq!(
        page(
            &repo,
            &ChangeListQuery {
                search: Some("%_".into()),
                ..query.clone()
            }
        )
        .unwrap()
        .matched_count,
        2
    );
    assert_eq!(
        page(
            &repo,
            &ChangeListQuery {
                search: Some("中文".into()),
                ..query.clone()
            }
        )
        .unwrap()
        .matched_count,
        1
    );
    assert_eq!(
        page(
            &repo,
            &ChangeListQuery {
                search: Some("absent".into()),
                ..query.clone()
            }
        )
        .unwrap()
        .matched_count,
        0
    );
    assert!(
        page(
            &repo,
            &ChangeListQuery {
                search: Some("x".repeat(1025)),
                ..query
            }
        )
        .is_err()
    );
}

#[test]
fn project_list_created_pages_search_refresh_and_admission() {
    let (_dir, repo) = fixture(45);
    repo.db.execute("UPDATE changes SET created_at_ms=CASE WHEN id='change:00000045' THEN NULL ELSE CAST(substr(id,8) AS INTEGER)/2 END, stage=CASE WHEN id='change:00000001' THEN 'Cancelled' ELSE 'Done' END", []).unwrap();
    let mut q = ChangeListQuery {
        page: Some(1),
        limit: 20,
        ..Default::default()
    };
    let first = page(&repo, &q).unwrap();
    assert_eq!(first.matched_count, 45);
    assert_eq!(first.items.len(), 20);
    assert_eq!(first.items[0].change.id.as_str(), "change:00000044");
    q.page = Some(3);
    let last = page(&repo, &q).unwrap();
    assert_eq!(last.items.len(), 5);
    assert_eq!(last.items.last().unwrap().change.created_at_ms, None);
    assert!(
        last.items
            .iter()
            .any(|item| item.change.stage == Stage::Cancelled)
    );
    let mut all = first
        .items
        .iter()
        .map(|item| item.change.id.clone())
        .collect::<Vec<_>>();
    q.page = Some(2);
    all.extend(
        page(&repo, &q)
            .unwrap()
            .items
            .into_iter()
            .map(|item| item.change.id),
    );
    all.extend(last.items.into_iter().map(|item| item.change.id));
    assert_eq!(
        all.iter().collect::<std::collections::BTreeSet<_>>().len(),
        45
    );
    for pair in all.windows(2) {
        let a = repo.change(&project(), &pair[0]).unwrap();
        let b = repo.change(&project(), &pair[1]).unwrap();
        assert!(
            a.created_at_ms > b.created_at_ms
                || (a.created_at_ms == b.created_at_ms && a.id.as_str() < b.id.as_str())
        );
    }
    repo.db
        .execute(
            "UPDATE changes SET description='needle%_' WHERE id='change:00000001'",
            [],
        )
        .unwrap();
    q.search = Some("NEEDLE%_".into());
    let found = page(&repo, &q).unwrap();
    assert_eq!(found.page, Some(1));
    assert_eq!(found.matched_count, 1);
    assert_eq!(found.items[0].change.stage, Stage::Cancelled);
    q.search = Some("missing".into());
    let empty = page(&repo, &q).unwrap();
    assert_eq!(empty.page, Some(1));
    assert_eq!(empty.matched_count, 0);
    q.search = None;
    q.page = Some(u32::MAX);
    assert_eq!(page(&repo, &q).unwrap().page, Some(3));
    q.stage = Some(Stage::Cancelled);
    let cancelled = page(&repo, &q).unwrap();
    assert_eq!(cancelled.page, Some(1));
    assert_eq!((cancelled.matched_count, cancelled.total_count), (1, 45));
    assert_eq!(cancelled.items[0].change.stage, Stage::Cancelled);
    q.stage = None;
    repo.db
        .execute_batch(
            "DELETE FROM change_definitions WHERE change_id > 'change:00000010';
            DELETE FROM changes WHERE id > 'change:00000010';",
        )
        .unwrap();
    let refreshed = page(&repo, &q).unwrap();
    assert_eq!(refreshed.page, Some(1));
    assert_eq!(refreshed.total_count, 10);
    assert!(
        refreshed
            .items
            .iter()
            .all(|item| item.change.project_id == project())
    );
    for invalid in [
        ChangeListQuery {
            page: Some(0),
            ..q.clone()
        },
        ChangeListQuery {
            limit: 1,
            ..q.clone()
        },
        ChangeListQuery {
            limit: 101,
            ..q.clone()
        },
        ChangeListQuery {
            exclude_stage: Some(Stage::Done),
            ..q.clone()
        },
        ChangeListQuery {
            active_only: true,
            ..q.clone()
        },
        ChangeListQuery {
            cursor: Some("cursor".into()),
            ..q.clone()
        },
        ChangeListQuery {
            stage_entered_from_ms: Some(0),
            ..q.clone()
        },
    ] {
        assert!(page(&repo, &invalid).is_err());
    }
    let plan: Vec<String> = repo.db.prepare("EXPLAIN QUERY PLAN SELECT id FROM changes ORDER BY created_at_ms DESC,id ASC LIMIT 20 OFFSET 20").unwrap()
        .query_map([], |row| row.get(3)).unwrap().collect::<Result<_,_>>().unwrap();
    assert!(
        plan.iter().any(|line| line.contains("changes_created")),
        "{plan:?}"
    );
    assert!(
        !plan.iter().any(|line| line.contains("TEMP B-TREE")),
        "{plan:?}"
    );
}

#[test]
fn related_candidates_exclude_cancelled_before_paging_and_recover_after_cancellation() {
    let (_dir, repo) = fixture(125);
    repo.db
        .execute(
            "UPDATE changes SET stage='Cancelled' WHERE id > 'change:00000065'",
            [],
        )
        .unwrap();
    let query = ChangeListQuery {
        exclude_stage: Some(Stage::Cancelled),
        limit: 7,
        ..Default::default()
    };
    let unfiltered = page(&repo, &ChangeListQuery::default()).unwrap();
    assert_eq!(unfiltered.total_count, 125);
    assert!(
        unfiltered
            .items
            .iter()
            .any(|item| item.change.stage == Stage::Cancelled)
    );
    let first = page(&repo, &query).unwrap();
    assert_eq!(first.items.len(), 7);
    assert_eq!(first.matched_count, 65);
    assert_eq!(first.total_count, 65);
    let cursor = first.next_cursor.clone().unwrap();
    let cancelled_id = first.items[0].change.id.as_str().to_string();
    let mut traversal = query.clone();
    let mut identities = std::collections::BTreeSet::new();
    loop {
        let result = page(&repo, &traversal).unwrap();
        assert!(result.items.len() <= 7);
        for item in result.items {
            assert_eq!(item.change.stage, Stage::Done);
            assert!(identities.insert(item.change.id));
        }
        traversal.cursor = result.next_cursor;
        if traversal.cursor.is_none() {
            break;
        }
    }
    assert_eq!(identities.len(), 65);
    let mismatched = ChangeListQuery {
        exclude_stage: None,
        cursor: Some(cursor.clone()),
        ..query.clone()
    };
    assert!(
        page(&repo, &mismatched)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("does not belong")
    );
    let numbered = ChangeListQuery {
        page: Some(1),
        limit: 20,
        ..query.clone()
    };
    assert!(page(&repo, &numbered).is_err());

    repo.db
        .execute(
            "UPDATE changes SET stage='Cancelled' WHERE id=?",
            [&cancelled_id],
        )
        .unwrap();
    let stale = ChangeListQuery {
        cursor: Some(cursor),
        ..query.clone()
    };
    assert!(
        page(&repo, &stale)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("CHANGE_CURSOR_EXPIRED")
    );
    let refreshed = page(&repo, &query).unwrap();
    assert_eq!(refreshed.matched_count, 64);
    assert!(
        refreshed
            .items
            .iter()
            .all(|item| item.change.id.as_str() != cancelled_id)
    );
}

#[test]
fn project_surface_keeps_windows_independent_and_isolates_cursor_failure() {
    let (_dir, repo) = fixture(36);
    repo.db
        .execute(
            "UPDATE changes SET stage='Draft' WHERE id<='change:00000012'",
            [],
        )
        .unwrap();
    let draft = ChangeListQuery {
        stage: Some(Stage::Draft),
        limit: 3,
        ..Default::default()
    };
    let done = ChangeListQuery {
        stage: Some(Stage::Done),
        limit: 5,
        ..Default::default()
    };
    let rail = ChangeListQuery {
        active_only: true,
        limit: 2,
        ..Default::default()
    };
    let first = repo
        .query_project_surface(
            &project(),
            &[draft.clone(), done.clone()],
            &rail,
                       "epoch",
            &SessionStore::default(),
        )
        .unwrap();
    let d = first.windows[0].as_ref().unwrap();
    let h = first.windows[1].as_ref().unwrap();
    assert_eq!(
        (
            d.items.len(),
            h.items.len(),
            first.rail.as_ref().unwrap().items.len()
        ),
        (3, 5, 2)
    );
    assert_eq!(d.version, h.version);
    assert_eq!(d.version, first.rail.as_ref().unwrap().version);
    let next = ChangeListQuery {
        cursor: d.next_cursor.clone(),
        ..draft.clone()
    };
    let wrong = ChangeListQuery {
        cursor: d.next_cursor.clone(),
        ..done.clone()
    };
    let second = repo
        .query_project_surface(
            &project(),
            &[next, wrong, done],
            &rail,
                       "epoch",
            &SessionStore::default(),
        )
        .unwrap();
    assert!(second.windows[1].is_err());
    assert!(second.windows[2].is_ok());
    assert!(second.rail.is_ok());
    assert!(
        second.windows[0]
            .as_ref()
            .unwrap()
            .items
            .iter()
            .all(|p| d.items.iter().all(|old| old.change.id != p.change.id))
    );
    assert_eq!(
        second.rail.as_ref().unwrap().items[0].change.id,
        first.rail.as_ref().unwrap().items[0].change.id
    );
}

#[test]
fn stop_scope_does_not_hydrate_running_outside_time_range() {
    let (_dir, repo) = fixture(36);
    repo.db.execute("UPDATE changes SET stage='Running',stage_entry_times_json='{\"Running\":\"invalid\"}' WHERE id='change:00000001'",[]).unwrap();
    let scope = ChangeListQuery {
        stage_entered_from_ms: Some(1005),
        ..Default::default()
    };
    assert!(
        !repo
            .has_stoppable_changes(&project(), &scope, &SessionStore::default())
            .unwrap()
    );
    assert!(
        repo.has_stoppable_changes(&project(), &Default::default(), &SessionStore::default())
            .is_err()
    );
}

#[test]
fn historical_stage_batch_is_identity_scoped_and_ignores_definition_bodies() {
    let (_dir, repo) = fixture(36);
    repo.db
        .execute("UPDATE change_definitions SET documents_json='{}'", [])
        .unwrap();
    let id = ChangeId::from("change:00000012".to_owned());
    let stages = repo.change_stages(&project(), &[id.clone()]).unwrap();
    assert_eq!(stages.len(), 1);
    assert_eq!(stages[&id], Stage::Done);
    assert!(
        repo.change_stages(&ProjectId::from("other".to_owned()), &[id])
            .unwrap()
            .is_empty()
    );
    assert!(
        repo.change_stages(&project(), &vec![ChangeId::from("x".to_owned()); 101])
            .is_err()
    );
}

mod membership;

#[test]
fn count_metadata_reconciles_off_page_migration_and_delete_without_hydrating_payloads() {
    let (_dir, repo) = fixture(4);
    repo.db
        .execute(
            "UPDATE changes SET stage='Draft' WHERE id IN ('change:00000001','change:00000002')",
            [],
        )
        .unwrap();
    repo.db
        .execute(
            "UPDATE changes SET stage='Running' WHERE id='change:00000003'",
            [],
        )
        .unwrap();
    repo.db
        .execute("UPDATE change_definitions SET documents_json='{}'", [])
        .unwrap();
    let queries = vec![
        ChangeListQuery {
            stage: Some(Stage::Draft),
            limit: 1,
            cursor: Some("old-position".into()),
            ..Default::default()
        },
        ChangeListQuery {
            active_only: true,
            limit: 1,
            ..Default::default()
        },
    ];
    let first = repo
        .query_change_counts(&project(), &queries, "counts")
        .unwrap();
    assert_eq!((first[0].matched_count, first[1].matched_count), (2, 3));
    repo.db
        .execute(
            "UPDATE changes SET stage='Running' WHERE id='change:00000002'",
            [],
        )
        .unwrap();
    let moved = repo
        .query_change_counts(&project(), &queries, "counts")
        .unwrap();
    assert_eq!((moved[0].matched_count, moved[1].matched_count), (1, 3));
    repo.db
        .execute(
            "DELETE FROM change_definitions WHERE change_id='change:00000002'",
            [],
        )
        .unwrap();
    repo.db
        .execute("DELETE FROM changes WHERE id='change:00000002'", [])
        .unwrap();
    let deleted = repo
        .query_change_counts(&project(), &queries, "counts")
        .unwrap();
    assert_eq!((deleted[0].matched_count, deleted[1].matched_count), (1, 2));
    let outside = ChangeListQuery {
        stage: Some(Stage::Running),
        stage_entered_from_ms: Some(9999),
        ..Default::default()
    };
    let filtered = repo
        .query_change_counts(&project(), &[outside], "counts")
        .unwrap();
    assert_eq!(
        (
            filtered[0].matched_count,
            filtered[0].total_count,
            filtered[0].has_stoppable_changes
        ),
        (0, 1, None)
    );
    let invalid = ChangeListQuery {
        limit: 0,
        ..Default::default()
    };
    assert!(
        repo.query_change_counts(&project(), &[invalid], "counts")
            .is_err()
    );
    assert!(
        repo.query_change_counts(
            &project(),
            &vec![ChangeListQuery::default(); 101],
            "counts",
        )
        .is_err()
    );
    assert!(
        repo.query_change_counts(&project(), &queries, "counts")
            .is_ok()
    );
}

mod volume;
