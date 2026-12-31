use super::*;
use crate::resource_owner::{ProcessIdentity, ResourceObservations};
use sdable_core::{ProjectId, authority::AttemptId, error::ErrorScope};
use sha2::{Digest, Sha256};
use std::future::Future;

#[derive(Clone, Debug, PartialEq, Eq)]
struct LiveTilt {
    directory: PathBuf,
    pid: u32,
    started_at: Instant,
    running: bool,
}
#[derive(Clone)]
struct Owners {
    resources: ResourceObservations,
    tilt: Option<LiveTilt>,
    receipt: Option<ownership::RecordedObservation>,
    failures: Vec<ErrorInput>,
}
impl Owners {
    fn same_owners(&self, other: &Self) -> bool {
        self.resources.same_owners(&other.resources)
            && self.tilt == other.tilt
            && self.receipt == other.receipt
            && self.failures.len() == other.failures.len()
    }
    fn generation(&self) -> Result<String, ErrorInput> {
        let main = self
            .resources
            .resources
            .iter()
            .filter(|owner| {
                owner.scope.record_path == owner.scope.run_directory.join("resource-owner.json")
            })
            .map(|owner| (&owner.scope.record_path, &owner.generation))
            .collect::<Vec<_>>();
        let tilt = self.tilt.as_ref().map(|tilt| (&tilt.directory, tilt.pid));
        let recorded = self.receipt.as_ref().map(|receipt| &receipt.directory);
        let data = serde_json::to_vec(&(main, tilt, recorded)).map_err(ErrorInput::from)?;
        Ok(format!("{:x}", Sha256::digest(data)))
    }
    fn identities(&self) -> Vec<ProcessIdentity> {
        self.resources
            .resources
            .iter()
            .filter_map(|owner| owner.process.clone())
            .collect()
    }
}

pub(crate) fn workload_owners(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> impl FnOnce(
    &crate::workspace_metrics::Snapshot,
) -> Result<Option<crate::workspace_metrics::Metrics>, ErrorInput>
+ use<> {
    let before = inspect(root, project, attempt);
    let (root, project, attempt) = (root.to_owned(), project.clone(), attempt.clone());
    move |sample| {
        let after = inspect(&root, &project, &attempt);
        if !before.same_owners(&after) {
            return Err("Runtime ownership changed during observation".into());
        }
        let tilt = before.tilt.as_ref().filter(|t| {
            t.running
                && before.receipt.as_ref().is_some_and(|r| {
                    r.directory == t.directory
                        && r.pid == Some(t.pid)
                        && r.phase == ownership::Phase::Spawned
                })
        });
        crate::workspace_metrics::select(
            sample,
            &before.resources,
            tilt.map(|t| t.pid),
            before.generation()?,
            before.failures.clone(),
        )
    }
}

fn inspect(root: &Path, project: &ProjectId, attempt: &AttemptId) -> Owners {
    let resources = crate::resource_owner::observations_for_attempt(root, project, attempt)
        .unwrap_or_else(|error| ResourceObservations {
            resources: Vec::new(),
            failures: vec![error],
        });
    let mut failures: Vec<ErrorInput> = Vec::new();
    let tilt = (|| -> Result<Option<LiveTilt>, ErrorInput> {
        let mut sessions = SESSIONS.lock().map_err(|_| "Tilt session lock poisoned")?;
        let Some(session) = sessions.get_mut(attempt.as_str()) else {
            return Ok(None);
        };
        let expected = root
            .join("tilt")
            .join(super::removal::attempt_scope(project, attempt))
            .join("owner.json");
        if session.owner.path() != expected {
            return Err("Live Tilt owner belongs to another Project scope".into());
        }
        Ok(Some(LiveTilt {
            directory: session.directory.clone(),
            pid: session.child.id(),
            started_at: session.started_at,
            running: session
                .observe_exit(false)
                .map_err(ErrorInput::from)?
                .is_none(),
        }))
    })();
    let tilt = match tilt {
        Ok(tilt) => tilt,
        Err(error) => {
            failures.push(
                ErrorScope::named("previewResourceManagementFailed")
                    .capture(error)
                    .into(),
            );
            None
        }
    };
    let receipt = match ownership::recorded_observation(root, project, attempt) {
        Ok(receipt) => receipt,
        Err(error) => {
            failures.push(
                ErrorScope::named("previewResourceManagementFailed")
                    .capture(error)
                    .into(),
            );
            None
        }
    };
    if let Some(live) = &tilt {
        if !live.running {
            failures
                .push("Tilt supervisor has exited; its resource owners remain observable".into());
        }
        if receipt.as_ref().is_none_or(|receipt| {
            receipt.directory != live.directory
                || receipt.pid != Some(live.pid)
                || receipt.phase != ownership::Phase::Spawned
        }) {
            failures.push("Live Tilt session does not match the recorded owner".into());
        }
    } else if receipt
        .as_ref()
        .is_some_and(|receipt| receipt.phase != ownership::Phase::Stopped)
    {
        failures.push(
            "Recorded Tilt ownership has no live Host session; Tilt attribution is unavailable"
                .into(),
        );
    }
    Owners {
        resources,
        tilt,
        receipt,
        failures: failures
            .into_iter()
            .map(|error| {
                ErrorScope::named("previewResourceManagementFailed")
                    .capture(error)
                    .into()
            })
            .collect(),
    }
}

async fn inspect_async(
    root: PathBuf,
    project: ProjectId,
    attempt: AttemptId,
    usage: Option<std::sync::Arc<crate::control_plane::resource_access::ResourceUse>>,
) -> Result<Owners, ErrorInput> {
    crate::control_plane::blocking::run("Attempt resource ownership read", move || {
        let _usage = usage;
        Ok(inspect(&root, &project, &attempt))
    })
    .await
}

pub(crate) async fn metrics(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    usage: Option<std::sync::Arc<crate::control_plane::resource_access::ResourceUse>>,
) -> Result<Option<crate::workspace_metrics::Metrics>, ErrorInput> {
    metrics_with_sample(root, project, attempt, usage, |identities, since| async move {
        crate::workspace_metrics::snapshot(&identities, since).await
    })
    .await
    .map_err(|error| {
        let mut failure = ErrorScope::named("get_attempt_resource_metrics").capture(error);
        failure.context["resourceMetricsRequest"] = serde_json::json!({
            "projectId": project.as_str(), "attemptId": attempt.as_str(),
        });
        failure.into()
    })
}

async fn metrics_with_sample<F, Fut>(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    usage: Option<std::sync::Arc<crate::control_plane::resource_access::ResourceUse>>,
    acquire: F,
) -> Result<Option<crate::workspace_metrics::Metrics>, ErrorInput>
where
    F: FnOnce(Vec<ProcessIdentity>, Option<Instant>) -> Fut,
    Fut: Future<Output = Result<crate::workspace_metrics::Snapshot, ErrorInput>>,
{
    let before = inspect_async(
        root.to_owned(),
        project.clone(),
        attempt.clone(),
        usage.clone(),
    )
    .await?;
    let live = before
        .tilt
        .as_ref()
        .filter(|tilt| tilt.running)
        .filter(|tilt| {
            before.receipt.as_ref().is_some_and(|receipt| {
                receipt.directory == tilt.directory
                    && receipt.pid == Some(tilt.pid)
                    && receipt.phase == ownership::Phase::Spawned
            })
        });
    let sample = acquire(before.identities(), live.map(|tilt| tilt.started_at)).await?;
    let mut result = crate::workspace_metrics::select(
        &sample,
        &before.resources,
        live.map(|tilt| tilt.pid),
        before.generation()?,
        before.failures.clone(),
    )?;
    let after = inspect_async(root.to_owned(), project.clone(), attempt.clone(), usage).await?;
    if !before.same_owners(&after) {
        let failures = before
            .resources
            .failures
            .iter()
            .chain(&before.failures)
            .chain(&after.resources.failures)
            .chain(&after.failures);
        let mut failures = failures.cloned();
        if let Some(primary) = failures.next() {
            let mut primary = ErrorScope::named("get_attempt_resource_metrics").capture(primary);
            for failure in failures {
                primary.handling_failed(
                    ErrorScope::named("get_attempt_resource_metrics").capture(failure),
                );
            }
            return Err(primary.into());
        }
        return Ok(None);
    }
    if let (Some(metrics), Some(expected)) = (&mut result, live) {
        let mut sessions = SESSIONS.lock().map_err(|_| "Tilt session lock poisoned")?;
        let Some(session) = sessions.get_mut(attempt.as_str()) else {
            return Ok(None);
        };
        if session.directory != expected.directory
            || session.child.id() != expected.pid
            || session.started_at != expected.started_at
            || session
                .observe_exit(false)
                .map_err(ErrorInput::from)?
                .is_some()
        {
            return Ok(None);
        }
        if session.peak_generation.as_ref() != Some(&metrics.generation) {
            session.peak_rss = 0;
            session.peak_generation = Some(metrics.generation.clone());
        }
        session.peak_rss = session.peak_rss.max(metrics.process_rss_bytes);
        metrics.peak_process_rss_bytes = session.peak_rss;
        crate::runtime_log::host_diagnostics::crashes::resource(
            &session.directory,
            serde_json::json!({
                "project":project.as_str(),"attempt":attempt.as_str(),"sampledAtMs":metrics.sampled_at_ms,
                "generation":metrics.generation,"coverage":metrics.coverage,
                "cpuCores":metrics.cpu_cores,"rssBytes":metrics.process_rss_bytes
            }),
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
