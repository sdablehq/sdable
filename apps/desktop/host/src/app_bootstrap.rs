use super::*;

#[cfg(target_os = "macos")]
mod window_controls;

pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }));
    #[cfg(target_os = "macos")]
    let builder = builder.on_web_content_process_terminate(|webview| {
        if webview.label() == MAIN_WINDOW_LABEL {
            crate::runtime_log::host_diagnostics::crashes::rendering_ended();
        }
        // Installing a hook replaces tauri-runtime-wry's default reload.
        let _ = webview.reload();
    });
    let app = sdable_preview::configure(builder)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())

        .manage(Arc::new(control_plane::exit::ExitCoordinator::default()))
        .manage(startup_preparation::StartupPreparation::default())
        .manage(commands::native_preview::NativePreviewSetup::default())
        .manage(commands::ideas::Observation::default())
        .manage(commands::dictation::Dictation::default())
        .manage(commands::work_surface::WindowState::default())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && minimizes_instead_of_closing(window.label())
            {
                window.state::<commands::dictation::Dictation>().cancel();
                api.prevent_close();
                let _ = window.minimize();
            }
        })
        .on_webview_event(|window, event| {
            if let tauri::WebviewEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                let path = match paths.as_slice() {
                    [candidate] => candidate
                        .canonicalize()
                        .ok()
                        .filter(|canonical| canonical.is_dir())
                        .map(|canonical| canonical.to_string_lossy().into_owned()),
                    _ => None,
                };
                let _ = window.emit("sdable-project-drop", ProjectDropPayload { path });
            }
        })
        .setup(|app| {
            let resource_root = app.path().resource_dir().unwrap_or_default();
            app.manage(crate::git::Git::application(
                crate::control_plane::process::command_executor(),
                resource_root,
            ));
            #[cfg(target_os = "macos")]
            crate::macos_quit::install(app.handle().clone())
                .map_err(|error| sdable_core::error::ErrorScope::named("startupInitializationFailed").capture(error))?;
            #[cfg(target_os = "macos")]
            window_controls::install(app.handle());
            let wait_app = app.handle().clone();
            app.state::<Arc<crate::git::Git>>().observe_write_waits(Arc::new(move |projection| {
                let _ = wait_app.emit("sdable-git-write-wait", projection);
            })).map_err(|error| sdable_core::error::ErrorScope::named("startupInitializationFailed").capture(error))?;
            let configuration = application_configuration::ApplicationConfiguration::embedded()?;
            let updater = commands::app_update::AppUpdate::new(configuration.environment, configuration.updater);
            updater.observe_restart(app.handle());
            app.manage(updater);
            app.manage(startup::StartupDiagnostics::default());
            startup::install_host_diagnostics(app.handle());
            sdable_core::project_storage::observation::install_write_observer(
                crate::runtime_log::storage_timing::project_write,
            );
            control_plane::task_supervisor::install(app.handle());
            if let Ok(owner) = control_plane::task_supervisor::supervisor(app.handle()) {
                use control_plane::task_supervisor::{TaskLifetime, TaskOutcome};
                let owner=Arc::downgrade(&owner);
                runtime_log::operation_trace::install(Box::new(move |drain, failed| {
                    owner.upgrade().is_some_and(|owner| owner.try_submit_blocking(
                        "localDiagnosticWrite", TaskLifetime::Maintenance,
                        move || {drain();TaskOutcome::infallible(())},
                        move |outcome| async move {
                            if outcome.is_err(){failed();}
                            Ok(())
                        }).is_ok())
                }));
            }
            restore_main_window(app.handle());
            startup_preparation::StartupPreparation::start_application(app.handle().clone());
            #[cfg(feature = "native-acceptance-test-support")]
            crate::native_preview::start_acceptance(app.handle());
            Ok(())
        })
        .invoke_handler(|invoke| crate::response::native::invoke(invoke, |invoke: crate::response::native::Invoke| {
            let webview = invoke.message.webview();
            if !commands::work_surface::allowed(webview.label(), invoke.message.command()) {
                invoke.resolver.reject(crate::response::CommandError::Failure(
                    sdable_core::error::ErrorScope::named("hostTaskAdmissionFailed")
                        .message("Command unavailable in this window"),
                ));
                return true;
            }
            let app_handle = webview.app_handle();
            let ready = app_handle.try_state::<RegistryState>().is_some()
                && app_handle.try_state::<startup_preparation::StartupPreparation>()
                    .is_some_and(|preparation| preparation.application_ready());
            if !startup::command_allowed(ready, invoke.message.command()) {
                invoke.resolver.reject(crate::response::CommandError::Failure(
                    sdable_core::error::ErrorScope::named("startupCommandBlocked")
                        .message("Sdable initialization failed; inspect startup diagnostics and restart after repair"),
                ));
                return true;
            }
            if preview_operation(invoke.message.command())
                && let Some(state) = app_handle.try_state::<RegistryState>()
                && let Err(error) = state.application_configuration.require_preview()
            {
                invoke.resolver.reject(crate::response::CommandError::Failure(error));
                return true;
            }
            let handler: fn(crate::response::native::Invoke) -> bool = tauri::generate_handler![
            commands::projections_and_capture::get_startup_diagnostics,
            commands::projections_and_capture::read_host_diagnostics,
            commands::projections_and_capture::read_operation_trace,
            commands::projections_and_capture::record_page_trace,
            commands::projections_and_capture::reveal_operation_trace,
            commands::projections_and_capture::incident_reports,
            commands::projections_and_capture::incident_heartbeat,
            startup_preparation::get_startup_preparation,
            startup_preparation::get_project_preparation,
            startup_preparation::prepare_project,
            startup_preparation::retry_project_preparation,
            startup_preparation::close_project_activation,
            startup_preparation::retry_project_activation_close,
            startup_preparation::retry_startup_preparation,
            startup_preparation::request_preparation_exit,
            storage_maintenance::inspection::inspect_storage_status,
            storage_maintenance::runtime::inspect_runtime_storage,
            commands::dictation::model::get_dictation_model_status,
            commands::dictation::model::remove_dictation_model,
            commands::dictation::start_dictation,
            commands::dictation::control_dictation,
            commands::agent_connection::pick_project_folder,
            commands::agent_connection::get_agent_catalog,
            commands::agent_availability::check_agent_runtime,
            commands::agent_availability::discover_agent_connection_sources,
            commands::agent_model_discovery::ensure_agent_models,
            commands::agent_model_discovery::load_agent_draft_model_parameters,
            commands::agent_model_discovery::load_agent_intent_model_parameters,
            commands::agent_model_discovery::refresh_agent_models,
            commands::agent_model_discovery::start_workspace_agent_discovery,
            commands::agent_authentication::get_agent_authentication_inventory,
            commands::agent_authentication::refresh_agent_account_authentication,
            commands::agent_connection::set_custom_agents,
            commands::agent_connection::set_agent_launch_settings,
            commands::agent_connection::prepare_agent_target,
            commands::agent_connection::release_agent_draft_scope,
            commands::agent_connection::warm_agent_session,
            commands::agent_authentication::selected::open_agent_auth_configuration,
            commands::agent_connection::get_agent_configuration,
            commands::agent_intents::get_agent_intents,
            commands::agent_intents::save_agent_intents,
            commands::agent_connection::use_system_agent_executable,
            commands::agent_connection::use_codex_app_executable,
            commands::agent_connection::get_agent_connector_status,
            commands::agent_connector_updates::get_agent_connector_updates,
            commands::agent_connector_updates::check_agent_connector_updates,
            commands::agent_connector_updates::install_agent_connector,
            commands::agent_connector_updates::remove_agent_connector,
            commands::agent_connector_updates::cancel_agent_connector_install,
            commands::agent_authentication::run_agent_login,
            commands::agent_authentication::save_agent_api_key,
            commands::agent_authentication::set_agent_authentication_selection,
            commands::agent_authentication::remove_agent_api_key,
            commands::native_preview::get_native_preview_permissions,
            commands::native_preview::request_native_preview_permission,
            commands::managed_components::list_tilt,
            commands::managed_components::check_tilt,
            commands::managed_components::install_tilt,
            commands::managed_components::uninstall_tilt,
            commands::preview_runtime::list_preview_bundles,
            commands::preview_runtime::reveal_preview_bundle_directory,
            commands::preview_runtime::check_preview_bundles,
            commands::preview_runtime::install_preview_bundle,
            commands::preview_runtime::upgrade_preview_bundle,
            commands::preview_runtime::uninstall_preview_bundle,
            commands::preview_runtime::retry_preview_bundle_cleanup,
            commands::service_configuration::list_project_services,
            commands::service_configuration::save_project_service,
            commands::service_configuration::connect_project_service_dependency,
            commands::service_configuration::disconnect_project_service_dependency,
            commands::service_configuration::service_bundle_configuration,
            commands::service_configuration::delete_project_service,
            commands::service_configuration::get_change_runtime_selection,
            commands::service_configuration::set_change_runtime_selection,
            commands::service_configuration::get_project_runtime_targets,
            commands::service_configuration::set_project_runtime_targets,
            commands::preview_runtime::get_project_service_readiness,
            commands::execution_readiness::get_project_execution_readiness,
            commands::startup_test::test_project_startup,
            commands::startup_test::cancel_project_startup_test,
            commands::tauri_preview_integration::inspect_tauri_preview_integration,
            commands::tauri_preview_integration::apply_tauri_preview_integration,
            commands::startup_test::get_project_startup_test,
            commands::preview_runtime::list_attempt_services,
            commands::preview_lifecycle::preview_runtime_action,
            commands::preview_lifecycle::get_preview_runtime_status,
            commands::attempt_runtime_lifecycle::get_attempt_resource_metrics,
            commands::attempt_runtime_lifecycle::resources::read_resource_overview,
            commands::attempt_runtime_lifecycle::resources::read_machine_load,
            commands::attempt_runtime_lifecycle::refresh_attempt_service,
            commands::attempt_runtime_lifecycle::read_attempt_service_logs,
            commands::projections_and_capture::capture_attempt_preview,
            commands::projections_and_capture::get_preview_activity,
            commands::projections_and_capture::present_attempt_preview,
            commands::projections_and_capture::begin_preview_view,
            commands::preview_browser_view::open_preview_browser,
            commands::preview_browser_view::subscribe_preview_browser_view,
            commands::preview_browser_view::settle_preview_browser_delivery,
            commands::preview_browser_view::send_preview_browser_input,
            commands::preview_browser_view::takeover_preview_browser,
            commands::projections_and_capture::end_preview_activity,
            commands::projections_and_capture::read_preview_capture,
            commands::projections_and_capture::delete_preview_capture,
            commands::projections_and_capture::list_projects,
            commands::change_query::query_changes,
            commands::change_query::query_change_counts,
            commands::change_query::read_change_summaries,
            commands::change_query::read_ready_requirement_summaries,
            commands::change_query::get_change_summary_sync_revisions,
            commands::project_related_projection::get_project_related_projection,
            commands::project_surface::get_change_query_matches,
            commands::project_surface::get_change_navigation_summary,
            commands::project_surface::get_session_navigation_projection,
            commands::project_surface::get_project_session_page,
            commands::project_surface::get_session_rail_changes,
            commands::candidate_gate::get_change_projection,
            commands::candidate_gate::get_change_verification,
            commands::change_git_observation::get_draft_start_basis,
            commands::change_review::get_rework_review_basis,
            commands::change_review::get_chat_ready_basis,
            commands::acceptance_and_worktree::get_accept_operation_observation,
            commands::candidate_gate::get_projection_invalidation_revision,
            commands::workspace_preparation::get_workspace_preparation,
            commands::workspace_preparation::get_attempt_preparation,
            commands::workspace_preparation::set_workspace_preparation,
            commands::setup_guide::get_setup_guide_preferences,
            commands::setup_guide::set_global_setup_guide_completed,
            commands::attempt_workspace_usage::inspect_attempt_workspace_usage,
            commands::candidate_gate::get_evidence_original,
            commands::evidence_review::presentation::list_evidence_reviews,
            commands::evidence_review::presentation::get_evidence_review,
            commands::evidence_review::recovery::recover_evidence_review,
            commands::candidate_gate::admit_preview_capture_evidence,
            commands::candidate_gate::verify_candidate,
            commands::work_surface::open_work_surface,
            commands::work_surface::read_work_surface,
            commands::ideas::read_project_ideas,
            commands::ideas::update_project_ideas,
            commands::ideas::retry_observe,
            commands::exploration::read_exploration,
            commands::exploration::update_exploration,
            commands::candidate_and_agent_turn::list_agent_sessions,
            commands::candidate_and_agent_turn::list_action_executions,
            commands::action_observation::get_action_observation,
            commands::candidate_and_agent_turn::send_agent_message,
            commands::session_message_queue::enqueue_session_message,
            commands::session_message_queue::list_session_messages,
            commands::session_realtime::read_session_realtime_snapshot,
            commands::definition_material_read::read_project_plan_entry,
            commands::definition_material_read::read_definition_materials,
            commands::definition_plan_abandon::abandon_definition_plan,
            commands::initiative_plan::create_initiative_plan_draft,
            commands::initiative_plan::update_initiative_plan_draft,
            commands::initiative_plan::read_initiative_plan_draft,
            commands::initiative_plan::list_initiative_plan_drafts,
            commands::initiative_plan::read_initiative_plan_predecessors,
            commands::initiative_plan::read_initiative_plan_baseline,
            commands::initiative_plan::abandon_initiative_plan_draft,
            commands::initiative_plan::read_initiative,
            commands::initiative_plan::read_change_delete_impact,
            commands::initiative_plan::canvas::read_empty_initiatives,
            commands::initiative_plan::canvas::read_initiative_canvas,
            commands::initiative_plan::canvas::check_initiative_canvas,
            commands::initiative_plan::canvas::update_initiative,
            commands::initiative_plan::confirmation::confirm_initiative,
            commands::initiative_plan::confirmation::read_initiative_confirmation_progress,
            commands::initiative_plan::abandon_initiative,
            commands::initiative_plan::evaluate_initiative_checks,
            commands::initiative_plan::read_initiative_check,
            commands::definition_material_read::read_definition_qualification,
            commands::session_message_queue::revise_session_message,
            commands::session_message_queue::resume_session_messages,
            commands::session_message_queue::resend_session_message,
            commands::candidate_and_agent_turn::start_and_send_agent_message,
            commands::candidate_and_agent_turn::edit_interrupted_agent_message,
            commands::agent_interaction::get_agent_interaction,
            commands::agent_interaction::get_agent_permission_attention,
            commands::agent_interaction::open_agent_interaction_url,
            commands::external_url::open_external_url,
            commands::local_document::open_local_document,
            commands::local_document::chat_image::read_chat_image,
            commands::agent_interaction::respond_agent_interaction,
            commands::agent_interaction::get_change_interactions,
            commands::agent_interaction::process_session_interaction,
            commands::agent_turn_execution::cancel_agent_turn,
            commands::session_context::archive_agent_session,
            commands::session_context::delete_agent_session,
            application_configuration::get_application_configuration,
            commands::app_update::get_app_update,
            commands::app_update::check_app_update,
            commands::app_update::download_app_update,
            commands::app_update::install_app_update,
            commands::app_update::cancel_app_update_confirmation,
            commands::app_update::restart_after_uncertain_install,
            commands::session_history_read::list_agent_events,
            commands::session_history_read::read_agent_turn_events,
            commands::session_context::read_agent_message_parts,
            commands::session_context::read_agent_content,
            commands::session_context::list_agent_turns,
            commands::session_context::mark_agent_session_read,
            commands::attempt_workspace::reveal_attempt_worktree,
            commands::change_draft::create_change,
            commands::change_draft::get_draft_creation_command,
            commands::change_draft::create_draft_from_cancelled_plan,
            commands::change_draft::set_change_context_changes,
            commands::change_draft::update_change_draft,
            commands::change_draft::add_visual_result_requirement,
            commands::change_draft::remove_change_requirement,
            commands::change_draft::delete_change,
            commands::change_draft::remove_change,
            commands::execution_and_acceptance::rework_change_execution,
            commands::change_review::get_change_review,
            commands::change_history::get_change_history,
            commands::change_history::get_change_history_detail,
            commands::change_history::get_change_history_nodes,
            commands::change_history::get_change_history_nodes_by_id,
            commands::change_history::get_change_history_steps,
            commands::change_history::get_change_history_members,
            commands::change_review::save_change_review,
            commands::definition_revision::revise_running_definition,
            commands::definition_revision::decision::decide_definition_revision,
            commands::definition_revision::decision::read_definition_revision,
            commands::definition_confirmation::confirm_definition_review,
            commands::definition_confirmation::get_definition_save_command,
            commands::project_resources::project_resources,
            commands::change_git_observation::get_change_git_graph,
            commands::change_execution::approve_and_run_change,
            commands::execution_and_acceptance::get_startup_recovery_operation,
            commands::execution_and_acceptance::recover_startup,
            commands::project_execution_stop::stop_change_execution,
            commands::app_exit::resolve_app_exit,
            commands::app_exit::return_from_app_update,
            commands::app_exit::get_app_exit_request,
            commands::app_exit::force_quit_app,
            commands::workspace_recovery::get_change_execution_recovery,
            commands::workspace_recovery::recover_change_execution,
            commands::execution_and_acceptance::preflight_change,
            commands::acceptance_preflight::preflight_accept,
            commands::acceptance_and_worktree::accept_change,
            commands::orchestration::read_commands::get_orchestration,
            commands::orchestration::get_orchestration_queue,
            commands::orchestration::queue_commands::move_orchestration_queue_object,
            commands::orchestration::queue_commands::advance_orchestration_object,
            commands::orchestration::rebuild_orchestration_queue,
            commands::orchestration::get_managed_card_markers,
            commands::orchestration::set_change_prepared,
            commands::orchestration::set_initiative_prepared,
            commands::orchestration::control_orchestration,
            commands::work_round::playback::set_work_round_playback,
            commands::work_round::playback::get_work_round_play_route,
            commands::work_round::get_work_round_control,
            commands::work_round::get_work_round_projection,
            commands::work_round::blocker_decisions::get_work_round_blockers,
            commands::work_round::blocker_decisions::get_change_human_decisions,
            commands::work_round::blocker_decisions::decide_work_round_blocker,
            commands::acceptance_and_worktree::get_accept_progress,
            commands::acceptance_preparation::prepare_accept,
            commands::acceptance_execution::stop_accept_change,
            commands::acceptance_preparation::discard_accept_preparation,
            commands::acceptance_recovery::recover_accept,
            commands::project_worktree::inspect_project_git,
            commands::project_semantics_registry::inspect_project_openspec,
            commands::project_semantics_registry::read_project_openspec_document,
            commands::project_semantics_registry::project_vision::read_project_vision,
            commands::project_semantics_registry::list_project_principles,
            commands::project_semantics_registry::inspect_project_intake,
            commands::guide::list_project_scenario_guides,
            commands::guide::create_guide,
            commands::guide::update_guide,
            commands::guide::accept_guide,
            commands::guide::delete_guide,
            commands::project_semantics_registry::create_principle,
            commands::project_semantics_registry::update_principle,
            commands::project_semantics_registry::delete_principle,
            commands::node_runtime::probe_openspec_runtime,
            commands::node_runtime::get_node_runtime_status,
            commands::node_runtime::select_node_runtime,
            commands::node_runtime::choose_node_runtime,
            commands::node_runtime::reveal_node_runtime_directory,
            commands::project_semantics_registry::initialize_project_openspec,
            commands::project_semantics_registry::configure_project_openspec_schema,
            commands::project_semantics_registry::read_project_openspec_governance,
            commands::project_semantics_registry::uninstall_project_openspec,
            commands::project_semantics_registry::project_registration::register_project,
            commands::project_semantics_registry::rebind_project,
            commands::project_semantics_registry::project_registration::unregister_project,
            commands::project_semantics_registry::reveal_project
        ];
            handler(invoke)
        }))
        .build(application_context())
        .expect("error while building Sdable desktop");
    app.run(|app_handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            runtime_log::operation_trace::shutdown();
            crate::runtime_log::host_diagnostics::crashes::shutdown();
        }
        if matches!(event, tauri::RunEvent::MainEventsCleared)
            && let Ok(owner) = control_plane::task_supervisor::supervisor(app_handle)
        {
            owner.poll();
        }
        if let tauri::RunEvent::ExitRequested { ref api, .. } = event {
            app_handle
                .state::<commands::dictation::Dictation>()
                .cancel();
            if commands::app_exit::handle_exit_requested(app_handle) {
                api.prevent_exit();
            }
        }
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen {
            has_visible_windows,
            ..
        } = event
            && (restores_main_window_on_reopen(has_visible_windows)
                || app_handle
                    .get_webview_window(MAIN_WINDOW_LABEL)
                    .is_some_and(|main| main.is_minimized().unwrap_or(false)))
        {
            restore_main_window(app_handle);
        }
    });
}

fn preview_operation(command: &str) -> bool {
    matches!(
        command,
        "request_native_preview_permission"
            | "check_preview_bundles"
            | "install_preview_bundle"
            | "upgrade_preview_bundle"
            | "save_project_service"
            | "connect_project_service_dependency"
            | "disconnect_project_service_dependency"
            | "delete_project_service"
            | "set_change_runtime_selection"
            | "set_project_runtime_targets"
            | "test_project_startup"
            | "apply_tauri_preview_integration"
            | "preview_runtime_action"
            | "refresh_attempt_service"
            | "capture_attempt_preview"
            | "present_attempt_preview"
            | "begin_preview_view"
            | "open_preview_browser"
            | "read_preview_browser_view"
            | "subscribe_preview_browser_view"
            | "settle_preview_browser_delivery"
            | "send_preview_browser_input"
            | "takeover_preview_browser"
    )
}

#[expect(
    clippy::disallowed_methods,
    reason = "Tauri 2.11 generates an immediately joined context-construction thread before App startup; it owns the join and failure exit."
)]
pub(super) fn application_context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}
