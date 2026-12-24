use super::{PreviewController, PreviewLifecycleLease};
use crate::preview_provider::PreviewProviderRegistry;
use sdable_core::{
    ProjectId,
    action::ActionStepStatus as Step,
    authority::AttemptId,
    error::ErrorInput,
    runtime::ServiceRuntimeRef,
    runtime::{AttemptServiceBinding, ServiceRuntimeState as RuntimeState},
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
pub(crate) type StopObserver = Arc<dyn Fn(sdable_core::action::ActionStep) + Send + Sync>;
struct StopProgress<'a> {
    managed: Option<&'a crate::control_plane::domain_progress::DomainProgressProducer>,
    observer: Option<&'a (dyn Fn(sdable_core::action::ActionStep) + Send + Sync)>,
}
impl StopProgress<'_> {
    fn admit_children_blocking(
        &self,
        parent: &str,
        steps: Vec<sdable_core::action::ActionStep>,
    ) -> Result<(), ErrorInput> {
        self.managed.map_or(Ok(()), |progress| {
            progress.admit_children_blocking(parent, steps)
        })
    }
    fn tilt_returned(&self, result: &Result<bool, ErrorInput>) {
        let status = match result {
            Ok(true) => Step::Completed,
            Ok(false) => Step::Active,
            Err(_) => Step::Failed,
        };
        let detail = result
            .as_ref()
            .err()
            .map(|error| error.as_error().to_string());
        if let Some(managed) = self.managed {
            managed.observe("stop:tilt", status, detail.clone(), None);
        }
        if let Some(observer) = self.observer {
            observer(sdable_core::action::ActionStep {
                key: "stop:tilt".into(),
                status: if matches!(result, Ok(false)) {
                    Step::Pending
                } else {
                    status
                },
                detail: if matches!(result, Ok(false)) {
                    Some("本次尚未确认 Preview 控制进程收尾；等待服务关闭或原所有者完成收尾".into())
                } else {
                    detail
                },
                diagnostic: result.as_ref().err().map(|error| {
                    crate::response::diagnostic("stop_change_execution", error.clone())
                }),
                finished_at_ms: crate::control_plane::now_ms().ok(),
                ..Default::default()
            });
        }
    }
    fn observe(
        &self,
        key: &str,
        status: Step,
        detail: Option<String>,
        diagnostic: Option<sdable_core::error::ScopedError>,
    ) {
        if let Some(progress) = self.managed {
            progress.observe(key, status, detail.clone(), diagnostic.clone());
        }
        if let Some(observer) = self.observer {
            let at = crate::control_plane::now_ms().ok();
            observer(sdable_core::action::ActionStep {
                key: key.into(),
                status,
                detail,
                diagnostic: diagnostic.map(|error| {
                    serde_json::json!(crate::response::diagnostic("stop_change_execution", error))
                }),
                started_at_ms: (status == Step::Active).then_some(at).flatten(),
                finished_at_ms: matches!(status, Step::Completed | Step::Failed)
                    .then_some(at)
                    .flatten(),
                ..Default::default()
            });
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) enum AttemptStopMode {
    Explicit,
    Exit { force: bool },
}
#[derive(Default)]
pub(crate) struct AttemptStopOutcome {
    pub settled: Vec<AttemptServiceBinding>,
    pub pending: Vec<ServiceRuntimeRef>,
    pub failures: Vec<(ServiceRuntimeRef, ErrorInput)>,
    pub unscoped_failures: Vec<ErrorInput>,
}
impl AttemptStopOutcome {
    pub(crate) fn merge_native_report(
        mut self,
        project: &ProjectId,
        attempt: &AttemptId,
        report: crate::control_plane::shutdown::CloseReport,
        pending: Vec<ServiceRuntimeRef>,
    ) -> Self {
        for instance in pending {
            if !self.pending.contains(&instance) {
                self.pending.push(instance);
            }
        }
        for failure in report.failures {
            match failure.resource {
                Some(resource)
                    if resource.project == project.as_str()
                        && resource.target == "attemptServices"
                        && resource.resource == attempt.as_str()
                        && resource.service.is_some() =>
                {
                    match sdable_core::runtime::ServiceId::parse(resource.service.unwrap()) {
                        Ok(service) => self.failures.push((
                            ServiceRuntimeRef::new(attempt.clone(), service),
                            failure.error,
                        )),
                        Err(reason) => self.unscoped_failures.push(failure.error.context(format!(
                            "Native release Service identity unavailable: {reason}"
                        ))),
                    }
                }
                Some(resource) => self.unscoped_failures.push(
                    failure
                        .error
                        .context(format!("Native release scope: {resource:?}")),
                ),
                None => self.unscoped_failures.push(failure.error),
            }
        }
        self.settled.retain(|binding| {
            !self
                .pending
                .iter()
                .chain(self.failures.iter().map(|(instance, _)| instance))
                .any(|instance| {
                    binding.attempt_id == instance.attempt_id
                        && binding.service_id == instance.service_id
                })
        });
        self
    }

    pub(crate) fn require_settled(self) -> Result<Vec<AttemptServiceBinding>, ErrorInput> {
        let mut failures = self
            .failures
            .into_iter()
            .map(|(_, error)| error)
            .collect::<Vec<_>>();
        failures.extend(self.unscoped_failures);
        if !self.pending.is_empty() {
            failures.push(ErrorInput::from(
                "Attempt Preview resources are still closing; retry after their owners settle",
            ));
        }
        if failures.is_empty() {
            Ok(self.settled)
        } else {
            Err(ErrorInput::combined(
                "Attempt Preview stop is not fully confirmed",
                failures,
            ))
        }
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The Preview stop owner retains the lifecycle lease and returns the actual task to its result owner."
)]
pub(crate) fn spawn_close(
    controller: Arc<PreviewController>,
    providers: PreviewProviderRegistry,
    root: PathBuf,
    project: ProjectId,
    attempt: AttemptId,
    mode: AttemptStopMode,
    lease: PreviewLifecycleLease,
    nested_progress: bool,
    observer: Option<StopObserver>,
    recovery: Option<Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> (
    tauri::async_runtime::JoinHandle<Result<AttemptStopOutcome, ErrorInput>>,
    crate::control_plane::domain_progress::DomainProgressReceiver<
        crate::control_plane::domain_progress::DomainProgress,
    >,
) {
    let (producer, receiver) = crate::control_plane::domain_progress::channel();
    let task = tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        close_attempt_services_with_recovery(
            &controller,
            &providers,
            &root,
            &project,
            &attempt,
            mode,
            nested_progress.then_some(&producer),
            observer.as_deref(),
            recovery.as_ref(),
            None,
        )
    });
    (task, receiver)
}
pub(crate) fn close_attempt_services_admitted(
    controller: &PreviewController,
    providers: &PreviewProviderRegistry,
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    mode: AttemptStopMode,
    progress: Option<&crate::control_plane::domain_progress::DomainProgressProducer>,
) -> Result<AttemptStopOutcome, ErrorInput> {
    close_attempt_services_observed(
        controller, providers, root, project, attempt, mode, progress, None,
    )
}

pub(crate) fn close_attempt_services_observed(
    controller: &PreviewController,
    providers: &PreviewProviderRegistry,
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    mode: AttemptStopMode,
    managed: Option<&crate::control_plane::domain_progress::DomainProgressProducer>,
    observer: Option<&(dyn Fn(sdable_core::action::ActionStep) + Send + Sync)>,
) -> Result<AttemptStopOutcome, ErrorInput> {
    close_attempt_services_with_recovery(
        controller, providers, root, project, attempt, mode, managed, observer, None, None,
    )
}
pub(crate) fn close_attempt_services_with_continuation(
    controller: &PreviewController,
    providers: &PreviewProviderRegistry,
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    mode: AttemptStopMode,
    progress: Option<&crate::control_plane::domain_progress::DomainProgressProducer>,
    permit: &crate::control_plane::project_handle::ProjectContinuation,
) -> Result<AttemptStopOutcome, ErrorInput> {
    close_attempt_services_with_recovery(
        controller,
        providers,
        root,
        project,
        attempt,
        mode,
        progress,
        None,
        None,
        Some(permit),
    )
}

fn close_attempt_services_with_recovery(
    controller: &PreviewController,
    providers: &PreviewProviderRegistry,
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    mode: AttemptStopMode,
    managed: Option<&crate::control_plane::domain_progress::DomainProgressProducer>,
    observer: Option<&(dyn Fn(sdable_core::action::ActionStep) + Send + Sync)>,
    recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<AttemptStopOutcome, ErrorInput> {
    let result = (|| {
        let progress = StopProgress { managed, observer };
        let progress = (managed.is_some() || observer.is_some()).then_some(&progress);
        if let Some(observer) = observer {
            observer(sdable_core::action::ActionStep {
                key: "scope".into(),
                status: Step::Active,
                started_at_ms: crate::control_plane::now_ms().ok(),
                ..Default::default()
            });
        }
        let (targets, ordered, discovery_failures, mut discovery_errors) =
            close_targets_with_access(controller, root, project, attempt, recovery, permit)?;
        let force = !matches!(mode, AttemptStopMode::Exit { force: false });
        if matches!(mode, AttemptStopMode::Exit { .. }) {
            providers.begin_exit();
        }
        let mut results = BTreeMap::new();
        let mut inflight = false;
        for instance in &ordered {
            let key = format!("stop:{}", instance.service_id);
            let (binding, scope) = &targets[instance];
            if let Some(progress) = progress {
                progress.admit_children_blocking(&key, stop_children(&key, binding.is_some()))?;
            }
            report(progress, &key, Step::Active, None);
            let deadline = std::time::Instant::now() + Duration::from_secs(20);
            let result = loop {
                let mut entered = false;
                let result = controller.try_with_instance_operation(instance, || {
                    entered = true;
                    let close_key = format!("{key}/closeOwner");
                    report(progress, &close_key, Step::Active, None);
                    let projection = if let Some(binding) = binding {
                        update_for_access(controller, project, recovery, permit, |store| {
                            let mut current = store
                                .binding(attempt, &binding.service_id)
                                .ok_or("Runtime Binding disappeared during stop")?;
                            current.state = RuntimeState::Stopping;
                            current.phase = Some(sdable_core::runtime::ServiceRuntimePhase::Stop);
                            current.last_error = None;
                            current.failure_kind = None;
                            current.diagnostic = None;
                            store.settle_runtime_binding(binding, current)?;
                            Ok(())
                        })
                    } else {
                        Ok(())
                    };
                    let closed = providers.close_scope(scope, force);
                    let result = match (projection, closed) {
                        (Ok(()), closed) => closed,
                        (Err(primary), Err(handling)) => Err(ErrorInput::combined(
                            "Preview stop projection and cleanup failed",
                            vec![primary, handling],
                        )),
                        (Err(error), Ok(_)) => Err(error),
                    }
                    .map_err(stop_failure);
                    report_outcome(progress, &close_key, &result);
                    result
                });
                match result {
                    Ok(Some(result)) => break Ok(result),
                    Err(error) => {
                        let error = stop_failure(error);
                        if !entered {
                            report_failure(progress, &format!("{key}/closeOwner"), &error);
                        }
                        break Err(error);
                    }
                    Ok(None)
                        if matches!(mode, AttemptStopMode::Exit { force: true })
                            && std::time::Instant::now() < deadline =>
                    {
                        std::thread::sleep(Duration::from_millis(50))
                    }
                    Ok(None) => {
                        inflight = true;
                        break Ok(false);
                    }
                }
            };
            results.insert(instance.clone(), result);
        }
        if !discovery_errors.is_empty() {
            if let Ok(entries) =
                crate::resource_owner::scopes_for_attempt_outcomes(root, project, attempt)
            {
                if entries.iter().all(Result::is_ok) {
                    discovery_errors.clear();
                }
            }
        }
        report(progress, "stop:tilt", Step::Active, None);
        let tilt = if inflight || !discovery_errors.is_empty() || !discovery_failures.is_empty() {
            Ok(false)
        } else {
            crate::workspace_tilt::close_attempt(
                root,
                project,
                attempt,
                match mode {
                    AttemptStopMode::Explicit => crate::workspace_tilt::CloseMode::Explicit,
                    AttemptStopMode::Exit { force: false } => {
                        crate::workspace_tilt::CloseMode::Normal
                    }
                    AttemptStopMode::Exit { force: true } => {
                        crate::workspace_tilt::CloseMode::Force
                    }
                },
            )
        }
        .map_err(stop_failure);
        if let Some(progress) = progress {
            progress.tilt_returned(&tilt);
        }
        if ordered.is_empty() && discovery_failures.is_empty() && discovery_errors.is_empty() {
            return match tilt {
                Ok(true) => Ok(AttemptStopOutcome::default()),
                Ok(false) => {
                    Err("Attempt Tilt owner is still closing; retry after it settles".into())
                }
                Err(error) => Err(error),
            };
        }
        let mut outcome = AttemptStopOutcome {
            failures: discovery_failures,
            ..Default::default()
        };
        for instance in ordered {
            let result = match (results.remove(&instance).unwrap(), &tilt) {
                (Err(primary), Err(handling)) => Err(ErrorInput::combined(
                    "Preview owners could not close",
                    vec![primary, handling.clone()],
                )),
                (Err(error), _) => Err(error),
                (_, Err(error)) => Err(error.clone()),
                #[cfg(windows)]
                (Ok(false), Ok(true)) if !force => {
                    // Tilt may have finished the originally pending close.
                    // The exact ticket is checked again under the instance
                    // operation lock, without escalating an unrelated owner.
                    let scope = &targets[&instance].1;
                    controller
                        .try_with_instance_operation(&instance, || {
                            providers.close_scope(scope, false)
                        })
                        .map(|closed| closed.unwrap_or(false))
                        .map_err(stop_failure)
                }
                (Ok(service), Ok(supervisor)) => Ok(service && *supervisor),
            };
            let mut completion = result;
            if let Some(binding) = &targets[&instance].0 {
                let record_key = format!("stop:{}/recordBinding", instance.service_id);
                let recorded = controller
                    .try_with_instance_operation(&instance, || {
                        report(progress, &record_key, Step::Active, None);
                        update_for_access(controller, project, recovery, permit, |store| {
                            let current = store
                                .binding(attempt, &binding.service_id)
                                .ok_or("Runtime Binding disappeared during stop")?;
                            let owner_result =
                                record_stop_outcome(current, completion.clone(), |settled| {
                                    store.settle_runtime_binding(binding, settled.clone())?;
                                    Ok(())
                                });
                            if let Err(error) = &owner_result {
                                completion = Err(error.clone());
                            }
                            Ok(owner_result)
                        })
                    })
                    .map_err(stop_failure);
                match &recorded {
                    Ok(Some(_)) => report(progress, &record_key, Step::Completed, None),
                    Err(error) => report_failure(progress, &record_key, error),
                    Ok(None) => {}
                }
                match recorded {
                    Ok(Some(Ok(binding))) if matches!(&completion, Ok(true)) => {
                        outcome.settled.push(binding)
                    }
                    Ok(Some(Ok(_))) => outcome.pending.push(instance.clone()),
                    Ok(Some(Err(error))) => {
                        completion = Err(error.clone());
                        outcome.failures.push((instance.clone(), error));
                    }
                    Ok(None) => {
                        if let Err(error) = &completion {
                            outcome.failures.push((instance.clone(), error.clone()));
                        } else {
                            completion = Ok(false);
                        }
                        outcome.pending.push(instance.clone());
                    }
                    Err(recording) => {
                        let error = stop_recording_failure(completion.clone(), recording);
                        completion = Err(error.clone());
                        outcome.failures.push((instance.clone(), error));
                    }
                }
            } else {
                match &completion {
                    Ok(true) => {}
                    Ok(false) => outcome.pending.push(instance.clone()),
                    Err(error) => outcome.failures.push((
                        instance.clone(),
                        sdable_core::error::ErrorScope::named("stop_change_execution")
                            .capture(error.clone())
                            .into(),
                    )),
                }
            }
            report(
                progress,
                &format!("stop:{}", instance.service_id),
                match &completion {
                    Err(_) => Step::Failed,
                    Ok(true) => Step::Completed,
                    Ok(false) => Step::Active,
                },
                completion
                    .as_ref()
                    .err()
                    .map(|error| error.as_error().to_string()),
            );
        }
        if discovery_errors.is_empty() {
            Ok(outcome)
        } else {
            discovery_errors.extend(outcome.failures.into_iter().map(|(_, error)| error));
            discovery_errors.extend(outcome.unscoped_failures);
            Err(ErrorInput::combined(
                "Some Attempt resource owners could not be inspected; other known owners were closed",
                discovery_errors,
            ))
        }
    })();
    result.map_err(stop_failure)
}

fn stop_failure(error: ErrorInput) -> ErrorInput {
    sdable_core::error::ErrorScope::named("stop_change_execution")
        .capture(error)
        .into()
}

fn stop_children(parent: &str, has_binding: bool) -> Vec<sdable_core::action::ActionStep> {
    let child = |phase: &str, label: &str| sdable_core::action::ActionStep {
        key: format!("{parent}/{phase}"),
        parent_key: Some(parent.into()),
        label: Some(label.into()),
        ..Default::default()
    };
    let mut children = vec![child("closeOwner", "Close service resources")];
    if has_binding {
        children.push(child("recordBinding", "Save stop result"));
    }
    children
}
fn report(progress: Option<&StopProgress>, key: &str, status: Step, detail: Option<String>) {
    if let Some(progress) = progress {
        progress.observe(key, status, detail, None);
    }
}
fn report_failure(progress: Option<&StopProgress>, key: &str, error: &ErrorInput) {
    if let Some(progress) = progress {
        let original =
            sdable_core::error::ErrorScope::named("stop_change_execution").capture(error.clone());
        progress.observe(
            key,
            Step::Failed,
            Some(original.technical_detail.clone()),
            Some(original),
        );
    }
}
fn report_outcome(progress: Option<&StopProgress>, key: &str, result: &Result<bool, ErrorInput>) {
    match result {
        Ok(true) => report(progress, key, Step::Completed, None),
        Ok(false) => report(
            progress,
            key,
            Step::Active,
            Some("Resource close remains unconfirmed".into()),
        ),
        Err(error) => report_failure(progress, key, error),
    }
}
type CloseTargets = BTreeMap<
    ServiceRuntimeRef,
    (
        Option<AttemptServiceBinding>,
        crate::resource_owner::ResourceScope,
    ),
>;
pub(crate) fn close_targets_with_recovery(
    controller: &PreviewController,
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<
    (
        CloseTargets,
        Vec<ServiceRuntimeRef>,
        Vec<(ServiceRuntimeRef, ErrorInput)>,
        Vec<ErrorInput>,
    ),
    ErrorInput,
> {
    close_targets_with_access(controller, root, project, attempt, recovery, None)
}

fn update_for_access<T>(
    controller: &PreviewController,
    project: &ProjectId,
    recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
    update: impl FnOnce(&mut sdable_core::runtime::RuntimeStore) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    match permit {
        Some(permit) => controller.update_with_continuation(project, permit, update),
        None => controller.update_for_recovery(project, recovery, update),
    }
}

fn close_targets_with_access(
    controller: &PreviewController,
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<
    (
        CloseTargets,
        Vec<ServiceRuntimeRef>,
        Vec<(ServiceRuntimeRef, ErrorInput)>,
        Vec<ErrorInput>,
    ),
    ErrorInput,
> {
    let snapshot = match permit {
        Some(permit) => controller.snapshot_with_continuation(project, permit)?,
        None => controller.snapshot_for_recovery(project, recovery)?,
    };
    let mut targets = BTreeMap::new();
    for binding in snapshot.bindings_for_attempt(attempt) {
        if &binding.project_id != project {
            return Err("Attempt Service belongs to another project".into());
        }
        let instance = ServiceRuntimeRef::new(attempt.clone(), binding.service_id.clone());
        let scope = crate::service_bundle::resource_scope(root, &binding);
        targets.insert(instance, (Some(binding), scope));
    }
    let mut discovery_failures = Vec::new();
    let mut discovery_errors = Vec::new();
    let scopes = match crate::resource_owner::scopes_for_attempt_outcomes(root, project, attempt) {
        Ok(scopes) => scopes,
        Err(error) => {
            discovery_errors.push(error);
            Vec::new()
        }
    };
    for scope in scopes {
        let scope = match scope {
            Ok(scope) => scope,
            Err(error) => {
                discovery_errors.push(error);
                continue;
            }
        };
        let service = sdable_core::runtime::ServiceId::parse(&scope.service_id)
            .map_err(sdable_core::error::ErrorInput::message)?;
        let instance = ServiceRuntimeRef::new(attempt.clone(), service);
        let conflict = targets
            .get(&instance)
            .is_some_and(|(_, current)| current.generation() != scope.generation());
        if conflict {
            targets.remove(&instance);
            discovery_failures.push((instance, sdable_core::error::ErrorScope::named("stop_change_execution").message("Runtime Binding and durable owner refer to different generations; cleanup is not confirmed").into()));
            continue;
        }
        match targets.get_mut(&instance) {
            Some((_, current)) => *current = scope,
            None => {
                targets.insert(instance, (None, scope));
            }
        }
    }
    let services = snapshot
        .runtime_basis(attempt)
        .map(|basis| basis.effective_services)
        .unwrap_or_default();
    let ordered = stop_order(&services, &targets.keys().cloned().collect::<Vec<_>>())?;
    Ok((targets, ordered, discovery_failures, discovery_errors))
}

pub(crate) fn stop_order(
    services: &[sdable_core::runtime::ProjectServiceDefinition],
    bindings: &[ServiceRuntimeRef],
) -> Result<Vec<ServiceRuntimeRef>, ErrorInput> {
    let mut remaining = bindings.to_vec();
    let mut result = Vec::new();
    while !remaining.is_empty() {
        let index = remaining
            .iter()
            .position(|candidate| {
                !remaining.iter().any(|other| {
                    services
                        .iter()
                        .find(|service| service.id == other.service_id)
                        .is_some_and(|service| {
                            service
                                .depends_on_service_ids
                                .contains(&candidate.service_id)
                        })
                })
            })
            .ok_or("Service dependency cycle prevents safe stop")?;
        result.push(remaining.remove(index));
    }
    Ok(result)
}

pub(crate) fn record_stop_outcome(
    binding: AttemptServiceBinding,
    outcome: Result<bool, ErrorInput>,
    record: impl FnOnce(&AttemptServiceBinding) -> Result<(), ErrorInput>,
) -> Result<AttemptServiceBinding, ErrorInput> {
    let outcome = outcome.map_err(|error| {
        ErrorInput::from(
            sdable_core::error::ErrorScope::named("stop_change_execution").capture(error),
        )
    });
    let mut settled = binding;
    settled.phase = Some(sdable_core::runtime::ServiceRuntimePhase::Stop);
    match &outcome {
        Ok(true) => {
            settled.state = RuntimeState::Stopped;
            settled.endpoint = None;
            settled.resource_ref = None;
            settled.last_error = None;
            settled.failure_kind = None;
            settled.diagnostic = None;
            for observation in &mut settled.observations {
                observation.state = sdable_core::runtime::PreviewServiceState::Exited;
            }
            if let Some(preview) = settled.preview.as_mut() {
                preview.state = sdable_core::runtime::AttemptPreviewStatus::Stopped;
                preview.endpoint = None;
                preview.native_surface_ref = None;
                preview.error = None;
                preview.diagnostic = None;
            }
        }
        Ok(false) => {
            settled.state = RuntimeState::Stopping;
            settled.last_error = None;
            settled.failure_kind = None;
            settled.diagnostic = None;
        }
        Err(error) => {
            settled.state = RuntimeState::Failed;
            settled.failure_kind = Some(sdable_core::runtime::ServiceFailureKind::CleanupFailed);
            settled.last_error = Some(error.as_error().to_string());
            settled.diagnostic = Some(crate::response::diagnostic(
                "stop_change_execution",
                error.clone(),
            ));
        }
    }
    if let Err(error) = record(&settled) {
        return Err(stop_recording_failure(outcome, error));
    }
    outcome?;
    Ok(settled)
}

fn stop_recording_failure(outcome: Result<bool, ErrorInput>, error: ErrorInput) -> ErrorInput {
    let handling = sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error);
    match outcome {
        Err(primary) => ErrorInput::combined(
            "Preview cleanup result could not be recorded",
            vec![primary, handling.into()],
        ),
        Ok(_) => handling.into(),
    }
}

#[cfg(test)]
mod tests;
