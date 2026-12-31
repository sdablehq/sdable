use super::*;
use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, LazyLock, atomic::AtomicU64},
    time::{Duration, Instant},
};

const SLOW: Duration = Duration::from_millis(if cfg!(debug_assertions) { 5000 } else { 750 });
const STALLED: Duration = Duration::from_secs(8);
const TICK: Duration = Duration::from_millis(400);
static NEXT: AtomicU64 = AtomicU64::new(1);
static RUNNING: LazyLock<Mutex<HashMap<u64, Work>>> = LazyLock::new(Mutex::default);
static PAGE: Mutex<Option<Work>> = Mutex::new(None);

struct Work {
    source: &'static str,
    name: String,
    port: u32,
    started: Instant,
    at: u64,
    report: Option<String>,
    escalated: bool,
}

fn port() -> u32 {
    #[cfg(target_os = "macos")]
    {
        native::thread_port()
    }
    #[cfg(not(target_os = "macos"))]
    {
        0
    }
}

impl Work {
    fn new(source: &'static str, name: String, port: u32) -> Self {
        Self {
            source,
            name,
            port,
            started: Instant::now(),
            at: now(),
            report: None,
            escalated: false,
        }
    }

    fn tick(&mut self, local: &Local, gap: bool) {
        self.observe(local, gap.then_some("gap"));
        if gap {
            // Keep watching the same outstanding callback or visible
            // document without charging the blind interval to it.
            *self = Work::new(self.source, self.name.clone(), self.port);
        }
    }

    fn observe(&mut self, local: &Local, finish: Option<&str>) {
        let elapsed = self.started.elapsed();
        let threshold = if self.source == "webview" {
            STALLED
        } else {
            SLOW
        };
        if elapsed < threshold && self.report.is_none() {
            return;
        }
        let long = elapsed >= STALLED;
        if finish.is_none() && self.report.is_some() && long == self.escalated {
            return;
        }
        self.escalated = long;
        let duration = elapsed.as_millis() as u64;
        let status = finish.unwrap_or(if long { "hang" } else { "stall" });
        if let Some(id) = &self.report {
            let mut history = local.history.lock();
            if let Some(scene) = history.reports.iter_mut().find(|s| s.id == *id) {
                scene.status = status.into();
                scene.facts["durationMs"] = json!(duration);
                scene.facts["lastObservedMs"] = json!(now());
                history.dirty = true;
            }
            return;
        }
        if finish == Some("gap") {
            return;
        }
        let mut facts = json!({"operation":self.name,"startedMs":self.at,"durationMs":duration,
            "machThread":(self.port!=0).then_some(self.port)});
        #[cfg(target_os = "macos")]
        if finish.is_none() && self.port != 0 {
            facts["sample"] = native::frames(self.port);
        }
        self.report = Some(local.record(self.source, status, facts));
    }
}

pub(crate) struct Activity(Option<u64>);
pub(crate) fn activity(source: &'static str, name: &str) -> Activity {
    if LOCAL.get().is_none() || name == "incident_heartbeat" {
        return Activity(None);
    }
    let mut running = RUNNING.lock();
    if running.len() >= 256 {
        return Activity(None);
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let operation =
        if name.len() <= 96 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            name
        } else {
            "operation"
        };
    running.insert(id, Work::new(source, operation.into(), port()));
    Activity(Some(id))
}

impl Drop for Activity {
    fn drop(&mut self) {
        if let Some(id) = self.0
            && let Some(local) = LOCAL.get()
        {
            let work = RUNNING.lock().remove(&id);
            if let Some(mut work) = work {
                work.observe(local, Some("recovered"));
                if work.source == "action" || work.started.elapsed() >= Duration::from_millis(25) {
                    local.history.lock().remember(json!({"source":work.source,"operation":work.name,
                        "thread":work.port,"startedMs":work.at,"durationMs":work.started.elapsed().as_millis() as u64}));
                }
            }
        }
    }
}

pub(crate) async fn observed<F: Future>(source: &'static str, name: &str, work: F) -> F::Output {
    let mut work = std::pin::pin!(work);
    std::future::poll_fn(|cx| {
        let _timing = activity(source, name);
        work.as_mut().poll(cx)
    })
    .await
}

pub(crate) fn page(document: &str, visible: bool) {
    let Some(local) = LOCAL.get() else { return };
    let Ok(id) = Uuid::parse_str(document) else {
        return;
    };
    let mut page = PAGE.lock();
    if let Some(mut previous) = page.take() {
        previous.observe(
            local,
            Some(if previous.name == document && visible {
                "recovered"
            } else {
                "gap"
            }),
        );
    }
    if visible {
        *page = Some(Work::new("webview", id.to_string(), 0));
    }
}

pub(crate) fn rendering_ended() {
    if let Some(local) = LOCAL.get() {
        let mut page = PAGE.lock().take();
        if let Some(item) = &mut page {
            item.observe(local, Some("interrupted"));
        }
        local.record(
            "webview",
            "unknown",
            json!({"event":"webContentProcessTerminated",
            "document":page.as_ref().map(|p|&p.name),
            "sinceHeartbeatMs":page.as_ref().map(|p|p.started.elapsed().as_millis() as u64)}),
        );
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The desktop owns and joins this independent observer. It must keep running when task executors block."
)]
pub(super) fn start<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    local: &'static Local,
) -> io::Result<()> {
    let app = app.clone();
    let main = port();
    let handle = std::thread::Builder::new()
        .name("incident-observer".into())
        .spawn(move || {
            let foreground = Arc::new(Mutex::new(None::<Work>));
            let mut last = Instant::now();
            while !local.stopping.load(Ordering::Acquire) {
                let interval = last.elapsed();
                let gap = interval > Duration::from_secs(3);
                last = Instant::now();
                if gap {
                    local.record(
                        "observer",
                        "gap",
                        json!({"durationMs":interval.as_millis() as u64}),
                    );
                }
                let schedule = {
                    let mut pending = foreground.lock();
                    if let Some(item) = &mut *pending {
                        item.tick(local, gap);
                        false
                    } else {
                        *pending = Some(Work::new("foreground", "main".into(), main));
                        true
                    }
                };
                if schedule {
                    let ready = foreground.clone();
                    if app
                        .run_on_main_thread(move || {
                            let item = ready.lock().take();
                            if let Some(mut item) = item {
                                item.observe(local, Some("recovered"));
                            }
                        })
                        .is_err()
                    {
                        local.history.lock().gap("mainLoop");
                        break;
                    }
                }
                if let Some(item) = &mut *PAGE.lock() {
                    item.tick(local, gap);
                }
                for item in RUNNING.lock().values_mut() {
                    item.tick(local, gap);
                }
                let _ = local.flush();
                std::thread::park_timeout(TICK);
            }
        })?;
    *local.worker.lock() = Some(handle);
    Ok(())
}
