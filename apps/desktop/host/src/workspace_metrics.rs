use crate::resource_owner::{ProcessIdentity, ProcessMember, ResourceObservations};
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::session_context::OutputLocale;
use serde::Serialize;
use std::{
    collections::BTreeSet,
    panic::Location,
    process::Command,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProcessMetric {
    pid: u32,
    name: String,
    cpu_cores: f64,
    rss_bytes: u64,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Metrics {
    pub sampled_at_ms: u64,
    pub cpu_cores: f64,
    pub process_rss_bytes: u64,
    pub peak_process_rss_bytes: u64,
    pub coverage: &'static str,
    pub generation: String,
    pub diagnostics: Vec<crate::response::AppResponse>,
    pub processes: Vec<ProcessMetric>,
}
#[derive(Clone)]
struct Row {
    parent: u32,
    identity: ProcessMember,
    metric: ProcessMetric,
}
#[derive(Clone)]
pub(super) struct Snapshot {
    sampled_at_ms: u64,
    acquired: Instant,
    rows: Vec<Row>,
}
static CACHE: LazyLock<Mutex<Option<Snapshot>>> = LazyLock::new(|| Mutex::new(None));

fn usable_cache(
    sample: &Snapshot,
    identities: &[ProcessIdentity],
    not_before: Option<Instant>,
) -> bool {
    sample.acquired.elapsed() < Duration::from_secs(2)
        && not_before.is_none_or(|start| sample.acquired >= start)
        && identities.iter().all(|identity| {
            let supervisor = sample
                .rows
                .iter()
                .find(|row| row.identity.pid == identity.supervisor_pid);
            if supervisor.is_some_and(|row| row.identity.started != identity.supervisor_started_at)
            {
                return false;
            }
            sample
                .rows
                .iter()
                .any(|row| row.identity.group == identity.supervisor_pid)
        })
}

pub(super) async fn snapshot(
    identities: &[ProcessIdentity],
    not_before: Option<Instant>,
) -> Result<Snapshot, ErrorInput> {
    snapshot_raw(identities, not_before).await.map_err(|error| {
        ErrorScope::named("get_attempt_resource_metrics")
            .capture(error)
            .into()
    })
}

async fn snapshot_raw(
    identities: &[ProcessIdentity],
    not_before: Option<Instant>,
) -> Result<Snapshot, ErrorInput> {
    let cached = CACHE
        .lock()
        .map_err(|_| {
            sample_failure(
                "cacheRead",
                "process sample lock poisoned",
                serde_json::json!({}),
            )
        })?
        .as_ref()
        .filter(|sample| usable_cache(sample, identities, not_before))
        .cloned();
    if let Some(sample) = cached {
        return Ok(sample);
    }
    #[cfg(unix)]
    let sample = collect_snapshot(process_sample_command()).await?;
    #[cfg(windows)]
    let sample = {
        let ids = identities.to_vec();
        crate::control_plane::blocking::run("Preview Job metrics", move || windows_sample(&ids))
            .await?
    };
    *CACHE.lock().map_err(|_| {
        sample_failure(
            "cachePublish",
            "process sample lock poisoned",
            serde_json::json!({}),
        )
    })? = Some(sample.clone());
    Ok(sample)
}

#[cfg(windows)]
fn windows_sample(identities: &[ProcessIdentity]) -> Result<Snapshot, ErrorInput> {
    // The nested service Jobs come first, followed by their enclosing Tilt Job.
    // Keep the most specific attribution and count each PID once.
    let mut rows = std::collections::BTreeMap::new();
    for identity in identities {
        let leader = identity.supervisor_pid;
        let Some(group) =
            process_supervisor::Group::reopen(leader, &identity.supervisor_started_at, false)?
        else {
            continue;
        };
        for item in group.usage()? {
            let pid = item.pid;
            rows.entry(pid).or_insert_with(|| Row {
                parent: if pid == leader { 0 } else { leader },
                identity: ProcessMember {
                    pid,
                    group: leader,
                    status: "running".into(),
                    started: if pid == leader {
                        identity.supervisor_started_at.clone()
                    } else {
                        item.created.to_string()
                    },
                },
                metric: ProcessMetric {
                    pid,
                    name: item.name,
                    cpu_cores: item.cpu_cores,
                    rss_bytes: item.rss_bytes,
                },
            });
        }
    }
    Ok(Snapshot {
        sampled_at_ms: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(ErrorInput::source)?
            .as_millis() as u64,
        acquired: Instant::now(),
        rows: rows.into_values().collect(),
    })
}

#[cfg(unix)]
fn process_sample_command() -> Command {
    let mut command = Command::new("/bin/ps");
    command.args(["-axo", "pid=,ppid=,pgid=,stat=,lstart=,%cpu=,rss=,comm="]);
    command.env("LC_ALL", "C");
    command
}

async fn collect_snapshot(command: Command) -> Result<Snapshot, ErrorInput> {
    const TIMEOUT: Duration = Duration::from_secs(5);
    const STDERR_LIMIT: usize = 4096;
    let mut context = serde_json::json!({
        "program": command.get_program().to_string_lossy(),
        "args": command.get_args().map(|arg| arg.to_string_lossy()).collect::<Vec<_>>(),
        "timeoutMs": TIMEOUT.as_millis() as u64,
    });
    let started = Instant::now();
    let result = crate::control_plane::process::output_with_timeout_async(
        command,
        TIMEOUT,
        "workspace process sample",
    )
    .await;
    context["elapsedMs"] = serde_json::json!(started.elapsed().as_millis() as u64);
    let output = result.map_err(|error| sample_failure("execute", error, context.clone()))?;
    context["exitStatus"] = output.status.to_string().into();
    context["exitCode"] = serde_json::json!(output.status.code());
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        context["terminationSignal"] = serde_json::json!(output.status.signal());
    }
    context["stdoutBytes"] = serde_json::json!(output.stdout.len());
    context["stderrBytes"] = serde_json::json!(output.stderr.len());
    context["stderrTruncated"] = (output.stderr.len() > STDERR_LIMIT).into();
    context["stderr"] =
        String::from_utf8_lossy(&output.stderr[..output.stderr.len().min(STDERR_LIMIT)])
            .into_owned()
            .into();
    if !output.status.success() {
        return Err(sample_failure(
            "exit",
            sdable_core::error::ErrorInput::message(format!(
                "process metrics unavailable: {}",
                output.status
            )),
            context,
        ));
    }
    let stdout = String::from_utf8(output.stdout)
        .map_err(|error| sample_failure("decode", error, context.clone()))?;
    let rows = stdout
        .lines()
        .enumerate()
        .map(|(index, line)| {
            parse(line).ok_or_else(|| {
                let mut context = context.clone();
                context["rowNumber"] = serde_json::json!(index + 1);
                sample_failure(
                    "parse",
                    "process metrics snapshot contains an invalid row",
                    context,
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if rows.is_empty() {
        return Err(sample_failure(
            "empty",
            "process metrics snapshot is empty",
            context,
        ));
    }
    Ok(Snapshot {
        sampled_at_ms: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| sample_failure("timestamp", error, context))?
            .as_millis() as u64,
        acquired: Instant::now(),
        rows,
    })
}

#[track_caller]
fn sample_failure(
    stage: &str,
    error: impl Into<ErrorInput>,
    mut context: serde_json::Value,
) -> ErrorInput {
    let location = Location::caller();
    context["stage"] = stage.into();
    context["location"] = serde_json::json!({
        "module": module_path!(), "file": location.file(),
        "line": location.line(), "column": location.column(),
    });
    let mut failure = ErrorScope::named("get_attempt_resource_metrics").capture(error);
    failure.context["processSample"] = context;
    failure.into()
}

pub(super) fn select(
    sample: &Snapshot,
    owners: &ResourceObservations,
    tilt_pid: Option<u32>,
    generation: String,
    mut failures: Vec<ErrorInput>,
) -> Result<Option<Metrics>, ErrorInput> {
    (|| {
        failures.extend(owners.failures.iter().cloned());
        let all = sample
            .rows
            .iter()
            .map(|row| row.identity.clone())
            .collect::<Vec<_>>();
        let mut ids = BTreeSet::new();
        for owner in &owners.resources {
            let Some(identity) = &owner.process else {
                continue;
            };
            match crate::resource_owner::group_members_in(identity, &all) {
                Ok(members) => ids.extend(members.into_iter().map(|member| member.pid)),
                Err(error) => failures.push(
                    ErrorScope::named("previewResourceManagementFailed")
                        .capture(error)
                        .into(),
                ),
            }
        }
        if let Some(pid) = tilt_pid {
            if sample
                .rows
                .iter()
                .any(|row| row.identity.pid == pid && !row.identity.status.starts_with('Z'))
            {
                let mut descendants = BTreeSet::from([pid]);
                loop {
                    let before = descendants.len();
                    for row in &sample.rows {
                        if descendants.contains(&row.parent)
                            && !row.identity.status.starts_with('Z')
                        {
                            descendants.insert(row.identity.pid);
                        }
                    }
                    if descendants.len() == before {
                        break;
                    }
                }
                ids.extend(descendants);
            } else {
                failures.push("Tilt process is no longer observable".into());
            }
        }
        let processes = sample
            .rows
            .iter()
            .filter(|row| ids.contains(&row.identity.pid))
            .map(|row| row.metric.clone())
            .collect::<Vec<_>>();
        if processes.is_empty() {
            return if failures.is_empty() {
                Ok(None)
            } else {
                Err(ErrorInput::combined(
                    "No reliable managed resource sample is available",
                    failures,
                ))
            };
        }
        let rss = processes.iter().map(|process| process.rss_bytes).sum();
        Ok(Some(Metrics {
            sampled_at_ms: sample.sampled_at_ms,
            cpu_cores: processes.iter().map(|process| process.cpu_cores).sum(),
            process_rss_bytes: rss,
            peak_process_rss_bytes: rss,
            coverage: "ownedProcesses",
            generation,
            diagnostics: failures
                .into_iter()
                .map(|error| {
                    crate::response::AppResponse::failure(
                        OutputLocale::EnUs,
                        crate::response::transport_error(
                            ErrorScope::named("get_attempt_resource_metrics"),
                            error,
                        ),
                    )
                })
                .collect(),
            processes,
        }))
    })()
    .map_err(|error| {
        ErrorScope::named("get_attempt_resource_metrics")
            .capture(error)
            .into()
    })
}

fn parse(line: &str) -> Option<Row> {
    let mut fields = line.split_whitespace();
    let pid = fields.next()?.parse().ok()?;
    let parent = fields.next()?.parse().ok()?;
    let group = fields.next()?.parse().ok()?;
    let status = fields.next()?.to_owned();
    let started = (0..5)
        .map(|_| fields.next())
        .collect::<Option<Vec<_>>>()?
        .join(" ");
    let cpu: f64 = fields.next()?.parse().ok()?;
    let rss: u64 = fields.next()?.parse().ok()?;
    let name = fields.collect::<Vec<_>>().join(" ");
    if !cpu.is_finite() || cpu < 0.0 || name.is_empty() {
        return None;
    }
    Some(Row {
        parent,
        identity: ProcessMember {
            pid,
            group,
            status,
            started,
        },
        metric: ProcessMetric {
            pid,
            name,
            cpu_cores: cpu / 100.0,
            rss_bytes: rss.checked_mul(1024)?,
        },
    })
}
#[cfg(test)]
mod tests;
