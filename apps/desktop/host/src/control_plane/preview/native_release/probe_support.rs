use super::*;
use std::sync::{atomic::AtomicUsize, mpsc};

type Effect = (mpsc::Sender<()>, mpsc::Receiver<()>, Result<(), ErrorInput>);
pub(crate) struct Hooks {
    effect: Mutex<Option<Effect>>,
    calls: AtomicUsize,
    fail_settlement: AtomicBool,
}
impl Hooks {
    pub(super) fn provider(&self) -> Result<(), ErrorInput> {
        self.calls.fetch_add(1, Ordering::AcqRel);
        let (entered, release, result) = self
            .effect
            .lock()
            .unwrap()
            .take()
            .expect("unexpected Provider effect replay");
        entered.send(()).unwrap();
        release.recv().unwrap();
        result
    }
    pub(super) fn settlement_fault<'a>(
        &self,
        controller: &'a PreviewController,
    ) -> Option<ActivityFault<'a>> {
        if !self.fail_settlement.swap(false, Ordering::AcqRel) {
            return None;
        }
        Some(ActivityFault::inject(controller))
    }
}
pub(crate) struct ActivityFault<'a>(&'a PreviewController);
impl<'a> ActivityFault<'a> {
    fn inject(controller: &'a PreviewController) -> Self {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = controller.activities.lock().unwrap();
            panic!("injected native activity access failure");
        }));
        Self(controller)
    }
}
impl Drop for ActivityFault<'_> {
    fn drop(&mut self) {
        self.0.activities.clear_poison();
    }
}
pub(crate) struct NativeProbe {
    controller: Arc<PreviewController>,
    release: Arc<NativeRelease>,
    hooks: Arc<Hooks>,
}
impl PreviewController {
    pub(crate) fn native_inventory_failure_probe(&self) -> ActivityFault<'_> {
        ActivityFault::inject(self)
    }
    pub(crate) fn native_release_probe(
        self: &Arc<Self>,
        root: &std::path::Path,
        project: &ProjectId,
        instance: &ServiceRuntimeRef,
        provider: crate::preview_provider::PreviewProviderRegistry,
    ) -> NativeProbe {
        let lease = self
            .acquire_activity(root, project, instance, PreviewConsumerKind::AgentCapture)
            .unwrap();
        let hooks = Arc::new(Hooks {
            effect: Mutex::new(None),
            calls: AtomicUsize::new(0),
            fail_settlement: AtomicBool::new(false),
        });
        let release = Arc::new(NativeRelease {
            provider,
            node: PathBuf::from("probe-no-real-provider"),
            instance: instance.clone(),
            project: project.clone(),
            lease_id: lease.clone(),
            requested: AtomicBool::new(false),
            running: AtomicBool::new(false),
            completed: AtomicBool::new(false),
            provider_released: AtomicBool::new(false),
            failure: Mutex::new(None),
            probe: Some(Arc::clone(&hooks)),
        });
        self.activities
            .lock()
            .unwrap()
            .get_mut(instance)
            .unwrap()
            .native_releases
            .insert(lease, Arc::clone(&release));
        NativeProbe {
            controller: Arc::clone(self),
            release,
            hooks,
        }
    }
}
impl NativeProbe {
    pub(crate) fn arm(
        &self,
        result: Result<(), ErrorInput>,
        fail_settlement: bool,
    ) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (entered, ready) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        *self.hooks.effect.lock().unwrap() = Some((entered, wait, result));
        self.hooks
            .fail_settlement
            .store(fail_settlement, Ordering::Release);
        (ready, release)
    }
    pub(crate) fn calls(&self) -> usize {
        self.hooks.calls.load(Ordering::Acquire)
    }
    pub(crate) fn lease_id(&self) -> &str {
        &self.release.lease_id
    }
    pub(crate) fn pending(&self) -> bool {
        self.controller
            .native_releases(None)
            .unwrap()
            .iter()
            .any(|release| Arc::ptr_eq(release, &self.release))
    }
    pub(crate) fn error_id(&self) -> Option<String> {
        self.release
            .failure
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|error| error.error_id().map(str::to_owned))
    }
}
