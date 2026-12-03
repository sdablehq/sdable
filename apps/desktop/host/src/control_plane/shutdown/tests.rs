#![cfg(test)]
use super::*;
use std::time::Duration;
#[test]
fn dropped_or_expired_observation_keeps_supervised_work_and_mixed_facts() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let updates = Arc::new(tokio::sync::Notify::new());
    let wake = updates.clone();
    let supervisor = Arc::new(TaskSupervisor::new(
        runtime.handle().clone(),
        move || wake.notify_one(),
        |_| {},
    ));
    let (tx, rx) = oneshot::channel();
    let source = ErrorScope::named("agentTransportFailed").message("reader failed");
    let id = source.error_id().unwrap().to_owned();
    let mut batch = ShutdownBatch::new(supervisor.clone(), Instant::now());
    batch.request_stop(
        "slow",
        "original instance",
        async move {
            rx.await.unwrap();
            CloseReport::default()
        },
        |_| {},
    );
    let (delivered, mut delivery) = oneshot::channel();
    let delivered = std::sync::Mutex::new(Some(delivered));
    batch.request_stop(
        "mixed",
        "mixed",
        async move {
            let mut report = CloseReport::failed(source.into());
            report.pending.push("original reader".into());
            report
        },
        move |_| {
            if let Some(delivered) = delivered.lock().unwrap().take() {
                let _ = delivered.send(());
            }
        },
    );
    runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                supervisor.poll();
                tokio::select! {
                    _ = &mut delivery => break,
                    _ = updates.notified() => {}
                }
            }
        })
        .await
        .expect("owner delivery must finish");
        let reports = batch.wait_settled().await;
        assert!(!reports[0].1.pending.is_empty());
        assert_eq!(reports[1].1.pending, vec!["original reader"]);
        let error =
            ErrorScope::named("resolve_app_exit").capture(reports[1].1.failures[0].error.clone());
        assert_eq!(error.error_id().unwrap(), id);
    });
    tx.send(()).unwrap();
    runtime.block_on(async {
        assert!(
            supervisor
                .wait_settled(Instant::now() + Duration::from_secs(1), true)
                .await
                .unwrap()
        );
    });
}

#[test]
fn discovery_generation_is_bound_before_the_observation_is_first_polled() {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let active = AtomicBool::new(true);
    let generation = AtomicU64::new(4);
    let accepted = generation.load(Ordering::SeqCst);
    let observation = wait_generation_settled(
        &active,
        &generation,
        accepted,
        Instant::now() + Duration::from_secs(30),
    );
    generation.store(5, Ordering::SeqCst);
    let report = runtime.block_on(async {
        tokio::time::timeout(Duration::from_millis(100), observation)
            .await
            .unwrap()
    });
    assert!(!report.settled());
    assert!(report.failures.is_empty());
    assert!(report.pending[0].contains("Original discovery generation"));
    assert!(active.load(Ordering::SeqCst));
    assert_eq!(generation.load(Ordering::SeqCst), 5);
}
