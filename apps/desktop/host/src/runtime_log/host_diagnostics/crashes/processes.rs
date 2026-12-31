use super::*;
use std::{os::unix::process::ExitStatusExt, process::ExitStatus, sync::LazyLock};

#[derive(Default)]
struct Context {
    samples: VecDeque<(String, Value)>,
    exits: VecDeque<Value>,
    seen: VecDeque<(String, String)>,
}
static CONTEXT: LazyLock<Mutex<Context>> = LazyLock::new(Mutex::default);

pub(crate) fn resource(directory: &Path, sample: Value) {
    if LOCAL.get().is_none() {
        return;
    }
    if let Some(generation) = generation(directory) {
        let mut context = CONTEXT.lock();
        context.samples.retain(|(key, _)| key != generation);
        context.samples.push_front((generation.into(), sample));
        context.samples.truncate(32);
    }
}

pub(crate) fn generation(directory: &Path) -> Option<&str> {
    directory
        .file_name()?
        .to_str()
        .filter(|s| s.len() <= 64 && s.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
}

fn observe(source: &str, instance: &str, status: &str, mut facts: Value, generation: Option<&str>) {
    let Some(local) = LOCAL.get() else { return };
    let mut context = CONTEXT.lock();
    let key = (source.to_string(), instance.to_string());
    if context.seen.contains(&key) {
        return;
    }
    context.seen.push_front(key);
    context.seen.truncate(128);
    let at = now();
    let summary = json!({"source":source,"instance":instance,"status":status,
        "pid":facts["pid"],"code":facts["code"],"signal":facts["signal"],"observedMs":at});
    if status != "clean" && status != "expected" {
        facts["instance"] = json!(instance);
        facts["priorExitObservations"] = json!(context.exits);
        facts["resourceSample"] = generation
            .and_then(|g| context.samples.iter().find(|(id, _)| id == g))
            .map(|(_, sample)| sample.clone())
            .unwrap_or(Value::Null);
        local.record(source, status, facts);
    }
    context.exits.push_front(summary.clone());
    context.exits.truncate(4);
    drop(context);
    local.history.lock().remember(summary);
}

pub(crate) fn child(
    source: &'static str,
    instance: &str,
    pid: u32,
    exit: ExitStatus,
    expected: bool,
) {
    if LOCAL.get().is_none() {
        return;
    }
    let signal = exit.signal();
    let status = if expected {
        "expected"
    } else if exit.success() {
        "clean"
    } else if signal.is_some() || matches!(source, "protocol" | "agent" | "tilt") {
        "abnormal"
    } else if exit.code().is_some() {
        "nonzero"
    } else {
        "unknown"
    };
    // A finite command's nonzero code can be a normal business result.
    observe(
        source,
        instance,
        status,
        json!({"pid":pid,"code":exit.code(),"signal":signal,
        "coreDumped":exit.core_dumped(),"expectedStop":expected}),
        (source == "tilt").then_some(instance),
    );
}

pub(crate) fn agent_gap(instance: &str, pid: u32) {
    // Observation can resume after this point. Do not consume the exit key.
    observe(
        "agent",
        &format!("{instance}/observation"),
        "gap",
        json!({"instanceId":instance,"pid":pid,"event":"scopeObservationFailed"}),
        None,
    );
}

pub(crate) fn service(
    directory: &Path,
    project: &str,
    attempt: &str,
    service: &str,
    revision: u64,
) {
    let Some(run) = generation(directory) else {
        return;
    };
    observe(
        "service",
        &format!("{run}/{project}/{attempt}/{service}/{revision}"),
        "unknown",
        json!({"event":"processExitReported","project":project,"attempt":attempt,
            "service":service,"revision":revision,"generation":run}),
        Some(run),
    );
}
