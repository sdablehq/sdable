use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};

struct HistoryReadLease {
    controller: Arc<agent_runtime::SessionController>,
    session_id: String,
    page: Option<agent_runtime::AgentNativeHistoryRequest>,
    complete: bool,
}

impl HistoryReadLease {
    fn page(
        controller: Arc<agent_runtime::SessionController>,
        session_id: String,
        request: agent_runtime::AgentNativeHistoryRequest,
    ) -> Self {
        Self {
            controller,
            session_id,
            page: Some(request),
            complete: false,
        }
    }

    fn replay(controller: Arc<agent_runtime::SessionController>, session_id: String) -> Self {
        Self {
            controller,
            session_id,
            page: None,
            complete: false,
        }
    }

    fn disarm(&mut self) {
        self.complete = true;
    }

    fn fail(&mut self, input: ErrorInput, retryable: bool) -> Result<(), ErrorInput> {
        let mut primary = ErrorScope::named("list_agent_events").capture(input);
        let result = match &self.page {
            Some(request) => self.controller.finish_native_history_page_error(
                &self.session_id,
                request,
                primary.clone().into(),
                retryable,
            ),
            None => self.controller.finish_history_load_with_error(
                &self.session_id,
                primary.clone().into(),
                retryable,
            ),
        };
        self.disarm();
        result.map_err(|handling| {
            primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
            primary.into()
        })
    }
}

impl Drop for HistoryReadLease {
    fn drop(&mut self) {
        if !self.complete {
            let input = ErrorScope::named("list_agent_events")
                .message("Agent history read was interrupted")
                .into();
            if let Err(error) = self.fail(input, true) {
                let mut error = ErrorScope::named("list_agent_events").capture(error);
                crate::runtime_log::host_diagnostics::record(&mut error);
            }
        }
    }
}

#[tauri::command(async, root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn list_agent_events(
    state: State<'_, RegistryState>,
    session_id: String,
    before_cursor: Option<String>,
    limit: Option<usize>,
    retry_history: Option<bool>,
    restore_agent_history: Option<bool>,
    include_definition_materials: Option<bool>,
) -> Result<AgentEventPage, crate::response::CommandError> {
    crate::command_error_scope!("list_agent_events", async {
        let session_id = sdable_core::session::SessionId::from(session_id);
        let session = ensure_registered_session(&state, &session_id)?;
        if restore_agent_history == Some(false) {
            return super::session_history_projection::page(
                &state,
                &session_id,
                before_cursor.as_deref(),
                limit.unwrap_or(50),
                include_definition_materials.unwrap_or(true),
            )
            .await;
        }
        let route = {
            let app = state.app_handle.clone();
            let session_id = session_id.clone();
            control_plane::blocking::run("Agent history Provider route", move || {
                let state = app.state::<RegistryState>();
                let sessions = state.sessions.read_session(&session_id)?;
                super::agent_provider_route::provider_route(&sessions, &session_id)
            })
            .await?
        };
        if let super::agent_provider_route::AgentProviderRoute::Bound {
            provider_id,
            workspace,
        } = route
        {
            let controller = Arc::clone(&state.sessions);
            let sid = session_id.as_str().to_owned();
            let retry = retry_history.unwrap_or(false);
            let cursor = before_cursor.clone();
            let required = {
                let controller = Arc::clone(&controller);
                let sid = sid.clone();
                let cursor = cursor.clone();
                let worker = crate::runtime_log::operation_trace::blocking(move || {
                    controller.history_read_required(&sid, cursor.as_deref(), retry)
                });
                tauri::async_runtime::spawn_blocking(worker)
                    .await
                    .map_err(|error| {
                        ErrorInput::from(crate::response::unwind::tauri_join_failure(
                            "list_agent_events",
                            error,
                        ))
                    })??
            };
            if !required {
                return super::session_history_projection::page(
                    &state,
                    &session_id,
                    before_cursor.as_deref(),
                    limit.unwrap_or(50),
                    include_definition_materials.unwrap_or(true),
                )
                .await;
            }
            let cwd = PathBuf::from(workspace.clone());
            let prepared =
                super::agent_connection::prepare_agent_runtime(&state, session.adapter.clone())
                    .await;
            if let Err(error) = prepared {
                let failure_controller = Arc::clone(&controller);
                let failure_session = sid.clone();
                let failure_provider = provider_id.clone();
                let failure_workspace = workspace.clone();
                let worker = crate::runtime_log::operation_trace::blocking(move || {
                    if failure_controller.begin_history_load(
                        &failure_session,
                        &failure_provider,
                        &failure_workspace,
                        retry,
                    )? {
                        HistoryReadLease::replay(failure_controller, failure_session.clone())
                            .fail(error, true)?;
                    }
                    Ok::<(), ErrorInput>(())
                });
                tauri::async_runtime::spawn_blocking(worker)
                    .await
                    .map_err(|error| {
                        ErrorInput::from(crate::response::unwind::tauri_join_failure(
                            "list_agent_events",
                            error,
                        ))
                    })??;
            } else {
                let adapter = session.adapter.clone();
                let sid = session_id.as_str().to_owned();
                let model = session.model.clone().unwrap_or_default();
                let admitted = {
                    let controller = Arc::clone(&controller);
                    let adapter = adapter.clone();
                    let sid = sid.clone();
                    let provider_id = provider_id.clone();
                    let workspace = workspace.clone();
                    let model = model.clone();
                    let cursor = cursor.clone();
                    let limit = limit.unwrap_or(50);
                    let worker = crate::runtime_log::operation_trace::blocking(move || {
                        let mode = match controller.agent_history_read_mode(&adapter, &sid, &model)
                        {
                            Ok(mode) => mode,
                            Err(error) => {
                                if controller.begin_history_load(
                                    &sid,
                                    &provider_id,
                                    &workspace,
                                    retry,
                                )? {
                                    HistoryReadLease::replay(Arc::clone(&controller), sid.clone())
                                        .fail(error, true)?;
                                }
                                return Ok(None);
                            }
                        };
                        let lease = match mode {
                            agent_runtime::AgentHistoryReadMode::Paginated => controller
                                .begin_native_history_page(
                                    &sid,
                                    &provider_id,
                                    &workspace,
                                    cursor.as_deref(),
                                    limit,
                                    retry,
                                )?
                                .map(|request| {
                                    HistoryReadLease::page(controller.clone(), sid.clone(), request)
                                }),
                            agent_runtime::AgentHistoryReadMode::FullReplay
                            | agent_runtime::AgentHistoryReadMode::ResumeOnly
                            | agent_runtime::AgentHistoryReadMode::Unsupported => controller
                                .begin_history_load(&sid, &provider_id, &workspace, retry)?
                                .then(|| HistoryReadLease::replay(controller.clone(), sid.clone())),
                        };
                        Ok::<_, ErrorInput>(lease.map(|lease| (lease, mode)))
                    });
                    tauri::async_runtime::spawn_blocking(worker)
                        .await
                        .map_err(|error| {
                            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                                "list_agent_events",
                                error,
                            ))
                        })??
                };
                if let Some((mut worker_lease, mode)) = admitted {
                    let projector_session = session_id.clone();
                    let git = Arc::clone(&state.git);
                    let worker = crate::runtime_log::operation_trace::blocking(move || {
                        let result = match (mode, worker_lease.page.clone()) {
                            (agent_runtime::AgentHistoryReadMode::Paginated, Some(request)) => {
                                worker_lease
                                    .controller
                                    .read_agent_history_page(&adapter, &sid, &cwd, &model, request)
                                    .and_then(|result| match result {
                                        agent_runtime::AgentHistoryReadResult::Page(page) => {
                                            worker_lease
                                                .controller
                                                .finish_native_history_page(&sid, page)
                                        }
                                        agent_runtime::AgentHistoryReadResult::ResumeOnly
                                        | agent_runtime::AgentHistoryReadResult::Unsupported
                                        | agent_runtime::AgentHistoryReadResult::Replay(_) => Err(
                                            "Provider did not return the requested history page"
                                                .into(),
                                        ),
                                    })
                            }
                            (agent_runtime::AgentHistoryReadMode::FullReplay, _) => worker_lease
                                .controller
                                .read_agent_history_with_resources(
                                    &adapter,
                                    &sid,
                                    &cwd,
                                    &model,
                                    || {
                                        git.execute_sync(|git| {
                                            git.provider_workspace_resources(&cwd)
                                                .map(|resources| {
                                                    resources.map_or_else(Vec::new, |r| {
                                                        r.writable_roots()
                                                    })
                                                })
                                                .map_err(ErrorInput::source)
                                        })
                                    },
                                )
                                .and_then(|result| match result {
                                    agent_runtime::AgentHistoryReadResult::Replay(messages) => {
                                        let projected = worker_lease
                                            .controller
                                            .project_history_inputs(&projector_session, messages)?;
                                        worker_lease
                                            .controller
                                            .finish_projected_history_load(&sid, projected)
                                    }
                                    agent_runtime::AgentHistoryReadResult::ResumeOnly => {
                                        worker_lease.controller.set_history_resume_only(&sid)
                                    }
                                    agent_runtime::AgentHistoryReadResult::Unsupported => {
                                        Err("Provider no longer advertises complete history replay"
                                            .into())
                                    }
                                    agent_runtime::AgentHistoryReadResult::Page(_) => {
                                        Err("Provider returned a page for complete history replay"
                                            .into())
                                    }
                                }),
                            (agent_runtime::AgentHistoryReadMode::ResumeOnly, _) => {
                                worker_lease.controller.set_history_resume_only(&sid)
                            }
                            (agent_runtime::AgentHistoryReadMode::Unsupported, _) => {
                                Err(ErrorScope::named("list_agent_events")
                                    .message("Agent does not advertise a usable history read mode")
                                    .into())
                            }
                            (agent_runtime::AgentHistoryReadMode::Paginated, None) => {
                                Err("Paginated history admission omitted its request".into())
                            }
                        };
                        if let Err(error) = result {
                            worker_lease.fail(
                                error,
                                !matches!(
                                    mode,
                                    agent_runtime::AgentHistoryReadMode::ResumeOnly
                                        | agent_runtime::AgentHistoryReadMode::Unsupported
                                ),
                            )?;
                        }
                        worker_lease.disarm();
                        Ok::<(), ErrorInput>(())
                    });
                    tauri::async_runtime::spawn_blocking(worker)
                        .await
                        .map_err(|error| {
                            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                                "list_agent_events",
                                error,
                            ))
                        })??;
                }
            }
        }
        super::session_history_projection::page(
            &state,
            &session_id,
            before_cursor.as_deref(),
            limit.unwrap_or(50),
            include_definition_materials.unwrap_or(true),
        )
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_agent_turn_events(
    state: State<'_, RegistryState>,
    session_id: String,
    turn_id: String,
    before_cursor: Option<String>,
    limit: Option<usize>,
) -> Result<crate::AgentTurnEventPage, crate::response::CommandError> {
    crate::command_error_scope!("list_agent_events", async {
        let id = sdable_core::session::SessionId::from(session_id.clone());
        let session = ensure_registered_session(&state, &id)?;
        super::agent_connection::prepare_agent_runtime(&state, session.adapter).await?;
        let app = state.app_handle.clone();
        control_plane::blocking::run("session_turn_history_projection", move || {
            let state = app.state::<RegistryState>();
            let session_id = sdable_core::session::SessionId::from(session_id);
            ensure_registered_session(&state, &session_id)?;
            state.sessions.history_turn_page(
                &session_id,
                &sdable_core::session::TurnId::from(turn_id),
                before_cursor.as_deref(),
                limit.unwrap_or(50),
            )
        })
        .await
    })
}

#[cfg(test)]
mod tests;
