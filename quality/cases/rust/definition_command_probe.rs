#![cfg(test)]

fn main() {
    if let Some(code) = sdable_desktop_lib::run_resource_owner() {
        std::process::exit(code);
    }
    if let Some(code) = sdable_desktop_lib::run_cleanup_worker() {
        std::process::exit(code);
    }
    if std::env::args().any(|arg| arg == "--change-delete") {
        sdable_desktop_lib::definition_command_probe::run_change_delete();
    } else if std::env::args().any(|arg| arg == "--revision-metadata") {
        sdable_desktop_lib::definition_command_probe::run_revision_metadata();
    } else if std::env::args().any(|arg| arg == "--work-round-definition-revisions") {
        sdable_desktop_lib::definition_command_probe::run_work_round_definition_revisions();
    } else if std::env::args().any(|arg| arg == "--ready-destination") {
        sdable_desktop_lib::definition_command_probe::run_ready_destination();
    } else if std::env::args().any(|arg| arg == "--stop-history") {
        sdable_desktop_lib::definition_command_probe::run_stop_history();
    } else if std::env::args().any(|arg| arg == "--round-progress") {
        sdable_desktop_lib::definition_command_probe::run_round_progress();
    } else if std::env::args().any(|arg| arg == "--worker-play-recovery") {
        sdable_desktop_lib::definition_command_probe::run_worker_play_recovery();
    } else if std::env::args().any(|arg| arg == "--ready-retry") {
        sdable_desktop_lib::definition_command_probe::run_ready_retry();
    } else if std::env::args().any(|arg| arg == "--new-worker-failure") {
        sdable_desktop_lib::definition_command_probe::run_new_worker_failure();
    } else if std::env::args().any(|arg| arg == "--executor-wait") {
        sdable_desktop_lib::definition_command_probe::run_executor_wait();
    } else if std::env::args().any(|arg| arg == "--worker-failure") {
        sdable_desktop_lib::definition_command_probe::run_worker_failure();
    } else if std::env::args().any(|arg| arg == "--reviewer-resume") {
        sdable_desktop_lib::definition_command_probe::run_reviewer_resume();
    } else if std::env::args().any(|arg| arg == "--work-round-resume") {
        sdable_desktop_lib::definition_command_probe::run_work_round_resume();
    } else if std::env::args().any(|arg| arg == "--first-work-round-start") {
        sdable_desktop_lib::definition_command_probe::run_first_work_round_start();
    } else if std::env::args().any(|arg| arg == "--human-start-ready") {
        sdable_desktop_lib::definition_command_probe::run_human_start_ready();
    } else if std::env::args().any(|arg| arg == "--work-round-start") {
        sdable_desktop_lib::definition_command_probe::run_work_round_start();
    } else if std::env::args().any(|arg| arg == "--retained-draft-creation") {
        sdable_desktop_lib::definition_command_probe::run_retained_draft_creation();
    } else if std::env::args().any(|arg| arg == "--orchestration-agent") {
        sdable_desktop_lib::definition_command_probe::run_orchestration_agent();
    } else if std::env::args().any(|arg| arg == "--orchestration-closeout") {
        sdable_desktop_lib::definition_command_probe::run_orchestration_closeout();
    } else if std::env::args().any(|arg| arg == "--plan-material-exit") {
        sdable_desktop_lib::definition_command_probe::run_plan_material_exit(false);
    } else if std::env::args().any(|arg| arg == "--plan-material-exit-retry") {
        sdable_desktop_lib::definition_command_probe::run_plan_material_exit(true);
    } else if std::env::args().any(|arg| arg == "--accept-cleanup") {
        sdable_desktop_lib::definition_command_probe::run_accept_cleanup();
    } else if std::env::args().len() == 1
        || std::env::args().any(|arg| arg == "--project-close-turn-journal")
    {
        sdable_desktop_lib::definition_command_probe::run_project_close_turn_journal();
    } else {
        panic!("unknown Definition command probe option");
    }
}
