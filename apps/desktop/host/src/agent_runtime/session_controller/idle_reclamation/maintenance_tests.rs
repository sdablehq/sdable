#![cfg(test)]
use super::*;
use crate::control_plane::task_supervisor::TaskSupervisor;

impl RuntimeFixture {
    fn add_retained_peers(&self) -> Vec<(SessionId, Arc<AcpServer>)> {
        let project = ProjectId::from("idle-reclamation".to_owned());
        let mut peers = Vec::new();
        for index in 0..10 {
            let mut store = self.controller.lock_session(&self.session).unwrap();
            let mut next = store.clone();
            let session = next
                .open_global_session(
                    &project,
                    sdable_core::session::SessionSpace::Changes,
                    "opencode".into(),
                    format!("retained-peer-{index}"),
                )
                .unwrap()
                .id;
            let provider = format!("provider-peer-{index}");
            next.record_provider_session(
                &session,
                provider.clone(),
                self.root.path().to_string_lossy().into_owned(),
            )
            .unwrap();
            let revision = next.session(&session).unwrap().revision;
            next.record_connection(
                &session,
                format!("peer-connected-{index}"),
                revision,
                SessionStatus::Connected,
                None,
            )
            .unwrap();
            store.persist(next).unwrap();
            drop(store);
            let server = self
                .host
                .ensure_session_server(
                    session.as_str(),
                    "",
                    agents::AgentPermissionMode::RequestApproval,
                )
                .unwrap();
            self.host.sessions.lock().unwrap().insert(
                session.as_str().to_owned(),
                AcpSessionRecord {
                    cwd: self.root.path().to_path_buf(),
                    permission_mode: agents::AgentPermissionMode::RequestApproval,
                    writable_roots: Vec::new(),
                    provider_session_id: provider.clone(),
                    mcp_launcher: self.host.config.mcp_launcher.clone(),
                    projection_digest: None,
                    material_receipt: Default::default(),
                },
            );
            server.process.register_provider_session(&provider).unwrap();
            self.host.ensure_bridge(session.as_str()).unwrap();
            self.controller
                .runtime
                .register_history_session(session.as_str())
                .unwrap();
            peers.push((session, server));
        }
        peers
    }
}

#[test]
fn production_maintenance_ticks_reclaim_expired_and_overflow_instances() {
    for overflow in [false, true] {
        let fixture = RuntimeFixture::new();
        let peers = if overflow {
            fixture.add_retained_peers()
        } else {
            Vec::new()
        };
        fixture.controller.runtime.set_last_use_for_test(
            fixture.session.as_str(),
            Instant::now()
                - if overflow {
                    Duration::from_secs(60)
                } else {
                    RECENT_SESSION_TTL + Duration::from_secs(1)
                },
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap();
        let failures = Arc::new(Mutex::new(Vec::new()));
        let reported = Arc::clone(&failures);
        let owner = Arc::new(TaskSupervisor::new(
            runtime.handle().clone(),
            || {},
            move |error| {
                reported.lock().unwrap().push(error);
            },
        ));
        runtime.block_on(async {
            let (observe, mut outcomes) = tokio::sync::mpsc::unbounded_channel();
            crate::startup_preparation::start_session_sweep(
                Arc::clone(&owner),
                Arc::clone(&fixture.controller),
                move |result| observe.send(result).unwrap(),
            )
            .unwrap();
            tokio::task::yield_now().await;
            tokio::time::sleep(Duration::from_secs(59)).await;
            assert!(outcomes.try_recv().is_err());
            assert!(fixture.server.process.accepts_work());

            tokio::time::sleep(Duration::from_secs(1)).await;
            let first = outcomes.recv().await.unwrap().unwrap();
            assert!(first.failures.is_empty());
            assert!(
                fixture
                    .controller
                    .idle_close_pending(fixture.session.as_str())
                    .unwrap()
            );
            let closed = fixture
                .server
                .process
                .wait_idle_close(Instant::now() + Duration::from_secs(3))
                .unwrap();
            assert!(matches!(closed, IdleCloseState::ResourcesReleased));

            tokio::time::sleep(Duration::from_secs(60)).await;
            let received = outcomes.recv().await.unwrap().unwrap();
            assert!(received.failures.is_empty());
            assert!(
                received
                    .projects
                    .contains(&ProjectId::from("idle-reclamation".to_owned()))
            );
            fixture.assert_preserved_and_released();
            for (session, server) in &peers {
                assert!(server.process.accepts_work());
                assert_eq!(
                    fixture
                        .controller
                        .lock_session(session)
                        .unwrap()
                        .session(session)
                        .unwrap()
                        .status,
                    SessionStatus::Connected
                );
            }
            owner.finish_work(Duration::from_secs(2)).await.unwrap();
        });
        assert!(failures.lock().unwrap().is_empty());
        fixture
            .controller
            .close_agent_connections(Duration::from_secs(3))
            .unwrap();
    }
}
