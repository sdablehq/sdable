use super::*;

pub(super) type ToolSet = Arc<Vec<agents::DynamicTool>>;

pub(super) type DeliveryObserver = Arc<dyn Fn(&Value) -> Result<(), ErrorInput> + Send + Sync>;

pub(super) type FailureReporter =
    Arc<dyn Fn(sdable_core::error::ScopedError) -> sdable_core::error::ScopedError + Send + Sync>;

struct Surface {
    report: Option<FailureReporter>,
    delivery: Option<DeliveryObserver>,
    tools: ToolSet,
    turn_surface: Option<Arc<super::capabilities::TurnSurface>>,
    revision: u64,
}

type Registry = (Mutex<BTreeMap<String, Surface>>, std::sync::Condvar);

static ACTIVE_TOOLS: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();
static HISTORY_READS: std::sync::OnceLock<Mutex<BTreeMap<String, usize>>> =
    std::sync::OnceLock::new();

fn history_reads() -> &'static Mutex<BTreeMap<String, usize>> {
    HISTORY_READS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

pub(super) fn begin_history_read(session_id: &str) {
    let mut reads = history_reads()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *reads.entry(session_id.to_owned()).or_default() += 1;
}

pub(super) fn end_history_read(session_id: &str) {
    let mut reads = history_reads()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(count) = reads.get_mut(session_id) {
        *count -= 1;
        if *count == 0 {
            reads.remove(session_id);
        }
    }
}

pub(super) fn history_read_active(session_id: &str) -> bool {
    history_reads()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .contains_key(session_id)
}

fn registry() -> &'static Registry {
    ACTIVE_TOOLS.get_or_init(|| (Mutex::new(BTreeMap::new()), std::sync::Condvar::new()))
}

fn with_registry<R>(run: impl FnOnce(&mut BTreeMap<String, Surface>) -> R) -> R {
    let (lock, _) = registry();
    let mut guard = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run(&mut guard)
}

fn same_advertised_surface(left: &[agents::DynamicTool], right: &[agents::DynamicTool]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            left.name == right.name
                && left.description == right.description
                && left.input_schema == right.input_schema
                && left.effects == right.effects
        })
}

#[cfg(any(test, feature = "definition-command-test-support"))]
pub(crate) fn publish(session_id: &str, tools: ToolSet) {
    publish_surface_with_delivery(session_id, None, tools, None, None);
}

#[cfg(test)]
pub(crate) fn publish_with_delivery(
    session_id: &str,
    tools: ToolSet,
    delivery: Option<DeliveryObserver>,
    report: Option<FailureReporter>,
) {
    publish_surface_with_delivery(session_id, None, tools, delivery, report);
}

pub(crate) fn publish_surface_with_delivery(
    session_id: &str,
    turn_surface: Option<Arc<super::capabilities::TurnSurface>>,
    tools: ToolSet,
    delivery: Option<DeliveryObserver>,
    report: Option<FailureReporter>,
) {
    let (lock, changed) = registry();
    let mut guard = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let previous_revision = guard.get(session_id).map(|surface| surface.revision);
    let revision = match guard.get(session_id) {
        Some(surface) if same_advertised_surface(&surface.tools, &tools) => surface.revision,
        Some(surface) => surface.revision + 1,
        None => 1,
    };
    guard.insert(
        session_id.to_string(),
        Surface {
            tools,
            turn_surface,
            revision,
            delivery,
            report,
        },
    );
    if previous_revision != Some(revision) {
        changed.notify_all();
    }
}

pub(crate) fn turn_surface(session_id: &str) -> Option<Arc<super::capabilities::TurnSurface>> {
    with_registry(|registry| {
        registry
            .get(session_id)
            .and_then(|surface| surface.turn_surface.clone())
    })
}

pub(crate) fn clear_turn_surface(session_id: &str) {
    with_registry(|registry| {
        if let Some(surface) = registry.get_mut(session_id) {
            surface.turn_surface = None;
        }
    });
}

#[cfg(test)]
pub(super) fn current(session_id: &str) -> Option<ToolSet> {
    with_registry(|registry| {
        registry
            .get(session_id)
            .map(|surface| Arc::clone(&surface.tools))
    })
}

pub(super) fn revision(session_id: &str) -> u64 {
    with_registry(|registry| {
        registry
            .get(session_id)
            .map_or(0, |surface| surface.revision)
    })
}

pub(super) fn delivery_surface(
    session_id: &str,
) -> (
    Option<ToolSet>,
    Option<DeliveryObserver>,
    Option<FailureReporter>,
) {
    with_registry(|registry| {
        registry
            .get(session_id)
            .map(|surface| {
                (
                    Some(Arc::clone(&surface.tools)),
                    surface.delivery.clone(),
                    surface.report.clone(),
                )
            })
            .unwrap_or((None, None, None))
    })
}

pub(super) fn wait_for_change(session_id: &str, seen: u64, running: &AtomicBool) -> Option<u64> {
    wait_for_change_before_wait(session_id, seen, running, || {})
}

fn wait_for_change_before_wait(
    session_id: &str,
    seen: u64,
    running: &AtomicBool,
    before_wait: impl FnOnce(),
) -> Option<u64> {
    let (lock, changed) = registry();
    let mut guard = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut before_wait = Some(before_wait);
    loop {
        if !running.load(Ordering::Acquire) {
            return None;
        }
        match guard.get(session_id) {
            Some(surface) if surface.revision != seen => return Some(surface.revision),
            None if seen != 0 => return None,
            _ => {}
        }
        if let Some(observe) = before_wait.take() {
            observe();
        }
        guard = changed
            .wait(guard)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }
}

pub(super) fn wake() {
    let (lock, changed) = registry();
    let _guard = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    changed.notify_all();
}

pub(super) fn clear(session_id: &str) {
    with_registry(|registry| {
        registry.remove(session_id);
    });
    let (_, changed) = registry();
    changed.notify_all();
}

#[cfg(test)]
mod tests;
