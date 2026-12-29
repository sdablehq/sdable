import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { withTiltUpstream } from "../../third-party/tilt/scripts/tilt-upstream.ts";
import { buildWriterLock } from "../../tooling/build/src/writer-lock-helper.ts";

const root = process.cwd();
const suffix = process.platform === "win32" ? ".exe" : "";
const env = {
  ...process.env,
  SDABLE_TEST_WORKSPACE_WORKER: resolve(root, "target/debug/sdable-desktop" + suffix),
  SDABLE_TEST_NODE: process.execPath,
  SDABLE_BUNDLE_WRITER_LOCK: buildWriterLock(root),
};

await withTiltUpstream({
  root: resolve(root, "third-party/tilt"),
  command: async (path, args) => {
    const result = spawnSync(path, args, { encoding: "utf8", windowsHide: true, timeout: 30000 });
    if (result.error) throw result.error;
    return { status: result.status, stdout: result.stdout };
  },
}, async ({ binary }) => {
  const tests = [
    "commands::acceptance_closing::cleanup_timestamps_use_utc_on_every_host",
    "commands::preview_agent_session::tests::closing_the_turn_interrupts_native_calls_before_the_session_lock_is_released",
    "commands::preview_agent_session::tests::closing_the_turn_preserves_the_dispatched_result_without_a_cancel_hook",
    "agent_runtime::acp_mcp_bridge::concurrency_tests::idle_close_protects_a_real_request_until_its_handler_and_delivery_finish",
    "agent_runtime::acp_mcp_bridge::threads::tests::concurrent_client_admission_and_close_never_leave_a_reader_behind",
    "preview_bundle::execution::tests::non_git_service_keeps_original_directory_and_literal_arguments",
    "resource_owner::process::removal::tests::pending_isolation_retains_the_stopped_ticket_and_blocks_removal",
    "service_bundle::tests::stopped_generation_cannot_restart_and_late_old_receipt_cannot_settle_new_run",
    "native_preview::approval::consent_cannot_outlive_the_turn_deadline_or_reviewed_policy",
    "native_preview::windows_contract::tests::advertised_window_tools_match_the_private_worker",
    ...(process.platform === "win32" ? [
      "native_preview::windows_consent::tests::requires_current_explicit_consent_and_revalidates_on_return",
    ] : []),
    "commands::local_document::chat_image::tests::reads_session_relative_sibling_and_absolute_images_by_content",
    "commands::local_document::chat_image::tests::refuses_a_small_file_with_oversize_canvas_dimensions",
    "commands::local_document::chat_image::tests::refuses_non_images_network_paths_missing_and_oversize_files",
    "commands::dictation::model::tests::removing_the_managed_copy_respects_active_dictation_and_preserves_other_files",
    "native_preview::windows_contract::tests::handshake_requires_trusted_binding_and_bounded_response",
    "native_preview::windows_contract::tests::input_requires_an_acknowledged_matching_window",
    "base_component::cua::tests::never_accept_a_bundle_driver_or_remove_a_leased_version",
    "base_component::speech::tests::cancelling_after_first_chunk_does_not_publish_or_keep_the_writer_lease",
    "base_component::speech::tests::offline_import_cannot_authorize_an_unsigned_catalog_or_bad_data",
    "base_component::tests::async_publication_failure_releases_use_lease_and_explicit_retry_installs",
    "commands::dictation::model::tests::only_allows_https_model_delivery_hosts",
    "commands::dictation::model::tests::rejects_unverified_model_before_inference",
    "control_plane::process::output::capture::tests::diagnostic_projection_is_bounded_while_material_stays_exact",
    "resource_owner::process::protocol::tests::protocol_gate_preserves_stdin_after_durable_registration",
    "resource_owner::process::protocol::tests::helper_recovers_after_volatile_activity_is_lost",
    "resource_owner::process::protocol::tests::one_helper_identity_failure_does_not_skip_independent_cleanup",
    "resource_owner::process::tests::workspace_roots_survive_protocol_round_trip_without_accessing_the_share",
    "resource_owner::process::tests::same_generation_is_recovered_and_stale_ticket_cannot_stop_it",
    "workspace_metrics::job::tests::orphan_cache_needs_a_matching_job_and_cpu_uses_the_latest_interval",
    "workspace_metrics::tests::cached_observation_keeps_time_and_cannot_prove_new_owner_is_stopped",
    "workspace_tilt::tests::live_preview_stop_start_reuses_workspace_and_releases_supervisor",
  ];
  const result = spawnSync("cargo", [
    "test", "--locked", "-p", "sdable-desktop", "--lib", "--",
    "--include-ignored", "--exact", "--test-threads=1", "--color", "never", ...tests,
  ], { env: { ...env, SDABLE_TEST_TILT_ENTRY: binary }, encoding: "utf8", windowsHide: true,
    stdio: ["ignore", "pipe", "inherit"] });
  if (result.error) throw result.error;
  if (result.stdout) console.log(result.stdout);
  if (result.status !== 0 && !result.stdout?.includes("running ")) {
    throw new Error("Desktop Host test executable did not start. See Cargo loader or linker diagnostics above.");
  }
  if (result.status !== 0 || tests.some(name => !result.stdout.includes("test " + name + " ... ok"))) {
    throw new Error("Desktop Host metrics and Tilt lifecycle contracts failed");
  }
});
