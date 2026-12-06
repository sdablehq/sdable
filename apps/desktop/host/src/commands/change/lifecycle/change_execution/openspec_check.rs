use super::*;
use sdable_core::{
    action::startup::DRAFT_OPENSPEC_CHECK,
    checks::{CheckConclusion, CheckDetail, CheckFailure, CheckItem, CheckReason},
    openspec::OpenSpecValidationResult,
};

const TITLE: &str = "OpenSpec 启动检查";

pub(super) fn plan_issue_check(
    change: &ChangeRecord,
) -> Result<Option<CheckItem>, startup_execution::StartupFailure> {
    if let (Some(documents), Some(fingerprint)) = (
        change.definition_documents.as_ref(),
        change.definition_fingerprint.as_deref(),
    ) && sdable_core::authority::definition_documents_fingerprint(documents) != fingerprint
    {
        return Err("the recorded Change Definition changed after validation".into());
    }
    let Some(issue) = sdable_core::authority::first_start_plan_issue(change) else {
        return Ok(None);
    };
    let mut reason = CheckReason::new(
        "noApplicableDefinition",
        "缺少或需要更新适用于本次启动的完整 Definition",
    );
    reason.details = vec![CheckDetail::Paths {
        label: "Definition".into(),
        paths: vec![match issue {
            sdable_core::authority::FirstStartPlanIssue::Missing => {
                "this Draft has no saved Definition".to_string()
            }
            sdable_core::authority::FirstStartPlanIssue::Outdated => {
                "the saved Definition no longer matches the current Change material".to_string()
            }
        }],
    }];
    Ok(Some(settled(CheckConclusion::Blocked { reason })))
}

pub(super) fn inspect(
    state: &RegistryState,
    change: &ChangeRecord,
    source: &std::path::Path,
    destination_ref: &str,
    commit: &str,
    command: &str,
) -> Result<CheckItem, startup_execution::StartupFailure> {
    if let Some(check) = plan_issue_check(change)? {
        return Ok(check);
    }
    let observation = (|| {
        let documents = change
            .definition_documents
            .as_ref()
            .ok_or("recorded Definition documents are unavailable")?;
        let node = selected_node_command(state)?;
        let database = super::super::definition_instructions::project_database_path(
            state,
            &change.project_id,
        )?;
        let context = super::super::definition_materials::temporary::MaterialContext {
            on_started: None,
            project_id: &change.project_id,
            change_id: Some(&change.id),
            database_path: &database,
            owner: command,
            request_id: command,
        };
        state.git.execute_sync(|git| {
            super::super::definition_materials::temporary::with_material(
                git,
                source,
                &context,
                commit,
                destination_ref,
                |_, material, executor| {
                    let name = change
                        .open_spec_change_name
                        .as_deref()
                        .ok_or("Change has no OpenSpec identity")?;
                    write_definition_documents(
                        executor,
                        material,
                        &state.resource_dir,
                        node.as_deref(),
                        change,
                        documents,
                        crate::commands::context_governance::creation_pin(
                            git,
                            source,
                            &state.change,
                            &change.project_id,
                            Some(&change.id),
                        )?
                        .as_deref(),
                    )?;
                    let validation = validate(
                        executor,
                        material,
                        &state.resource_dir,
                        node.as_deref(),
                        name,
                    )?;
                    if validation.valid && crate::commands::trial_archive::has_material_delta(documents)
                    {
                        let capabilities = documents
                            .specs
                            .iter()
                            .map(|spec| spec.capability.trim().to_owned())
                            .collect::<Vec<_>>();
                        crate::commands::trial_archive::archive_and_read_back(
                            executor,
                            material,
                            &state.resource_dir,
                            node.as_deref(),
                            name,
                            &capabilities,
                            &documents.contexts,
                        )?;
                    }
                    Ok(validation)
                },
            )
        })
    })();
    observation.map(conclusion).map_err(failed)
}

fn validate(
    executor: &dyn sdable_core::command_execution::CommandExecutor,
    material: &std::path::Path,
    resources: &std::path::Path,
    node: Option<&std::path::Path>,
    name: &str,
) -> Result<OpenSpecValidationResult, ErrorInput> {
    sdable_core::openspec::validate_openspec_change(executor, material, resources, node, name)
        .map_err(ErrorInput::source)
}

fn conclusion(validation: OpenSpecValidationResult) -> CheckItem {
    if validation.valid {
        return settled(CheckConclusion::Passed);
    }
    let mut reason = CheckReason::new("definitionNeedsRevision", "需要修订 Definition");
    reason.details = validation
        .issues
        .into_iter()
        .map(|issue| CheckDetail::Paths {
            label: format!("[{}] {}", issue.level, issue.path),
            paths: vec![issue.message],
        })
        .collect();
    settled(CheckConclusion::Blocked { reason })
}

fn settled(conclusion: CheckConclusion) -> CheckItem {
    crate::check_projection::settled(DRAFT_OPENSPEC_CHECK, TITLE, conclusion)
}

pub(super) fn failed(error: ErrorInput) -> startup_execution::StartupFailure {
    let mut failure = startup_execution::StartupFailure::from(error);
    let check = settled(CheckConclusion::Failed {
        error: CheckFailure::from(&failure.0),
    });
    if !failure.0.context.is_object() {
        failure.0.context = serde_json::json!({"upstreamContext": failure.0.context});
    }
    failure.0.context["startupChecks"] = serde_json::json!([check]);
    failure
}

#[cfg(test)]
mod tests;
