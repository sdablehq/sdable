use super::*;

pub(super) type ToolSet = Arc<Vec<agents::DynamicTool>>;

pub(super) type DeliveryObserver = Arc<dyn Fn(&Value) -> Result<(), ErrorInput> + Send + Sync>;

pub(super) type FailureReporter =
    Arc<dyn Fn(sdable_core::error::ScopedError) -> sdable_core::error::ScopedError + Send + Sync>;

struct Surface {
    report: Option<FailureReporter>,
    delivery: Option<DeliveryObserver>,
    tools: ToolSet,
    authorization: Authorization,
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
    let previous = guard.insert(
        session_id.to_string(),
        Surface {
            tools,
            authorization: Authorization::published(turn_surface),
            revision,
            delivery,
            report,
        },
    );
    if previous_revision != Some(revision) {
        changed.notify_all();
    }
    drop(guard);
    if let Some(previous) = previous {
        previous.authorization.retire();
    }
}

pub(crate) fn turn_surface(session_id: &str) -> Option<Arc<super::capabilities::TurnSurface>> {
    with_registry(|registry| {
        registry
            .get(session_id)
            .and_then(|surface| surface.authorization.turn().cloned())
    })
}

pub(crate) fn clear_turn_surface(session_id: &str) {
    let previous = with_registry(|registry| {
        registry
            .get_mut(session_id)
            .map(|surface| std::mem::replace(&mut surface.authorization, Authorization::Inactive))
    });
    if let Some(previous) = previous {
        previous.retire();
    }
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

#[derive(Clone)]
enum Authorization {
    Turn {
        surface: Arc<super::capabilities::TurnSurface>,
        waits: agents::ToolRequestCancellation,
    },
    #[cfg(any(test, feature = "definition-command-test-support"))]
    Direct,
    Inactive,
}

impl Authorization {
    fn published(turn: Option<Arc<super::capabilities::TurnSurface>>) -> Self {
        match turn {
            Some(surface) => Self::Turn {
                surface,
                waits: agents::ToolRequestCancellation::default(),
            },
            #[cfg(any(test, feature = "definition-command-test-support"))]
            None => Self::Direct,
            #[cfg(not(any(test, feature = "definition-command-test-support")))]
            None => Self::Inactive,
        }
    }

    // Wait handlers can call back into the host, so retire outside the registry lock.
    fn retire(self) {
        if let Self::Turn { waits, .. } = self {
            waits.cancel();
        }
    }

    fn turn(&self) -> Option<&Arc<super::capabilities::TurnSurface>> {
        match self {
            Self::Turn { surface, .. } => Some(surface),
            _ => None,
        }
    }
}

pub(super) struct DeliverySurface {
    pub session_id: String,
    pub delivery: Option<DeliveryObserver>,
    pub report: Option<FailureReporter>,
    tools: Option<ToolSet>,
    authorization: Authorization,
    replaying: bool,
}

impl DeliverySurface {
    pub(super) fn with_tool_wait<T>(
        &self,
        run: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let Authorization::Turn { waits, .. } = &self.authorization else {
            return run();
        };
        // Either owner can stop the work. Only the peer can withdraw the reply.
        let work = agents::ToolRequestCancellation::default();
        let turn_work = work.clone();
        let _turn = waits.on_cancel(move || turn_work.cancel());
        let _peer = agents::current_tool_request().map(|peer| {
            let peer_work = work.clone();
            peer.on_cancel(move || peer_work.cancel())
        });
        work.check()?;
        agents::with_tool_request(work, run)
    }

    pub(super) fn catalog(&self, project: impl Fn(&agents::DynamicTool) -> Value) -> Value {
        Value::Array(
            self.tools
                .iter()
                .flat_map(|tools| tools.iter())
                .map(project)
                .collect(),
        )
    }

    pub(super) fn authorize(&self, name: &str) -> Result<Option<&agents::DynamicTool>, ErrorInput> {
        let Some(tool) = self
            .tools
            .as_ref()
            .and_then(|tools| tools.iter().find(|tool| tool.name.as_str() == name))
        else {
            return Ok(None);
        };
        if self.replaying || history_read_active(&self.session_id) {
            return Err(sdable_core::error::ErrorScope::named("agentToolUnknown")
                .rejection("Sdable MCP tools are unavailable during history replay")
                .into());
        }
        let allowed = match &self.authorization {
            Authorization::Turn { surface: turn, .. } => {
                turn.publishes(name)
                    && with_registry(|registry| {
                        registry.get(&self.session_id).is_some_and(|live| {
                            live.authorization
                                .turn()
                                .is_some_and(|current| Arc::ptr_eq(current, turn))
                                && self
                                    .tools
                                    .as_ref()
                                    .is_some_and(|tools| Arc::ptr_eq(tools, &live.tools))
                        })
                    })
            }
            #[cfg(any(test, feature = "definition-command-test-support"))]
            Authorization::Direct => true,
            Authorization::Inactive => false,
        };
        if !allowed {
            return Err(sdable_core::error::ErrorScope::named("agentToolUnknown")
                .rejection("The current turn does not authorize this MCP tool")
                .into());
        }
        Ok(Some(tool))
    }
}

pub(super) fn delivery_surface(session_id: &str) -> DeliverySurface {
    let replaying = history_read_active(session_id);
    with_registry(|registry| {
        let surface = registry.get(session_id);
        DeliverySurface {
            session_id: session_id.to_owned(),
            delivery: surface.and_then(|surface| surface.delivery.clone()),
            report: surface.and_then(|surface| surface.report.clone()),
            tools: surface.map(|surface| Arc::clone(&surface.tools)),
            authorization: surface.map_or(Authorization::Inactive, |surface| {
                surface.authorization.clone()
            }),
            replaying,
        }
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
    if let Some(previous) = with_registry(|registry| registry.remove(session_id)) {
        previous.authorization.retire();
    }
    let (_, changed) = registry();
    changed.notify_all();
}

#[cfg(test)]
mod tests;
