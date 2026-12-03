#![cfg(test)]
use super::*;
use crate::startup_preparation::StartupPreparation;
use project_registration::tests::IntakeFixture;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::Duration;

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Bounded scoped threads exercise the production rebind transaction and actual Git queue."
)]
fn rebind_queue_preserves_project_exclusion_without_holding_global_preparation_lock() {
    let f = IntakeFixture::new();
    let original = f.register(true).unwrap();
    let restored = f.root.path().join("restored");
    std::fs::rename(&f.source, &restored).unwrap();
    let preparation = StartupPreparation::default();
    let execution = Arc::new(Mutex::new(ExecutionRegistry::default()));
    let other = ProjectId::from("other-project".to_owned());
    let (notices, received) = mpsc::channel();
    f.git
        .observe_write_waits(Arc::new(move |notice| {
            let _ = notices.send(notice);
        }))
        .unwrap();
    let (entered, entry) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let released = Mutex::new(released);
    let cancel = Arc::new(AtomicBool::new(false));
    let checked = cancel.clone();
    let waiting = f.git.session().with_request_check(Arc::new(move || {
        if checked.load(Ordering::Acquire) {
            Err(
                sdable_core::error::ErrorScope::named("gitOperationCancelled")
                    .message("cancel rebind wait")
                    .into(),
            )
        } else {
            Ok(())
        }
    }));
    let admission = Mutex::new(());
    let live = AtomicBool::new(true);
    let observed_live = AtomicBool::new(false);
    let rebind = |git: &crate::git::GitSession| {
        rebind_project_inner(
            git,
            &f.registry,
            &preparation,
            &execution,
            original.id.as_str().to_owned(),
            restored.to_string_lossy().into_owned(),
            true,
            |work| {
                let _admission = admission.lock().unwrap();
                work()
            },
            |id| {
                assert_eq!(id, &original.id);
                assert!(execution.lock().unwrap().stopping_projects.contains(id));
                observed_live.store(true, Ordering::Release);
                Ok(live.load(Ordering::Acquire))
            },
        )
    };
    assert!(rebind(&f.git.session()).is_err());
    assert!(observed_live.load(Ordering::Acquire));
    assert!(execution.lock().unwrap().stopping_projects.is_empty());
    assert_eq!(f.registry.lock().unwrap().projects(), &[original.clone()]);
    live.store(false, Ordering::Release);
    std::thread::scope(|threads| {
        let holder = threads.spawn(|| {
            f.git.session().with_workspace_write(
                &restored,
                crate::git::ReceiptOwner {
                    project_id: other.clone(),
                    command_id: "hold-rebind".into(),
                },
                |_| {
                    entered.send(()).unwrap();
                    released
                        .lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(20))
                        .unwrap();
                    Ok(())
                },
            )
        });
        entry.recv_timeout(Duration::from_secs(5)).unwrap();
        let worker = threads.spawn(|| rebind(&waiting));
        let notice = received.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(notice["gitWriteWait"]["owner"]["commandId"], "hold-rebind");
        assert!(admission.try_lock().is_ok());
        assert!(preparation.project(&other).unwrap().is_none());
        StartupPreparation::require_project_start_available(&execution, &other).unwrap();
        execution.lock().unwrap().begin_start(&other).unwrap();
        assert!(
            StartupPreparation::require_project_start_available(&execution, &original.id).is_err()
        );
        assert!(rebind(&f.git.session()).is_err());
        assert_eq!(f.registry.lock().unwrap().projects(), &[original.clone()]);
        cancel.store(true, Ordering::Release);
        let error = worker.join().unwrap().unwrap_err();
        assert!(format!("{error:?}").contains("hold-rebind"), "{error:?}");
        assert_eq!(f.registry.lock().unwrap().projects(), &[original.clone()]);
        StartupPreparation::require_project_start_available(&execution, &original.id).unwrap();
        release.send(()).unwrap();
        holder.join().unwrap().unwrap();
        execution.lock().unwrap().finish_start(&other);
    });
    rebind(&f.git.session()).unwrap();
    let current = f.registry.lock().unwrap().projects()[0].clone();
    assert_eq!(current.id, original.id);
    assert_eq!(current.management_path, original.management_path);
    assert_eq!(current.source_path, restored.canonicalize().unwrap());
    assert_eq!(
        std::fs::read(restored.join("user.txt")).unwrap(),
        b"keep source"
    );
    assert!(execution.lock().unwrap().stopping_projects.is_empty());
}
