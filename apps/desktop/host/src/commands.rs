use super::*;
use crate::control_plane::change::ActionReadScope;

fn attempt_verification_basis(
    state: &RegistryState,
    project: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
    material_basis: String,
) -> Result<String, sdable_core::error::ErrorInput> {
    attempt_verification_basis_with_continuation(state, project, attempt_id, material_basis, None)
}

fn attempt_verification_basis_with_continuation(
    state: &RegistryState,
    project: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
    material_basis: String,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<String, sdable_core::error::ErrorInput> {
    let runtime = match permit {
        Some(permit) => state.runtime.snapshot_with_continuation(project, permit)?,
        None => state.runtime.snapshot(project)?,
    };
    Ok(verification_basis_from_store(
        &runtime,
        attempt_id,
        material_basis,
    ))
}

fn verification_basis_from_store(
    runtime: &sdable_core::runtime::RuntimeStore,
    attempt_id: &sdable_core::authority::AttemptId,
    material_basis: String,
) -> String {
    runtime
        .runtime_basis(attempt_id)
        .map_or(material_basis.clone(), |basis| {
            sdable_core::runtime::verification_basis(&material_basis, &basis.digest)
        })
}

#[path = "commands/application/dictation/mod.rs"]
pub(crate) mod dictation;
#[path = "commands/application/agents/agent_authentication.rs"]
pub(super) mod agent_authentication;
#[path = "commands/application/agents/agent_availability/mod.rs"]
pub(super) mod agent_availability;
#[path = "commands/application/agents/agent_connection/mod.rs"]
pub(super) mod agent_connection;
#[path = "commands/application/agents/agent_connection_projection/mod.rs"]
pub(super) mod agent_connection_projection;
#[path = "commands/application/agents/agent_connector_updates/mod.rs"]
pub(crate) mod agent_connector_updates;
#[path = "commands/application/agents/agent_intents/mod.rs"]
pub(super) mod agent_intents;
#[path = "commands/application/agents/agent_model_discovery/mod.rs"]
pub(super) mod agent_model_discovery;
#[path = "commands/application/agents/agent_preparation/mod.rs"]
pub(crate) mod agent_preparation;
#[path = "commands/application/agents/agent_provider_route/mod.rs"]
pub(super) mod agent_provider_route;
#[path = "commands/application/lifecycle/app_exit/mod.rs"]
pub(super) mod app_exit;
#[path = "commands/application/lifecycle/app_update/mod.rs"]
pub(super) mod app_update;
#[path = "commands/application/lifecycle/external_url/mod.rs"]
pub(super) mod external_url;
#[path = "commands/application/lifecycle/local_document/mod.rs"]
pub(super) mod local_document;
#[path = "commands/application/lifecycle/node_runtime/mod.rs"]
pub(super) mod node_runtime;
#[path = "commands/application/lifecycle/setup_guide.rs"]
pub(super) mod setup_guide;

#[path = "commands/change/acceptance/accept_finalization/mod.rs"]
mod accept_finalization;
#[path = "commands/change/acceptance/acceptance_and_worktree.rs"]
pub(super) mod acceptance_and_worktree;
#[path = "commands/change/acceptance/acceptance_archive.rs"]
mod acceptance_archive;
#[path = "commands/change/acceptance/acceptance_closing/mod.rs"]
mod acceptance_closing;
#[path = "commands/change/acceptance/acceptance_commit_effect/mod.rs"]
mod acceptance_commit_effect;
#[path = "commands/change/acceptance/acceptance_effects.rs"]
mod acceptance_effects;
#[path = "commands/change/acceptance/acceptance_execution/mod.rs"]
pub(crate) mod acceptance_execution;
#[path = "commands/change/acceptance/acceptance_integration_guard/mod.rs"]
pub(super) mod acceptance_integration_guard;
#[path = "commands/change/acceptance/acceptance_preflight/mod.rs"]
pub(super) mod acceptance_preflight;
#[path = "commands/change/acceptance/acceptance_preparation/mod.rs"]
pub(crate) mod acceptance_preparation;
#[path = "commands/change/acceptance/acceptance_preparation_material/mod.rs"]
mod acceptance_preparation_material;
#[path = "commands/change/acceptance/acceptance_prepared_execution/mod.rs"]
mod acceptance_prepared_execution;
#[path = "commands/change/acceptance/acceptance_recovery/mod.rs"]
pub(super) mod acceptance_recovery;
#[path = "commands/change/acceptance/acceptance_steps.rs"]
mod acceptance_steps;
#[path = "commands/change/workspace/attempt_workspace.rs"]
pub(super) mod attempt_workspace;
#[path = "commands/change/workspace/attempt_workspace_usage/mod.rs"]
pub(super) mod attempt_workspace_usage;
#[path = "commands/change/evidence/candidate_and_agent_turn/mod.rs"]
pub(super) mod candidate_and_agent_turn;
#[path = "commands/change/evidence/candidate_gate/mod.rs"]
pub(super) mod candidate_gate;
#[path = "commands/change/lifecycle/change_cleanup.rs"]
mod change_cleanup;
#[path = "commands/change/lifecycle/change_draft.rs"]
pub(super) mod change_draft;
#[path = "commands/change/lifecycle/change_execution/mod.rs"]
pub(super) mod change_execution;
#[path = "commands/project/resources.rs"]
pub(super) mod project_resources;
#[path = "commands/change/workspace/change_git_observation.rs"]
pub(super) mod change_git_observation;
#[path = "commands/change/lifecycle/change_history/mod.rs"]
pub(super) mod change_history;
#[path = "commands/change/lifecycle/change_query.rs"]
pub(super) mod change_query;
#[path = "commands/change/lifecycle/change_review.rs"]
pub(super) mod change_review;
#[path = "commands/change/context_governance.rs"]
pub(crate) mod context_governance;
#[path = "commands/initiative_plan.rs"]
pub(super) mod initiative_plan;
#[cfg(feature = "definition-command-test-support")]
#[path = "commands/change/definition/definition_confirmation/probe.rs"]
pub mod definition_command_probe;
#[path = "commands/change/definition/definition_confirmation/mod.rs"]
pub(super) mod definition_confirmation;
#[path = "commands/change/definition/definition_documents/mod.rs"]
pub(super) mod definition_documents;
#[path = "commands/change/definition/definition_instructions.rs"]
mod definition_instructions;
#[path = "commands/change/definition/definition_material_read.rs"]
pub(super) mod definition_material_read;
#[path = "commands/change/definition/definition_materialization/mod.rs"]
pub(super) mod definition_materialization;
#[path = "commands/change/definition/definition_materials/mod.rs"]
pub(super) mod definition_materials;
#[path = "commands/change/definition/definition_plan_abandon.rs"]
pub(super) mod definition_plan_abandon;
#[path = "commands/change/definition/definition_projection_fence.rs"]
pub(super) mod definition_projection_fence;
#[cfg(test)]
#[path = "commands/change/definition/definition_recovery/mod.rs"]
pub(super) mod definition_recovery;
#[path = "commands/change/definition/definition_revision/mod.rs"]
pub(super) mod definition_revision;
#[path = "commands/change/definition/definition_validation/mod.rs"]
mod definition_validation;
#[path = "commands/change/evidence/evidence_review/mod.rs"]
pub(super) mod evidence_review;
#[path = "commands/change/evidence/evidence_review_projection/mod.rs"]
mod evidence_review_projection;
#[path = "commands/change/evidence/evidence_review_submission/mod.rs"]
pub(crate) mod evidence_review_submission;
#[path = "commands/change/evidence/reference_source.rs"]
mod evidence_reference_source;
#[path = "commands/change/lifecycle/execution/mod.rs"]
pub(super) mod execution_and_acceptance;
#[path = "commands/change/lifecycle/implement_change_execution/mod.rs"]
pub(super) mod implement_change_execution;
#[path = "commands/change/definition/plan_generation/mod.rs"]
pub(crate) mod plan_generation;
#[path = "commands/change/definition/predecessor_sync/mod.rs"]
pub(crate) mod predecessor_sync;
#[path = "commands/change/definition/project_definition/mod.rs"]
pub(crate) mod project_definition;
#[path = "commands/change/definition/project_plan_confirmation.rs"]
pub(super) mod project_plan_confirmation;
#[path = "commands/change/definition/project_plan_submission.rs"]
pub(super) mod project_plan_submission;
#[path = "commands/change/workspace/project_worktree.rs"]
pub(super) mod project_worktree;
#[path = "commands/change/evidence/ready_request/mod.rs"]
mod ready_request;
#[path = "commands/change/evidence/ready_synchronization/mod.rs"]
pub(crate) mod ready_synchronization;
#[cfg(any(test, feature = "definition-command-test-support"))]
#[path = "commands/change/evidence/review_ready_fixture.rs"]
pub(crate) mod review_ready_fixture;
#[path = "commands/change/trial_archive/mod.rs"]
pub(crate) mod trial_archive;
#[path = "commands/change/work_round/mod.rs"]
pub(crate) mod work_round;
#[path = "commands/change/workspace/workspace_preparation/mod.rs"]
pub(super) mod workspace_preparation;
#[path = "commands/change/workspace/workspace_recovery/mod.rs"]
pub(super) mod workspace_recovery;
#[path = "commands/change/workspace/workspace_resolution/mod.rs"]
pub(super) mod workspace_resolution;

#[path = "commands/project/guide.rs"]
pub(super) mod guide;
#[path = "commands/project/orchestration/mod.rs"]
pub(crate) mod orchestration;
#[path = "commands/project/project_execution_stop/mod.rs"]
pub(crate) mod project_execution_stop;
#[path = "commands/project/projections/project_related_projection/mod.rs"]
pub(super) mod project_related_projection;
#[path = "commands/project/project_semantics_registry/mod.rs"]
pub(super) mod project_semantics_registry;
#[path = "commands/project/projections/project_surface.rs"]
pub(super) mod project_surface;

#[path = "commands/session/agent_context/mod.rs"]
pub(super) mod agent_context;
#[path = "commands/session/agent_interaction/mod.rs"]
pub(super) mod agent_interaction;
#[path = "commands/session/agent_turn_execution/mod.rs"]
pub(super) mod agent_turn_execution;
#[cfg(test)]
#[path = "commands/session/agent_turn_registration_tests/mod.rs"]
mod agent_turn_registration_tests;
#[path = "commands/session/agent_turn_settlement/mod.rs"]
pub(super) mod agent_turn_settlement;
#[path = "commands/session/agent_turn_submission/mod.rs"]
pub(super) mod agent_turn_submission;
#[path = "commands/session/agent_turn_tools/mod.rs"]
pub(super) mod agent_turn_tools;
#[path = "commands/session/agent_user_input.rs"]
pub(super) mod agent_user_input;
#[path = "commands/session/conversation_decisions.rs"]
pub(super) mod conversation_decisions;
#[path = "commands/session/intent_agent_session.rs"]
pub(super) mod intent_agent_session;
#[path = "commands/session/session_context/mod.rs"]
pub(super) mod session_context;
#[path = "commands/session/session_context_materials/mod.rs"]
mod session_context_materials;
#[cfg(test)]
pub(crate) use session_context_materials::specs::read_change_materials;
#[path = "commands/session/session_governance_projection/mod.rs"]
pub(super) mod session_governance_projection;
#[path = "commands/session/session_history_projection.rs"]
mod session_history_projection;
#[path = "commands/session/work_surface.rs"]
pub(super) mod work_surface;
#[path = "commands/session/workspace.rs"]
mod session_workspace;
#[path = "commands/session/ideas.rs"]
pub(super) mod ideas;
#[path = "commands/session/exploration.rs"]
pub(super) mod exploration;
#[path = "commands/session/session_history_read/mod.rs"]
pub(super) mod session_history_read;
#[path = "commands/session/session_message_queue/mod.rs"]
pub(super) mod session_message_queue;
#[path = "commands/session/session_message_steering.rs"]
pub(super) mod session_message_steering;
#[path = "commands/session/session_realtime.rs"]
pub(super) mod session_realtime;
#[path = "commands/session/subagent_communication/mod.rs"]
pub(super) mod subagent_communication;
#[path = "commands/session/subagent_selection.rs"]
pub(super) mod subagent_selection;
#[path = "commands/session/subagents/mod.rs"]
pub(super) mod subagents;
#[path = "commands/session/turn_action_receipts/mod.rs"]
pub(super) mod turn_action_receipts;

use crate::agent_runtime::capabilities as session_capabilities;
pub(super) mod action_observation;
pub(super) mod assistant_settings_tools;
pub(super) mod attempt_runtime_lifecycle;
mod attempt_runtime_remove;
mod attempt_runtime_stop;
mod capture_evidence;
mod capture_files;
#[path = "commands/change/workspace/terminal_capture.rs"]
pub(super) mod terminal_capture;
pub(super) mod command_support;
#[cfg(feature = "definition-command-test-support")]
pub use app_exit::native_release_observation_probe;
pub(crate) use definition_materials::temporary::recover_project_materials;
pub(super) mod execution_readiness;
pub(super) mod managed_components;
pub(super) mod native_preview;
pub(super) mod preview_agent_operations;
pub(super) mod preview_agent_session;
pub(super) mod preview_browser_view;
pub(super) mod preview_lifecycle;
pub(super) mod preview_lifecycle_tools;
pub(super) mod preview_runtime;
pub(super) mod projections_and_capture;
pub(crate) use ready_request::ReadyOperations;
pub(crate) use work_round::{WorkRoundAdvances, observe_work_round_release};
pub(super) mod service_configuration;
pub(super) mod service_material;
mod startup_execution;
pub(super) mod startup_test;
pub(crate) mod startup_test_resources;
pub(super) mod tauri_preview_integration;
pub(crate) use change_draft::schedule_retained_workspace_cleanup;
pub(crate) use workspace_resolution::schedule_project_execution_workspaces;

use acceptance_preflight::compute_accept_preflight_with_runtime;
use acceptance_steps::{accept_step_description, accept_step_key, release_accept_lease};
use agent_connection::prepare_agent_runtime;
use agent_turn_settlement::settle_agent_turn;
use agent_turn_submission::send_agent_message_inner;
use assistant_settings_tools::append_workspace_assistant_tools;
use attempt_runtime_lifecycle::start_attempt_services_inner;
use attempt_runtime_remove::remove_attempt_runtime_inner;
#[cfg(not(test))]
use attempt_runtime_stop::AttemptStopMode;
use attempt_runtime_stop::stop_attempt_services_inner;
#[cfg(test)]
pub(crate) use attempt_runtime_stop::{AttemptStopMode, close_attempt_services_admitted};
use candidate_and_agent_turn::{
    form_ready_result, seal_candidate_result, verify_candidate_blocking, verify_candidate_result,
};
use candidate_gate::{bind_evidence_inner, submit_evidence_inner, submit_snapshot_inner};
use change_draft::create_change_result;
use command_support::{
    BIND_EVIDENCE_TOOL, BindEvidenceToolArguments, CAPTURE_PREVIEW_TOOL, COMPUTER_PREVIEW_TOOL,
    CREATE_CHANGE_TOOL, CREATE_GUIDE_TOOL, CREATE_PRINCIPLE_TOOL, CREATE_PROJECT_SERVICE_TOOL,
    ChangeExecutionStopGuard, DELETE_GUIDE_TOOL, DELETE_PRINCIPLE_TOOL,
    DELETE_PROJECT_SERVICE_TOOL, LIST_PROJECT_SERVICES_TOOL, PREPARE_DEFINITION_TOOL,
    READ_AGENT_SETTINGS_TOOL, READ_CONTEXT_TOOL, READ_GUIDES_TOOL, READ_PRINCIPLES_TOOL,
    PREPARE_TERMINAL_CAPTURE_TOOL, PrepareTerminalCaptureArguments, READ_READY_RECEIPT_TOOL,
    RECORD_GUIDE_TOOL, REPORT_BLOCKER_TOOL, SUBMIT_EVIDENCE_TOOL, SUBMIT_READY_REQUEST_TOOL,
    SubmitEvidenceToolArguments, UPDATE_AGENT_INTENTS_TOOL,
    UPDATE_GUIDE_TOOL, UPDATE_PRINCIPLE_TOOL,
    UPDATE_PROJECT_SERVICE_TOOL, VERIFY_CANDIDATE_TOOL, begin_change_cleanup_execution_stop,
    begin_change_execution_stop, begin_project_execution_start, begin_project_execution_stop,
    begin_scoped_execution_start, definition_documents_schema, load_bound_running_runtime,
    load_change_runtime, register_active_agent_turn, require_change_capability,
    run_change_execution_owned, wait_for_change_execution_starts,
    wait_for_project_execution_starts,
};
use definition_documents::write_definition_documents;
use definition_materialization::create_principle_from_chat;
use execution_and_acceptance::{compute_preflight, resume_change_inner};
use execution_readiness::{
    commit_node_runtime_configuration, node_execution_basis_blocking, read_runtime_for_state,
};
use guide::record_guide_from_agent;
use implement_change_execution::{
    active_implement_change_execution, report_implement_change_blocker,
};
use intent_agent_session::ensure_intent_agent_session;
use preview_runtime::{
    basis_service, ensure_registered_project, now_ms, preview_provider_node,
    preview_runtime_attempt, resolve_preview_binding, runtime_attempt,
};
use project_definition::create_change_from_chat;
use project_semantics_registry::reveal_path;
use projections_and_capture::{
    ensure_registered_session, execute_run_context, load_run_change_context, plan_run_session,
    refresh_run_context_facts,
};
use session_context::{project_sessions, release_project_agent_transports, runtime_event_id};
use workspace_resolution::{
    begin_node_runtime_operation, ensure_workspace_at_commit, node_runtime_configuration,
    registered_project_source, selected_node_command, verified_attempt_workspace,
    verified_change_workspace, verified_definition_projection_workspace,
};
