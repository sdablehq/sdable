#![cfg(test)]
use super::*;
use crate::commands::candidate_gate::read_tests::Fixture;

#[test]
fn failed_read_lease_preserves_primary_diagnostic_and_does_not_overwrite_on_drop() {
    let fixture = Fixture::new();
    {
        let mut store = fixture.sessions.lock(&fixture.project).unwrap();
        let mut next = store.clone();
        next.record_provider_session(&fixture.session, "provider".into(), "/work".into())
            .unwrap();
        store.persist(next).unwrap();
    }
    let source =
        ErrorScope::named("list_agent_events").message("Native history cursor was rejected");
    let id = source.error_id().unwrap().to_owned();
    let request = fixture
        .sessions
        .begin_native_history_page(
            fixture.session.as_str(),
            "provider",
            "/work",
            None,
            50,
            false,
        )
        .unwrap()
        .unwrap();
    let mut lease = HistoryReadLease {
        controller: Arc::clone(&fixture.sessions),
        session_id: fixture.session.as_str().into(),
        page: Some(request),
        complete: false,
    };
    lease.fail(source.into(), true).unwrap();
    drop(lease);
    let page = fixture
        .sessions
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert!(matches!(
        page.history,
        crate::AgentHistoryStatus::Unavailable {
            retryable: true,
            ..
        }
    ));
    assert_eq!(page.history_error.unwrap().completed().data["errorId"], id);

    let request = fixture
        .sessions
        .begin_native_history_page(
            fixture.session.as_str(),
            "provider",
            "/work",
            None,
            50,
            true,
        )
        .unwrap()
        .unwrap();
    fixture
        .sessions
        .finish_native_history_page(
            fixture.session.as_str(),
            agent_runtime::AgentNativeHistoryPage {
                native_tool_bindings: Vec::new(),
                request,
                messages: Vec::new(),
                next_cursor: None,
                backwards_cursor: None,
                has_earlier: false,
                range_complete: true,
            },
        )
        .unwrap();
    let recovered = fixture
        .sessions
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert!(matches!(
        recovered.history,
        crate::AgentHistoryStatus::Loaded
    ));
    assert!(recovered.history_error.is_none());
}

#[test]
fn failed_complete_replay_lease_preserves_primary_diagnostic_and_allows_explicit_retry() {
    let fixture = Fixture::new();
    {
        let mut store = fixture.sessions.lock(&fixture.project).unwrap();
        let mut next = store.clone();
        next.record_provider_session(&fixture.session, "provider".into(), "/work".into())
            .unwrap();
        store.persist(next).unwrap();
    }
    assert!(
        fixture
            .sessions
            .begin_history_load(fixture.session.as_str(), "provider", "/work", false)
            .unwrap()
    );
    let source = ErrorScope::named("list_agent_events").message("Claude replay failed");
    let id = source.error_id().unwrap().to_owned();
    let mut lease = HistoryReadLease {
        controller: Arc::clone(&fixture.sessions),
        session_id: fixture.session.as_str().into(),
        page: None,
        complete: false,
    };
    lease.fail(source.into(), true).unwrap();
    drop(lease);
    let page = fixture
        .sessions
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert!(matches!(
        page.history,
        crate::AgentHistoryStatus::Unavailable {
            retryable: true,
            ..
        }
    ));
    assert_eq!(page.history_error.unwrap().completed().data["errorId"], id);

    assert!(
        fixture
            .sessions
            .begin_history_load(fixture.session.as_str(), "provider", "/work", true)
            .unwrap()
    );
    fixture
        .sessions
        .finish_history_load(fixture.session.as_str(), Ok(Vec::new()))
        .unwrap();
    let recovered = fixture
        .sessions
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert!(matches!(
        recovered.history,
        crate::AgentHistoryStatus::Loaded
    ));
    assert!(recovered.history_error.is_none());
}
