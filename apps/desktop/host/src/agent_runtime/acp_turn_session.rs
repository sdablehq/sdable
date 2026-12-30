use super::*;
use sdable_core::error::ErrorInput;

impl AcpHost {
    pub(in crate::agent_runtime) fn projection_digest(&self, session_id: &str) -> Option<String> {
        let surface = super::mcp_registry::turn_surface(session_id)?;
        Some(
            surface.projection_digest(
                self.config
                    .provider_definition()
                    .local
                    .native_tool_policy_tracks_catalog(),
            ),
        )
    }

    pub(super) fn open_turn_session(
        &self,
        session_id: &str,
        request: &AgentTurnRequest<'_, impl AcpPrompt>,
        on_opened: &mut dyn FnMut(&str, &Path) -> Result<(), ErrorInput>,
    ) -> Result<(AcpSessionRecord, Arc<AcpServer>, bool), ErrorInput> {
        self.open_turn_session_inner(session_id, request, on_opened)
            .map_err(|input| {
                let mut error =
                    sdable_core::error::ErrorScope::named("agentTurnFailed").capture(input);
                if error.context.get("acp").is_none() {
                    let mut context = json!({
                        "provider": format!("{:?}", self.config.provider),
                        "sdableSessionId": session_id,
                        "phase": "prepare",
                    });
                    if let Some(id) = request.provider_session_id {
                        context["providerSessionId"] = json!(id);
                    }
                    AcpServer::add_context(&mut error, "acp", context);
                }
                error.into()
            })
    }

    fn open_turn_session_inner(
        &self,
        session_id: &str,
        request: &AgentTurnRequest<'_, impl AcpPrompt>,
        on_opened: &mut dyn FnMut(&str, &Path) -> Result<(), ErrorInput>,
    ) -> Result<(AcpSessionRecord, Arc<AcpServer>, bool), ErrorInput> {
        if request.fork_before_turn_id.is_some() {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "{} does not implement native ACP Turn correction",
                self.config.display_name
            )));
        }
        let mut existing = self
            .sessions
            .lock()
            .map_err(|_| {
                ErrorInput::message(format!(
                    "{} Session lock poisoned",
                    self.config.display_name
                ))
            })?
            .get(session_id)
            .cloned();
        if let Some(record) = &existing
            && request
                .provider_session_id
                .is_some_and(|id| id != record.provider_session_id)
        {
            return Err("Bound Provider Session identity changed before the next Turn".into());
        }
        if existing.is_some() {
            self.claim_prepared_draft(session_id, request.permission_mode)?;
            existing = self
                .sessions
                .lock()
                .map_err(|_| {
                    ErrorInput::message(format!(
                        "{} Session lock poisoned",
                        self.config.display_name
                    ))
                })?
                .get(session_id)
                .cloned();
        }
        let surface = super::mcp_registry::turn_surface(session_id);
        let host_launcher;
        let launcher = if request.dynamic_tools.is_empty() {
            None
        } else {
            let selected = match surface.as_ref() {
                Some(surface)
                    if !self.config.provider_definition().local.uses_node_runtime()
                        && surface.mcp_launcher.is_some() =>
                {
                    surface.mcp_launcher.as_ref()
                }
                _ => {
                    host_launcher = self.current_mcp_launcher();
                    host_launcher.as_ref()
                }
            };
            Some(AcpMcpLauncher::require(
                selected,
                &self.config.display_name,
            )?)
        };
        let had_bound_identity = existing.is_some() || request.provider_session_id.is_some();
        let model = request
            .model
            .filter(|model| !model.trim().is_empty())
            .unwrap_or(&self.config.default_model);
        let managed_schema = request.prompt.output_schema().filter(|_| {
            self.config.provider_definition().output == structured::OutputMode::ManagedAcp
        });
        let (server, connection_acquired_here) = if let Some(schema) = managed_schema {
            if had_bound_identity {
                return Err("Structured output requires a fresh managed ACP session".into());
            }
            self.acquire_server_for_owner(
                session_id,
                model,
                request.permission_mode,
                false,
                Some(schema),
            )?
        } else if had_bound_identity {
            self.acquire_session_server(session_id, model, request.permission_mode)?
        } else {
            self.acquire_turn_server(session_id, model, request.permission_mode)?
        };
        let server_was_prepared = !connection_acquired_here
            && existing.as_ref().is_some_and(|record| {
                server
                    .session_configuration(&record.provider_session_id)
                    .is_ok()
            });
        let mut acquired_provider_id = None;
        let mut published_record = None;
        let mut bound_existing_identity = false;
        let result = (|| {
            if surface.as_ref().is_some_and(|surface| {
                surface.role_identity == capabilities::RoleIdentity::Delegated
            }) {
                server
                    .initialized_capabilities
                    .require_delegation(&self.config.profile_executable)?;
            }
            if !request.images.is_empty() && !server.initialized_capabilities.protocol.prompt_image
            {
                return Err(server.request_failure(
                    sdable_core::error::ErrorInput::message(format!(
                        "{} ACP runtime did not advertise supported image transport",
                        self.config.display_name
                    )),
                    "",
                    None,
                    "prepare",
                    None,
                ));
            }
            let mut opened_early = false;
            let make_record = |provider_id: &str| AcpSessionRecord {
                cwd: request.cwd.to_path_buf(),
                permission_mode: request.permission_mode,
                writable_roots: request.writable_roots.to_vec(),
                provider_session_id: provider_id.to_owned(),
                mcp_launcher: launcher.cloned(),
                projection_digest: self.projection_digest(session_id),
                material_receipt: Default::default(),
            };
            let mut bind_identity = |provider_id: &str, acquired: bool| {
                if acquired {
                    acquired_provider_id = Some(provider_id.to_owned());
                }
                on_opened(provider_id, request.cwd)?;
                opened_early = true;
                if had_bound_identity {
                    let record = make_record(provider_id);
                    self.sessions
                        .lock()
                        .map_err(|_| ErrorInput::from("ACP Session publication lock poisoned"))?
                        .insert(session_id.to_owned(), record.clone());
                    published_record = Some(record);
                    bound_existing_identity = true;
                }
                Ok(())
            };
            let record = if let Some(record) = existing {
                let projection_digest = self.projection_digest(session_id);
                let prepared_draft = record.projection_digest.is_none();
                let bridge_matches = record.mcp_launcher.as_ref() == launcher
                    || (prepared_draft && launcher.is_none());
                let session_basis_changed = record.cwd != request.cwd
                    || record.permission_mode != request.permission_mode
                    || record.writable_roots != request.writable_roots
                    || !bridge_matches
                    || (!prepared_draft && record.projection_digest != projection_digest);
                if session_basis_changed || !server_was_prepared {
                    let bridge = launcher
                        .map(|_| self.ensure_bridge(session_id))
                        .transpose()?;
                    if server_was_prepared {
                        server.reopen_session(
                            &record.provider_session_id,
                            request.cwd,
                            model,
                            request.reasoning_effort,
                            request.service_tier,
                            request.provider_title,
                            request.writable_roots,
                            launcher,
                            bridge.as_deref(),
                            &mut bind_identity,
                        )?;
                    } else {
                        server.open_session(
                            Some(&record.provider_session_id),
                            request.cwd,
                            model,
                            request.reasoning_effort,
                            request.service_tier,
                            request.provider_title,
                            request.writable_roots,
                            launcher,
                            bridge.as_deref(),
                            &mut bind_identity,
                        )?;
                    }
                    make_record(&record.provider_session_id)
                } else {
                    server.configure_session(
                        &record.provider_session_id,
                        model,
                        request.reasoning_effort,
                        request.service_tier,
                    )?;
                    record
                }
            } else {
                let bridge = launcher
                    .map(|_| self.ensure_bridge(session_id))
                    .transpose()?;
                let provider_id = server.open_session(
                    request.provider_session_id,
                    request.cwd,
                    model,
                    request.reasoning_effort,
                    request.service_tier,
                    request.provider_title,
                    request.writable_roots,
                    launcher,
                    bridge.as_deref(),
                    &mut bind_identity,
                )?;
                let record = make_record(&provider_id);
                self.sessions
                    .lock()
                    .map_err(|_| ErrorInput::from("ACP Session publication lock poisoned"))?
                    .insert(session_id.to_owned(), record.clone());
                published_record = Some(record.clone());
                record
            };
            if !opened_early {
                on_opened(&record.provider_session_id, request.cwd).map_err(|error| {
                    server.request_failure(
                        error,
                        "",
                        None,
                        "bind",
                        Some(&record.provider_session_id),
                    )
                })?;
            }
            Ok((record, Arc::clone(&server), false))
        })();
        match result {
            Ok(opened) => Ok(opened),
            Err(input)
                if !bound_existing_identity
                    && (connection_acquired_here || acquired_provider_id.is_some()) =>
            {
                let mut primary =
                    sdable_core::error::ErrorScope::named("agentTurnFailed").capture(input);
                let compensation = if connection_acquired_here {
                    server.alive.store(false, Ordering::Release);
                    server.process.request_normal_close()
                } else if let Some(provider_id) = acquired_provider_id.as_deref() {
                    if server.initialized_capabilities.protocol.close_session {
                        server.close_session(provider_id)
                    } else {
                        Err("The borrowed connection cannot separately release the newly acquired Session: session/close was not negotiated; original owner and reused resources retained".into())
                    }
                } else {
                    Ok(())
                };
                if let Err(error) = compensation {
                    server.acquisition_failed.store(true, Ordering::Release);
                    primary.handling_failed(
                        sdable_core::error::ErrorScope::named("agentTransportFailed")
                            .capture(error),
                    );
                } else if let Err(error) = self.revoke_acquisition_indexes(
                    session_id,
                    &server,
                    connection_acquired_here,
                    published_record.as_ref(),
                ) {
                    server.acquisition_failed.store(true, Ordering::Release);
                    primary.handling_failed(
                        sdable_core::error::ErrorScope::named("agentTransportFailed")
                            .capture(error),
                    );
                }
                Err(primary.into())
            }
            Err(error) => Err(error),
        }
    }
    fn revoke_acquisition_indexes(
        &self,
        session_id: &str,
        server: &Arc<AcpServer>,
        connection_acquired_here: bool,
        published_record: Option<&AcpSessionRecord>,
    ) -> Result<(), ErrorInput> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "ACP acquisition Session index cleanup lock poisoned")?;
        let mut servers = self
            .servers
            .lock()
            .map_err(|_| "ACP acquisition index cleanup lock poisoned")?;
        let key = session_id.to_owned();
        if !servers
            .get(&key)
            .is_some_and(|current| Arc::ptr_eq(current, server))
        {
            return Ok(());
        }
        if connection_acquired_here
            && !self.release_completed_runtime_indexes(session_id, server, &mut servers)?
        {
            return Ok(());
        }
        if let Some(published) = published_record
            && sessions.get(session_id).is_some_and(|current| {
                current.provider_session_id == published.provider_session_id
                    && current.permission_mode == published.permission_mode
                    && current.cwd == published.cwd
            })
        {
            sessions.remove(session_id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod acquisition_tests;

#[cfg(test)]
mod bridge_recovery_tests;

#[cfg(test)]
#[path = "../../../../../quality/cases/rust/desktop/agent_runtime/model_switch_tests.rs"]
mod model_switch_tests;

#[cfg(test)]
mod upstream_codex_live_tests;
