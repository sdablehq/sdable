use super::acceptance_effects::AcceptFailure;
use super::*;
use sdable_core::{acceptance::AcceptProgress, error::ErrorInput};

pub(super) fn observe_cleanup_target(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    basis: &sdable_core::git_material::WorkspaceCleanupBasis,
) -> Result<(), ErrorInput> {
    git.verify_workspace_cleanup_eligible(source, basis)
        .map_err(ErrorInput::source)
}
pub(super) fn read(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<AcceptProgress, ErrorInput> {
    super::acceptance_execution::read_authority(&state.change, project, |authority| {
        authority
            .accept_progress(change)?
            .ok_or_else(|| ErrorInput::from("Accept progress is missing"))
    })
}

pub(super) fn validate_force(
    previous: Option<&sdable_core::acceptance::AcceptClosing>,
    requested: Option<&[sdable_core::acceptance::AcceptClosingRemaining]>,
) -> Result<(), ErrorInput> {
    let Some(requested) = requested else {
        return Ok(());
    };
    let previous = previous.ok_or("Force requires the original normal-close observation")?;
    if requested.is_empty()
        || requested.iter().any(|item| {
            !previous.remaining.iter().any(|prior| {
                prior.session_id == item.session_id
                    && prior.instance_id == item.instance_id
                    && prior.observation_id == item.observation_id
            })
        })
    {
        return Err(
            "Force scope no longer matches the persisted remaining connection observations".into(),
        );
    }
    Ok(())
}

pub(super) fn remove_worktree(
    git: &crate::git::GitSession,
    owner: &mut control_plane::managed_execution::ManagedExecution<'_>,
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    source: &std::path::Path,
    workspace_id: &str,
    expected_commit: &str,
    expected_common: Option<&std::path::Path>,
    key: &str,
) -> Result<(), ErrorInput> {
    let cleanup_started = std::time::Instant::now();
    let path = crate::git::workspace_path(source, workspace_id).map_err(ErrorInput::source)?;
    owner.refresh_accept_receipt()?;
    owner.admit_children(
        "cleanupWorktree",
        vec![sdable_core::action::ActionStep {
            key: key.into(),
            label: Some(path.to_string_lossy().into_owned()),
            ..Default::default()
        }],
    )?;
    let app = state.app_handle.clone();
    let project = project.clone();
    let change = change.clone();
    let source = source.to_path_buf();
    let workspace_id = workspace_id.to_owned();
    let expected_commit = expected_commit.to_owned();
    let expected_common = expected_common.map(std::path::Path::to_path_buf);
    let key = key.to_owned();
    let slot = Arc::new(std::sync::Mutex::new(None));
    let signal = Arc::new(tokio::sync::Notify::new());
    let git = git
        .with_cleanup_started(cleanup_started)
        .with_cleanup_progress(slot.clone(), Some(signal.clone()));
    git.prepare_cleanup_progress()?;
    owner.start_child(&key)?;
    let (result, projection_errors) = owner.domain_progress(|producer| async move {
        use sdable_core::action::ActionStepStatus;
        use sdable_core::error::ErrorScope;
        producer.observe(&key, ActionStepStatus::Active, Some("正在核验工作区清理依据".into()), None);
        let work = async move {
            let state = app.state::<RegistryState>();
            let guard = state.change.retire_workspace_until(&project, &change, git.cleanup_deadline(), || git.check_cleanup_wait()).await?;
            control_plane::blocking::run("Accept workspace cleanup", move || {
                let _guard = guard;
                if let Some(common) = expected_common {
                    let basis = sdable_core::git_material::WorkspaceCleanupBasis { workspace_id, common_directory: common, commit: expected_commit };
                    git.remove_workspace_with_basis(&source, &basis).map_err(ErrorInput::source)
                } else {
                    git.remove_temporary_workspace(&source, &workspace_id, &expected_commit).map_err(ErrorInput::source)
                }
            }).await
        };
        tokio::pin!(work);
        let mut last_stage = None;
        let mut last_warning = false;
        let mut last_stopping = false;
        let mut last_failure = None;
        let mut last_publish = std::time::Instant::now() - std::time::Duration::from_secs(5);
        let result = loop {
            tokio::select! {
                result = &mut work => break result,
                _ = async { tokio::select! { _ = signal.notified() => (), _ = tokio::time::sleep(std::time::Duration::from_secs(5)) => () } } => {
                    let snapshot = slot.lock().ok().and_then(|slot| slot.clone()).and_then(|progress| progress.snapshot().ok());
                    if let Some(snapshot) = snapshot {
                        let failure_id = snapshot.failure.as_ref().and_then(|error| error.error_id()).map(str::to_owned);
                        if last_stage != Some(snapshot.stage) || last_warning != snapshot.warning || last_stopping != snapshot.stopping || last_failure != failure_id || last_publish.elapsed() >= std::time::Duration::from_secs(5) {
                            last_stage = Some(snapshot.stage); last_warning = snapshot.warning; last_publish = std::time::Instant::now();
                            last_stopping = snapshot.stopping; last_failure = failure_id;
                            producer.observe(&key, ActionStepStatus::Active, Some(cleanup_detail(&snapshot)), snapshot.failure.clone());
                        }
                    }
                }
            }
        };
        let snapshot = slot.lock().ok().and_then(|slot| slot.clone()).and_then(|progress| progress.snapshot().ok());
        let detail = snapshot.as_ref().map(cleanup_detail);
        match result {
            Ok(()) => { producer.observe(&key, ActionStepStatus::Completed, detail, None); Ok(()) }
            Err(error) => {
                let failure = ErrorScope::named("acceptFailed").capture(error);
                producer.observe(&key, ActionStepStatus::Failed, detail, Some(failure.clone()));
                Err(failure)
            }
        }
    });
    for error in &projection_errors {
        control_plane::task_supervisor::report(
            &state.app_handle,
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error.clone()),
        );
    }
    match (result, projection_errors.is_empty()) {
        (Ok(value), true) => Ok(value),
        (Ok(_), false) => Err(ErrorInput::combined(
            "工作区清理结果无法完整投影",
            projection_errors,
        )),
        (Err(mut primary), _) => {
            for error in projection_errors {
                primary.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
                );
            }
            Err(primary.into())
        }
    }
}

fn cleanup_detail(snapshot: &crate::git::CleanupSnapshot) -> String {
    use crate::git::CleanupStage;
    let stage = match snapshot.stage {
        CleanupStage::WaitingUsers => "等待工作区使用者收束",
        CleanupStage::Queued => "等待仓库写入资格",
        CleanupStage::Qualification => "核验工作区身份",
        CleanupStage::Deleting => "删除工作区文件",
        CleanupStage::GitFinalization => "清理 Git 登记和引用",
        CleanupStage::Verification => "核验清理结果",
        CleanupStage::Complete => "清理后置条件已确认",
    };
    let last = snapshot
        .last_success_ms
        .map(cleanup_time)
        .unwrap_or_else(|| "尚无成功删除观察".into());
    let warning = if snapshot.warning {
        "；暂未观察到新的成功删除"
    } else {
        ""
    };
    let stopping = if snapshot.stopping {
        "；正在停止并等待原进程确认退出"
    } else {
        ""
    };
    let idle_limit = if snapshot.stage == CleanupStage::Deleting {
        "无进展提示 60 秒、停止 180 秒"
    } else {
        "无进展期限仅适用于文件删除阶段"
    };
    format!(
        "{stage}；本轮成功删除 {} 项；最近成功时间：{last}；观察时间：{}；已用 {} 秒；{idle_limit}；总期限 {} 秒{warning}{stopping}",
        snapshot.count,
        cleanup_time(snapshot.observed_ms),
        snapshot.elapsed_ms / 1000,
        snapshot.total_ms / 1000
    )
}

#[cfg(unix)]
fn cleanup_time(milliseconds: u64) -> String {
    let Ok(seconds) = libc::time_t::try_from(milliseconds / 1000) else {
        return format!("{milliseconds} ms");
    };
    let mut value = std::mem::MaybeUninit::<libc::tm>::uninit();
    if unsafe { libc::gmtime_r(&seconds, value.as_mut_ptr()) }.is_null() {
        return format!("{milliseconds} ms");
    }
    let value = unsafe { value.assume_init() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} UTC",
        value.tm_year + 1900,
        value.tm_mon + 1,
        value.tm_mday,
        value.tm_hour,
        value.tm_min,
        value.tm_sec,
        milliseconds % 1000
    )
}
#[cfg(not(unix))]
fn cleanup_time(milliseconds: u64) -> String {
    format!("{milliseconds} ms")
}

pub(super) fn stop_accept_change_sessions(
    owner: &mut control_plane::managed_execution::ManagedExecution<'_>,
    force: Option<&[sdable_core::acceptance::AcceptClosingRemaining]>,
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    lease: &sdable_core::authority::WriterLease,
    receipt_command_id: &str,
) -> Result<bool, AcceptFailure> {
    use sdable_core::acceptance::{AcceptStep, AcceptStepState};
    let progress = super::acceptance_execution::read_authority(
        &state.change,
        project_id,
        |authority| {
            authority
                .accept_progress(change_id)
                .map_err(ErrorInput::from)?
                .ok_or_else(|| ErrorInput::from("Accept progress is missing"))
        },
    )?;
    if progress
        .step(AcceptStep::StopChangeSessions)
        .is_some_and(|item| item.state == AcceptStepState::Completed)
    {
        return Ok(true);
    }
    if progress
        .step(AcceptStep::StopChangeSessions)
        .is_none_or(|item| item.receipt_id.is_none() || item.state == AcceptStepState::Failed)
    {
        super::acceptance_execution::lock_authority(
            &state.change,
            project_id,
            |authority| {
                let command = sdable_core::authority::CommandId::from(format!(
                    "{}:{}",
                    receipt_command_id,
                    accept_step_key(AcceptStep::StopChangeSessions)
                ));
                let mut next = authority
                    .begin_change(project_id, change_id, &[command.clone()], &[])
                    .map_err(ErrorInput::from)?;
                let receipt = next.prepare_change_effect(
                    command,
                    lease,
                    change_id,
                    accept_step_description(
                        project_id,
                        change_id,
                        progress.revision,
                        receipt_command_id,
                        AcceptStep::StopChangeSessions,
                    ),
                )?;
                let mut updated = progress;
                updated.ensure_terminal_session_step();
                updated
                    .step_mut(AcceptStep::StopChangeSessions)
                    .expect("terminal step exists")
                    .receipt_id = Some(receipt.id);
                let item = updated
                    .step_mut(AcceptStep::StopChangeSessions)
                    .expect("terminal step exists");
                item.state = AcceptStepState::Pending;
                item.error = None;
                item.result = None;
                updated.failed = false;
                updated.failure = None;
                next.set_accept_progress(updated)?;
                next.commit()?;
                Ok(())
            },
        )?;
        emit_change_projection_invalidation(state, project_id);
        state.publish_change_summaries(project_id, std::slice::from_ref(change_id));
    }
    super::acceptance_execution::lock_authority(&state.change, project_id, |authority| {
        let mut next = authority.begin_change(project_id, change_id, &[], &[])?;
        let mut progress = next
            .accept_progress(change_id)
            .ok_or("Accept progress is missing")?;
        progress.begin_closing_observation();
        next.set_accept_progress(progress)?;
        next.commit()?;
        Ok(())
    })?;
    super::acceptance_execution::checkpoint(AcceptStep::StopChangeSessions)?;
    super::acceptance_execution::mark_step(
        state,
        project_id,
        change_id,
        AcceptStep::StopChangeSessions,
    )?;
    super::acceptance_execution::publish_progress();
    let previous = super::acceptance_execution::read_authority(
        &state.change,
        project_id,
        |authority| Ok(authority.accept_progress(change_id)?.and_then(|p| p.closing)),
    )?;
    let permit = super::acceptance_execution::continuation(project_id)?;
    let scope = sdable_core::session::SessionReadScope::Change(change_id.clone());
    let session_store = match permit.as_ref() {
        Some(permit) => state
            .sessions
            .read_continuation_scope(project_id, &scope, permit)?,
        None => state.sessions.read_scope(project_id, &scope)?,
    };
    let session_records = session_store
        .sessions_for_project(project_id)
        .into_iter()
        .filter(|session| session.change_id() == Some(change_id))
        .collect::<Vec<_>>();
    let sessions = session_records
        .iter()
        .map(|session| session.id.clone())
        .collect::<Vec<_>>();
    let ids = sessions
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect::<Vec<_>>();
    let unproven = session_records
        .iter()
        .filter(|session| {
            matches!(
                session.status,
                sdable_core::session::SessionStatus::Connecting
                    | sdable_core::session::SessionStatus::Connected
            ) || state.sessions.has_active_turn(session.id.as_str())
        })
        .map(|session| session.id.as_str().to_owned())
        .collect::<Vec<_>>();
    let previous = Some(state.sessions.prepare_session_closing(
        &ids,
        &unproven,
        previous.as_ref(),
    )?);
    super::acceptance_execution::lock_authority(&state.change, project_id, |authority| {
        let mut next = authority.begin_change(project_id, change_id, &[], &[])?;
        let mut progress = next
            .accept_progress(change_id)
            .ok_or("Accept progress is missing")?;
        progress.closing = previous.as_deref().cloned();
        next.set_accept_progress(progress)?;
        next.commit()?;
        Ok(())
    })?;
    super::acceptance_effects::remember_turn_admission(state, project_id, change_id, true)?;
    let mut notifications = Ok(());
    for session in &sessions {
        notifications = combine(
            notifications,
            match permit.as_ref() {
                Some(permit) => state.sessions.signal_sessions_with_continuation(
                    project_id,
                    std::slice::from_ref(session),
                    permit,
                ),
                None => state
                    .sessions
                    .signal_sessions(std::slice::from_ref(session)),
            },
        );
    }

    let controller = Arc::clone(&state.sessions);
    let requested = force.map(<[_]>::to_vec);
    let deadline = super::acceptance_execution::closing_deadline()?;
    let runtime = super::acceptance_execution::load_runtime(state, project_id, change_id)?;
    let attempt = runtime.attempt.ok_or("Accept has no Attempt")?.id;
    let preview = Arc::clone(&state.runtime);
    let root = super::acceptance_execution::preview_runtime(state, project_id)?;
    let providers = state.preview_providers.with_runtime_root(root.clone());
    let project = project_id.clone();
    let app = state.app_handle.clone();
    let resource_permit = permit.clone();
    owner.refresh_accept_receipt().map_err(AcceptFailure)?;
    let (result, projection_errors) = owner.domain_progress(|producer| async move {
        let producer = Arc::new(producer);
        let connections_progress = Arc::clone(&producer);
        let connections = control_plane::blocking::run("Accept connection close", move || {
            let closing = match requested {
                Some(ref requested) => controller.force_session_runtimes(
                    requested,
                    previous.as_ref(),
                    deadline,
                    Some((&connections_progress, "stopChangeSessions")),
                ),
                None => controller.close_session_runtimes(
                    &ids,
                    previous.as_ref(),
                    deadline,
                    Some((&connections_progress, "stopChangeSessions")),
                ),
            }?;
            Ok(closing)
        });
        let resources = async move {
            producer
                .admit_children("stopChangeSessions", vec![attempt_resources_step()])
                .await?;
            producer.observe(
                "acceptAttemptResources",
                sdable_core::action::ActionStepStatus::Active,
                None,
                None,
            );
            let native = preview
                .finish_native_releases(&app, Some(&attempt), Duration::from_secs(10))
                .await;
            let closed = control_plane::blocking::run("Accept Attempt close", move || {
                let _lease = preview.begin_stop_lifecycle(&attempt)?;
                match resource_permit.as_ref() {
                    Some(permit) => {
                        control_plane::preview::stopping::close_attempt_services_with_continuation(
                            &preview,
                            &providers,
                            &root,
                            &project,
                            &attempt,
                            super::attempt_runtime_stop::AttemptStopMode::Explicit,
                            None,
                            permit,
                        )
                    }
                    None => super::attempt_runtime_stop::close_attempt_services_admitted(
                        &preview,
                        &providers,
                        &root,
                        &project,
                        &attempt,
                        super::attempt_runtime_stop::AttemptStopMode::Explicit,
                        None,
                    ),
                }?
                .require_settled()
            })
            .await;
            let result = combine(closed.map(|_| ()), native);
            let diagnostic = result.as_ref().err().map(|error| {
                sdable_core::error::ErrorScope::named("acceptFailed").capture(error.clone())
            });
            producer.observe(
                "acceptAttemptResources",
                if result.is_ok() {
                    sdable_core::action::ActionStepStatus::Completed
                } else {
                    sdable_core::action::ActionStepStatus::Failed
                },
                None,
                diagnostic,
            );
            result
        };
        let (connections, resources) = tokio::join!(connections, resources);
        Ok((connections, resources))
    });
    for error in projection_errors {
        control_plane::task_supervisor::report(
            &state.app_handle,
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
        );
    }
    let (connections, resources) = result.map_err(AcceptFailure)?;
    let known_closing = connections.as_ref().ok().cloned();
    let quiet_result = state.sessions.wait_for_sessions_inactive(
        &sessions,
        deadline.saturating_duration_since(std::time::Instant::now()),
    );
    let quiet = quiet_result.as_ref().copied().unwrap_or(false);
    let tail = combine(notifications, quiet_result.map(|_| ()));

    let combined = save_after_observation(
        combine(combine(connections, resources), tail),
        || {
            if let Some(closing) = known_closing.as_ref() {
                super::acceptance_execution::lock_authority(
                    &state.change,
                    project_id,
                    |authority| {
                        let mut next = authority.begin_change(project_id, change_id, &[], &[])?;
                        let mut progress = next
                            .accept_progress(change_id)
                            .ok_or("Accept progress is missing")?;
                        progress.closing = Some(closing.clone());
                        next.set_accept_progress(progress)?;
                        next.commit()?;
                        Ok(())
                    },
                )?;
            }
            Ok(())
        },
        || {
            session_records::save(
                owner,
                &state.change,
                &state.sessions,
                project_id,
                change_id,
                &sessions,
                known_closing.as_ref(),
                permit.as_ref(),
                || emit_session_projection_invalidation(state, project_id),
            )
        },
    );
    let complete = quiet
        && combined
            .as_ref()
            .is_ok_and(|closing| closing.remaining.is_empty());
    let operation_failure = combined
        .as_ref()
        .err()
        .map(|error| sdable_core::error::ErrorScope::named("acceptFailed").capture(error.clone()));
    let progress_result =
        super::acceptance_execution::lock_authority(&state.change, project_id, |authority| {
        let mut next = authority.begin_change(project_id, change_id, &[], &[])?;
        let mut progress = next
            .accept_progress(change_id)
            .ok_or("Accept progress is missing")?;
        if let Some(closing) = known_closing.as_ref() {
            progress.closing = Some(closing.clone());
        }
        let failure = operation_failure.as_ref().map(|error| serde_json::json!({"code":error.code,"data":error.diagnostic_data(),"message":error.technical_detail}))
        .or_else(|| progress.closing.as_ref().and_then(|closing| closing.remaining.iter().find_map(|item| item.diagnostic.clone())));
        progress.failed = failure.is_some();
        progress.failure = failure
            .as_ref()
            .and_then(|value| value.get("message"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let awaiting_decision = !complete && !progress.failed;
        if let Some(item) = progress.step_mut(AcceptStep::StopChangeSessions) {
            if failure.is_some() {
                item.diagnostic = failure;
            }
            item.error = None;
            item.result = if awaiting_decision {
                Some(
                    if !quiet {
                        "Waiting for the original Session Turns and queues to stop writing"
                    } else {
                        "Normal close observation ended with remaining connection responsibilities"
                    }
                    .into(),
                )
            } else {
                None
            };
        }
        next.set_accept_progress(progress)?;
        next.commit()?;
        Ok(())
    });
    let combined = combine(combined, progress_result);

    let settlement = if complete && combined.is_ok() {
        super::acceptance_execution::settle_step(
            state,
            lease,
            change_id,
            AcceptStep::StopChangeSessions,
            sdable_core::authority::ReceiptState::Settled,
            Some(format!("{} Change sessions closed", sessions.len())),
            None,
        )
        .map(|_| ())
    } else {
        Ok(())
    };
    super::acceptance_execution::publish_progress();
    combine(combined, settlement)?;
    Ok(complete)
}

fn combine<T>(
    primary: Result<T, ErrorInput>,
    secondary: Result<(), ErrorInput>,
) -> Result<T, ErrorInput> {
    match (primary, secondary) {
        (result, Ok(())) => result,
        (Ok(_), Err(error)) => Err(error),
        (Err(primary), Err(secondary)) => {
            let mut primary =
                sdable_core::error::ErrorScope::named("acceptFailed").capture(primary);
            primary.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(secondary),
            );
            Err(primary.into())
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

fn attempt_resources_step() -> sdable_core::action::ActionStep {
    sdable_core::action::ActionStep {
        key: "acceptAttemptResources".into(),
        label: Some("Close Attempt runtime users".into()),
        depends_on: Some(Vec::new()),
        ..Default::default()
    }
}

mod session_records;

fn save_after_observation<T>(
    prior: Result<T, ErrorInput>,
    persist_observation: impl FnOnce() -> Result<(), ErrorInput>,
    save_sessions: impl FnOnce() -> Result<(), ErrorInput>,
) -> Result<T, ErrorInput> {
    match persist_observation() {
        Ok(()) => combine(prior, save_sessions()),
        Err(error) => combine(prior, Err(error)),
    }
}
