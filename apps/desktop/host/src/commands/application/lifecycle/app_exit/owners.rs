use super::*;
use crate::control_plane::shutdown::{CloseReport, StopMode};

pub(super) async fn stop_app_work_with_mode(
    app: &tauri::AppHandle,
    terminate_finite: bool,
    force: bool,
    request_id: Option<&str>,
    retry: bool,
) -> Result<(AppExitResult, Option<u64>), ErrorInput> {
    if let Some(request_id) = request_id {
        if !app
            .state::<Arc<ExitCoordinator>>()
            .enter_closing(request_id)?
        {
            return Err("app close request is no longer current".into());
        }
    }
    let owner_mode = begin_owner_exit(app);
    let state = app.state::<RegistryState>();
    let mut failures = ExitFailures::default();
    match owner_mode {
        Ok(()) => {}
        Err(error) if !force => return Err(error),
        Err(error) => failures.record(None, "Could not establish force close mode".into(), error),
    }
    let mut notices = Vec::new();
    let progress =
        request_id.and_then(|request_id| progress::ShutdownProgress::for_request(app, request_id));
    let normal_exit = terminate_finite && !force && progress.is_some();
    let timeout = {
        let progress = progress.clone().filter(|_| normal_exit);
        move |label: &str| {
            if let Some(progress) = &progress {
                progress.observe_timeout(label)
            } else {
                false
            }
        }
    };
    let supervisor = crate::control_plane::task_supervisor::supervisor(app)?;
    let mut batch = ShutdownBatch::new(Arc::clone(&supervisor)).with_progress(progress.clone());
    let close_candidates = app
        .state::<crate::startup_preparation::StartupPreparation>()
        .project_close_candidates()?;
    let process_deadline = std::time::Instant::now() + Duration::from_secs(10);
    let process_observation = if terminate_finite || force {
        Some(crate::control_plane::process::request_stop(if force {
            StopMode::Force
        } else {
            StopMode::Normal
        }))
    } else {
        None
    };
    batch.start_report("processes", "受管进程", async move {
        match process_observation {
            Some(Ok(observation)) => observation.wait_settled(process_deadline).await,
            Some(Err(error)) => CloseReport::failed(error),
            None => {
                let _ = crate::control_plane::process::wait_for_idle(
                    process_deadline.saturating_duration_since(std::time::Instant::now()),
                )
                .await;
                OwnerCloseResult::Process(crate::control_plane::process::active_process_ids())
                    .report()
            }
        }
    });
    let discovery_deadline = std::time::Instant::now() + Duration::from_secs(10);
    let discovery_generation = state
        .agent_availability_generation
        .load(std::sync::atomic::Ordering::SeqCst);
    let refresh_app = app.clone();
    batch.start_report("agent-discovery", "Agent 可用性检查", async move {
        super::super::agent_availability::wait_settled(
            &refresh_app.state::<RegistryState>(),
            discovery_generation,
            discovery_deadline,
        )
        .await
    });
    let connector_app = app.clone();
    batch.start_report("connector-discovery", "Agent 连接器检查", async move {
        super::super::agent_connector_updates::wait_settled(
            &connector_app.state::<RegistryState>(),
            discovery_generation,
            discovery_deadline,
        )
        .await
    });

    let mut project_ids = std::collections::BTreeSet::new();
    match state.change.authority.projects() {
        Ok(projects) => project_ids.extend(
            projects
                .into_iter()
                .map(|project| project.as_str().to_string()),
        ),
        Err(error) => {
            failures.record(None, "Could not inspect activated Projects".into(), error);
        }
    }
    let active_turns = match state.sessions.active_turn_sessions() {
        Ok(turns) => {
            project_ids.extend(
                turns
                    .iter()
                    .map(|(project, _)| project.as_str().to_string()),
            );
            turns
        }
        Err(error) => {
            failures.record(None, "Could not inspect active Agent Turns".into(), error);
            Vec::new()
        }
    };
    if let Ok(registry) = state.execution_registry.lock() {
        project_ids.extend(
            registry
                .starting_projects
                .keys()
                .chain(registry.stopping_projects.iter())
                .chain(registry.removing_projects.iter())
                .chain(registry.revising_changes.iter().map(|(project, _)| project))
                .map(|project| project.as_str().to_string()),
        );
    } else {
        failures.record(
            None,
            "Could not inspect active Project execution".into(),
            ErrorInput::from("execution registry lock poisoned"),
        );
    }
    project_ids.extend(
        close_candidates
            .into_iter()
            .map(|id| id.as_str().to_owned()),
    );
    let signal_projects = active_turns
        .iter()
        .map(|(project, _)| project)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    if !signal_projects.is_empty() {
        let signal_app = app.clone();
        match crate::control_plane::blocking::run("App exit Agent Turn stop signals", move || {
            let state = signal_app.state::<RegistryState>();
            let mut errors = Vec::new();
            for project in signal_projects {
                if let Err(error) = state.sessions.signal_project_turns(&project) {
                    errors.push(error.context(format!(
                        "Project {} Turn stop signal failed",
                        project.as_str()
                    )));
                }
            }
            Ok(errors)
        })
        .await
        {
            Ok(errors) => {
                for error in errors {
                    failures.record(None, "Could not notify active Agent Turns".into(), error);
                }
            }
            Err(error) => {
                failures.record(None, "Could not notify active Agent Turns".into(), error);
            }
        }
    }
    let connection_deadline = std::time::Instant::now() + Duration::from_secs(10);
    let connection_observation = state.sessions.request_stop_connections(
        supervisor.as_ref(),
        if force {
            StopMode::Force
        } else {
            StopMode::Normal
        },
        connection_deadline,
        retry,
    );
    batch.start_report("connections", "Agent 连接", async move {
        match connection_observation {
            Err(error) => CloseReport::failed(error),
            Ok(observation) => {
                observation
                    .wait_for_receipt(connection_deadline, |_| normal_exit)
                    .await
            }
        }
    });
    let preview_app = app.clone();
    let previews =
        crate::control_plane::blocking::run("App exit Preview cleanup observation", move || {
            crate::control_plane::exit::pending_project_previews(
                &preview_app.state::<RegistryState>(),
            )
        })
        .await;
    let previews = failures.observe(previews, "Could not inspect Preview cleanup work");
    drop(state);

    let mut connection_recovery = Vec::new();
    let mut stopped_project_count = 0;
    let operation = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    for project_id in &project_ids {
        let project_id = project_id.clone();
        let command_id = request_id
            .map(str::to_owned)
            .unwrap_or_else(|| format!("app-stop:{operation}:{project_id}"));
        let project_app = app.clone();
        let project_name = app
            .state::<RegistryState>()
            .registry
            .lock()
            .ok()
            .and_then(|registry| {
                registry
                    .projects()
                    .iter()
                    .find(|project| project.id.as_str() == project_id)
                    .map(|project| project.name.clone())
            });
        let label = project_execution_stop::progress::project_label(project_name.as_deref());
        let observation = crate::startup_preparation::StartupPreparation::request_project_close(
            &project_app,
            &ProjectId::from(project_id.clone()),
            &command_id,
            force,
            retry,
            false,
            None,
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(35);
        batch.start_report_with_detail(
            format!("project:{project_id}"),
            label,
            Some(format!("项目 ID：{project_id}")),
            async move {
                match observation {
                    Ok(observation) => {
                        observation
                            .wait_for_receipt(deadline, |_| normal_exit)
                            .await
                    }
                    Err(error) => CloseReport::failed(error),
                }
            },
        );
    }
    let orphan_attempts = previews
        .unwrap_or_default()
        .into_iter()
        .filter(|binding| !project_ids.contains(binding.project_id.as_str()))
        .map(|binding| (binding.project_id, binding.attempt_id))
        .collect::<std::collections::BTreeSet<_>>();
    for (project, attempt) in orphan_attempts {
        let preview_app = app.clone();
        let key = format!("preview:{}:{}", project.as_str(), attempt.as_str());
        let label = format!("Preview Attempt {}", attempt.as_str());
        let observation = super::super::attempt_runtime_stop::request_stop_for_exit(
            preview_app,
            project,
            attempt,
            if force {
                StopMode::Force
            } else {
                StopMode::Normal
            },
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(35);
        batch.start_report(key, label, async move {
            match observation {
                Ok(observation) => {
                    observation
                        .wait_for_receipt(deadline, |_| normal_exit)
                        .await
                }
                Err(error) => CloseReport::failed(error),
            }
        });
    }
    if terminate_finite && !force {
        if let Some(progress) = &progress {
            failures.observe(
                progress.phase(AppExitPhase::DisconnectingAgents),
                "Could not publish Agent disconnection progress",
            );
        }
    }
    for (key, report) in batch.collect_with_late_receipts(&timeout).await {
        if key.starts_with("project:") && report.settled() {
            stopped_project_count += 1;
        }
        connection_recovery.extend(report.recovery);
        notices.extend(report.pending);
        for failure in report.failures {
            failures.record(failure.resource, failure.summary, failure.error);
        }
    }
    let preview_app = app.clone();
    let pending =
        crate::control_plane::blocking::run("App exit Preview cleanup confirmation", move || {
            crate::control_plane::exit::pending_project_previews(
                &preview_app.state::<RegistryState>(),
            )
        })
        .await;
    if let Some(pending) = failures.observe(pending, "Could not confirm Preview cleanup") {
        for binding in pending {
            let notice = format!(
                "Preview {} / {} is still closing",
                binding.attempt_id.as_str(),
                binding.service_id.as_str()
            );
            if !notices.contains(&notice) {
                notices.push(notice);
            }
        }
    }
    if terminate_finite && !force {
        if let Some(progress) = &progress {
            failures.observe(
                progress.phase(AppExitPhase::Finishing),
                "Could not publish final exit progress",
            );
        }
    }
    if !force {
        let native_deadline = std::time::Instant::now() + Duration::from_secs(35);
        let runtime = Arc::clone(&app.state::<RegistryState>().runtime);
        let native_progress = progress.as_ref().map(|progress| {
            progress.owner(
                "native-release".into(),
                "核查剩余原生 Preview 控制权".into(),
            )
        });
        if let Some(progress) = &native_progress {
            progress.started();
        }
        let native_observation = if let Some(progress) = &progress {
            progress
                .coordinator
                .with_owner_round(&progress.request_id, progress.round, || {
                    runtime.request_stop_native_releases(app, None)
                })
        } else if request_id.is_some() {
            Err(ErrorInput::message(
                "Exit owner observation identity is unavailable",
            ))
        } else {
            runtime.request_stop_native_releases(app, None).map(Some)
        };
        let native_report = match native_observation {
            Ok(Some(observation)) => observation.wait_settled(native_deadline).await,
            Ok(None) => {
                let mut result = failures.into_result(stopped_project_count, connection_recovery);
                result.notices = notices;
                return Ok((result, progress.as_ref().map(|progress| progress.round)));
            }
            Err(error) => CloseReport::failed(error),
        };
        if let Some(progress) = native_progress {
            progress.returned(&Ok(native_report.clone()));
        }
        let process_progress = progress
            .as_ref()
            .map(|progress| progress.owner("process-results".into(), "进程结果接收".into()));
        if let Some(progress) = &process_progress {
            progress.started();
        }
        let reception_deadline = std::time::Instant::now() + Duration::from_secs(10);
        let process_report =
            crate::control_plane::process::wait_tasks_settled(reception_deadline).await;
        if let Some(progress) = process_progress {
            progress.returned(&Ok(process_report.clone()));
        }
        let root_progress = progress
            .as_ref()
            .map(|progress| progress.owner("host-results".into(), "Host 结果结算".into()));
        if let Some(progress) = &root_progress {
            progress.started();
        }
        let root_report = supervisor.close_report(reception_deadline).await;
        if let Some(progress) = root_progress {
            progress.returned(&Ok(root_report.clone()));
        }
        for report in [native_report, process_report, root_report] {
            notices.extend(report.pending);
            for failure in report.failures {
                failures.record(failure.resource, failure.summary, failure.error);
            }
        }
    }
    if !force {
        let state = app.state::<RegistryState>();
        if let Some(remaining) = failures.observe(
            super::post_close_live_notices(&state),
            "Could not confirm remaining live owners",
        ) {
            for notice in remaining {
                if !notices.contains(&notice) {
                    notices.push(notice);
                }
            }
        }
    }
    let mut result = failures.into_result(stopped_project_count, connection_recovery);
    result.notices = notices;
    Ok((result, progress.as_ref().map(|progress| progress.round)))
}
