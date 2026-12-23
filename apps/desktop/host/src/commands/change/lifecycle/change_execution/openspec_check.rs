use super::*;
use sdable_core::{
    action::startup::DRAFT_OPENSPEC_CHECK,
    checks::{CheckConclusion, CheckDetail, CheckFailure, CheckItem, CheckReason},
    openspec::{OpenSpecRuntimeError, OpenSpecValidationResult},
};

const TITLE: &str = "OpenSpec 启动检查";

pub(super) fn validate_workspace_context(
    change: &ChangeRecord,
    workspace: &Path,
) -> Result<(), ErrorInput> {
    // inspect already checked the target commit and the confirmed delivery.
    // A standalone delivery projects no OpenSpec directory into this worktree.
    if change.delivery.is_some() && change.definition_documents.is_none() {
        return Ok(());
    }
    let name = change
        .open_spec_change_name
        .as_deref()
        .ok_or("Change has no OpenSpec identity")?;
    crate::commands::context_governance::validate_change_local_context(
        workspace,
        &workspace.join("openspec/changes").join(name),
    )?;
    Ok(())
}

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
    initiative_member: bool,
) -> Result<CheckItem, startup_execution::StartupFailure> {
    if let Some(check) = plan_issue_check(change)? {
        return Ok(check);
    }
    if let Some(d) = change.delivery.as_ref() {
        change.verify_delivery().map_err(ErrorInput::source)?;
        state.git.execute_sync(|git| {
            if change.definition_documents.is_none()
                && crate::commands::change_draft::requires_definition_documents(
                    git, source, commit,
                )?
            {
                return Err("The target project requires workflow documents before startup".into());
            }
            crate::commands::change_draft::validate_delivery_basis(git, source, commit, d)
        })?;
        state
            .change
            .authority
            .read_owned(&change.project_id, |repo| {
                for m in &d.materials {
                    let original =
                        repo.change_original(&change.project_id, &change.id, &m.version)?;
                    if original["manifest"].as_str() != Some(m.manifest.as_str()) {
                        return Err(
                            "The referenced original no longer matches the definition".into()
                        );
                    }
                }
                Ok(())
            })?;
        if change.definition_documents.is_none() {
            return Ok(settled(CheckConclusion::NotApplicable {
                reason: CheckReason::new(
                    "openSpecNotRequired",
                    "当前方案使用独立的交付需求，无需校验 OpenSpec 文档",
                ),
            }));
        }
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
                    if validation.valid
                        && crate::commands::trial_archive::has_material_delta(documents)
                    {
                        let capabilities =
                            crate::commands::trial_archive::spec_capabilities(documents);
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
    match observation {
        Ok(validation) => Ok(conclusion(validation)),
        Err(error) => {
            if initiative_member && let Some(check) = archive_revision_block(&error) {
                return Ok(check);
            }
            Err(failed(error))
        }
    }
}

fn archive_revision_block(error: &ErrorInput) -> Option<CheckItem> {
    if error.has_handling_failure() {
        return None;
    }
    let OpenSpecRuntimeError::CommandFailed { issues, .. } =
        error.find_source::<OpenSpecRuntimeError>()?
    else {
        return None;
    };
    if issues.is_empty()
        || issues
            .iter()
            .any(|issue| issue["code"] != "archive_spec_update_failed")
    {
        return None;
    }
    let mut reason = CheckReason::new("definitionNeedsRevision", "需要修订 Definition");
    reason.details = vec![CheckDetail::Paths {
        label: "OpenSpec".to_owned(),
        paths: issues
            .iter()
            .filter_map(|issue| issue["message"].as_str().map(str::to_owned))
            .collect(),
    }];
    Some(settled(CheckConclusion::Blocked { reason }))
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

pub(super) fn initiative_basis_changed() -> CheckItem {
    settled(CheckConclusion::Blocked {
        reason: CheckReason::new("initiativeStartChanged", "专项成员的启动依据已变化"),
    })
}

pub(super) fn is_initiative_basis_changed(check: &CheckItem) -> bool {
    matches!(&check.state, sdable_core::checks::CheckState::Settled {
        conclusion: CheckConclusion::Blocked { reason },
    } if reason.code == "initiativeStartChanged")
}

pub(super) fn initiative_target_missing_predecessor() -> CheckItem {
    settled(CheckConclusion::Blocked {
        reason: CheckReason::new(
            "definitionNeedsRevision",
            "当前目标提交未包含直接前序的合入结果",
        ),
    })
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
