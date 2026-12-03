#![cfg(test)]
use super::*;
use crate::agent_runtime::SessionController;
use sdable_core::{
    acceptance::{AcceptClosing, AcceptStep},
    authority::Stage,
    session::{AgentTurnStatus, SessionId, SessionReadScope, SessionStatus, SessionStore, TurnId},
};
use std::{sync::Arc, time::Instant};

#[derive(Clone)]
struct BenchContext {
    fixture: AcceptFixture,
    publications: Arc<AtomicU64>,
}
impl ActionReceiptContext for BenchContext {
    fn retain(&self) -> Arc<dyn ActionReceiptContext> {
        Arc::new(self.clone())
    }
    fn change(&self) -> &change::ChangeController {
        self.fixture.change()
    }
    fn next_identity(&self) -> u64 {
        self.fixture.next_identity()
    }
    fn publish(&self, _: &ActionExecution) {
        self.publications.fetch_add(1, Ordering::SeqCst);
    }
    fn report(&self, error: ScopedError) {
        self.fixture.report(error);
    }
}

struct Sample {
    context: BenchContext,
    sessions: Arc<SessionController>,
    ids: Vec<SessionId>,
    path: std::path::PathBuf,
}
impl Sample {
    fn new(count: usize, update: bool) -> Self {
        let fixture = AcceptFixture::new();
        let domain = &fixture.domain;
        let path = domain
            .controller
            .image_resources(&domain.project)
            .unwrap()
            .with_extension("sqlite3");
        let sessions = Arc::new(SessionController::new());
        sessions.register(&domain.project, path.clone()).unwrap();
        let mut guard = sessions
            .lock_change(&domain.project, &domain.change)
            .unwrap();
        let mut next = guard.clone();
        let mut ids = Vec::new();
        for n in 0..count {
            let id = next
                .open_change_session(
                    &domain.project,
                    domain.change.clone(),
                    vec![],
                    Stage::Ready,
                    None,
                    "codex".into(),
                    format!("bench-open:{n}"),
                )
                .unwrap()
                .id;
            for t in 0..10 {
                let turn = TurnId::from(format!("bench-turn:{n}:{t}"));
                next.begin_turn(
                    turn.clone(),
                    &id,
                    "bench-model".into(),
                    None,
                    None,
                    None,
                    "history-data-".repeat(80),
                    format!("bench-input:{n}:{t}"),
                    t * 2 + 1,
                )
                .unwrap();
                next.mark_turn_running(&turn).unwrap();
                next.finish_turn(
                    &turn,
                    AgentTurnStatus::Completed,
                    Some(format!("provider:{n}:{t}")),
                    None,
                    t * 2 + 2,
                )
                .unwrap();
            }
            let current = next.session(&id).unwrap();
            next.record_connection(
                &id,
                format!("bench-state:{n}"),
                current.revision,
                if update {
                    SessionStatus::Connected
                } else {
                    SessionStatus::Disconnected
                },
                None,
            )
            .unwrap();
            ids.push(id);
        }
        guard.persist(next).unwrap();
        drop(guard);
        let mut progress = fixture.progress("accept:benchmark");
        progress
            .step_mut(AcceptStep::StopChangeSessions)
            .unwrap()
            .state = AcceptStepState::Active;
        progress.closing = Some(AcceptClosing {
            remaining: vec![],
            observed_at_ms: 1,
        });
        fixture.save(progress);
        Self {
            context: BenchContext {
                fixture,
                publications: Arc::new(AtomicU64::new(0)),
            },
            sessions,
            ids,
            path,
        }
    }

    fn old_save_one(&self, id: &SessionId) -> Result<bool, ScopedError> {
        let result = (|| -> Result<bool, ErrorInput> {
            let current = self.sessions.lock_session(id)?.session(id).unwrap();
            if current.status == SessionStatus::Archived {
                return Ok(false);
            }
            let mut guard = self.sessions.lock_session(id)?;
            let current = guard.session(id).unwrap();
            if current.status == SessionStatus::Disconnected && current.last_error.is_none() {
                return Ok(false);
            }
            let mut next = guard.clone();
            next.record_connection(
                id,
                format!("bench-close:{}", id.as_str()),
                current.revision,
                SessionStatus::Disconnected,
                None,
            )
            .map_err(ErrorInput::source)?;
            guard.persist(next)?;
            Ok(true)
        })();
        result.map_err(|e| ErrorScope::named("acceptFailed").capture(e))
    }

    fn measure(&self, candidate: bool, mode: &str, repeat: usize) -> serde_json::Value {
        let domain = &self.context.fixture.domain;
        let before = SessionStore::read_project_scope(
            &self.path,
            &domain.project,
            &SessionReadScope::Project,
        )
        .unwrap();
        let mut observed = None;
        ManagedExecution::accept_in(&self.context, domain.project.clone(), domain.change.as_str().into(),
            "accept:benchmark".into(), "accept:benchmark".into(), |owner| {
                let initial_publications = self.context.publications.load(Ordering::SeqCst);
                let started = Instant::now();
                let mut admissions = 0;
                let (updated, unchanged) = if candidate {
                    owner.refresh_accept_receipt()?;
                    let _historical = owner.receipt.current().unwrap();
                    let sessions = self.sessions.clone();
                    let project = domain.project.clone();
                    let change = domain.change.clone();
                    let checked = self.ids.clone();
                    let (result, errors) = owner.domain_progress(|producer| async move {
                        producer.admit_children("stopChangeSessions", vec![ActionStep {
                            key: "acceptSessionRecords".into(), label: Some("保存会话关闭结果".into()), ..Default::default()
                        }]).await.map_err(|e| ErrorScope::named("acceptFailed").capture(e))?;
                        producer.observe("acceptSessionRecords", ActionStepStatus::Active,
                            Some(format!("本轮检查 {} 个会话", checked.len())), None);
                        let result = crate::control_plane::blocking::run("Accept benchmark batch", move || {
                            crate::commands::session_context::settle_closed_sessions(
                                &sessions, &project, &change, &checked,
                                Some(&AcceptClosing { remaining: vec![], observed_at_ms: 1 }), None)
                        }).await.map_err(|e| ErrorScope::named("acceptFailed").capture(e))?;
                        producer.observe("acceptSessionRecords", ActionStepStatus::Completed,
                            Some(result.detail(started.elapsed())), None);
                        Ok((result.updated.len(), result.unchanged.len()))
                    });
                    assert!(errors.is_empty(), "{errors:?}");
                    admissions += 1;
                    result?
                } else {
                    let mut updated = 0;
                    for id in &self.ids {
                        let key = format!("acceptSessionRecord:{}", id.as_str());
                        owner.refresh_accept_receipt()?;
                        owner.admit_children("stopChangeSessions", vec![ActionStep {
                            key: key.clone(), label: Some(format!("Commit closed Session {}", id.as_str())), ..Default::default()
                        }])?;
                        admissions += 1;
                        updated += usize::from(owner.step(&key, || self.old_save_one(id))?);
                    }
                    (updated, self.ids.len() - updated)
                };
                let elapsed = started.elapsed();
                let publications = self.context.publications.load(Ordering::SeqCst) - initial_publications;
                observed = Some(serde_json::json!({
                    "variant": if candidate { "candidate" } else { "baseline" },
                    "sessions": self.ids.len(), "mode": mode, "repeat": repeat,
                    "elapsedMs": elapsed.as_secs_f64() * 1000.0,
                    "actionAdmissions": admissions, "actionPublications": publications,
                    "checked": self.ids.len(), "updated": updated, "unchanged": unchanged,
                    "unconfirmed": 0, "historyTurns": self.ids.len() * 10,
                    "boundary": "refresh-admit-through-managed-domain-drain",
                    "buildProfile": if cfg!(debug_assertions) { "debug" } else { "release" },
                    "limitations": "真实持久Action与Session；publish仅计数，不含Tauri事件、Session失效通知与UI消费延迟；旧算法仅为本测试复现"
                }));
                Ok(self.context.fixture.progress("accept:benchmark"))
            }).unwrap();
        let after = SessionStore::read_project_scope(
            &self.path,
            &domain.project,
            &SessionReadScope::Project,
        )
        .unwrap();
        for id in &self.ids {
            let old = before.session(id).unwrap();
            let saved = after.session(id).unwrap();
            assert_eq!(saved.status, SessionStatus::Disconnected);
            assert_eq!(before.turns_for_session(id).len(), 10);
            assert_eq!(after.turns_for_session(id), before.turns_for_session(id));
            assert_eq!(saved.revision, old.revision + u64::from(mode == "update"));
        }
        assert!(self.context.fixture.reports.lock().unwrap().is_empty());
        let row = observed.unwrap();
        assert_eq!(
            row["updated"],
            if mode == "update" { self.ids.len() } else { 0 }
        );
        row
    }
}

#[test]
#[ignore = "本Change专用性能观察；显式单线程运行以避免并发构建/测试干扰"]
fn accept_session_save_boundary_benchmark() {
    let mut results = Vec::new();
    for (count, repetitions) in [(25, 3), (100, 1)] {
        for mode in ["update", "noop"] {
            for repeat in 1..=repetitions {
                for candidate in [false, true] {
                    let sample = Sample::new(count, mode == "update");
                    let row = sample.measure(candidate, mode, repeat);
                    println!("ACCEPT_SAVE_BENCH {}", row);
                    results.push(row);
                }
            }
        }
    }
    for mode in ["update", "noop"] {
        let selected: Vec<_> = results
            .iter()
            .filter(|r| r["variant"] == "candidate" && r["mode"] == mode)
            .collect();
        assert!(selected.iter().all(|r| r["actionAdmissions"] == 1));
        assert!(
            selected
                .iter()
                .all(|r| r["actionPublications"] == selected[0]["actionPublications"])
        );
    }
}
