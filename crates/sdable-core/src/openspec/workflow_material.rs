use super::{
    GovernanceResolution, OpenSpecRuntimeError, OpenSpecValidationIssue, PlanMaterialContract,
    artifact_outputs::resolve_artifact_outputs_with_gateway, gateway::OpenSpecGateway,
};
use crate::{authority::DefinitionFileDocument, command_execution::CommandExecutor};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub(super) fn reject_archive_blockers(
    mut result: super::OpenSpecValidationResult,
) -> super::OpenSpecValidationResult {
    for issue in &mut result.issues {
        // The bundled validator emits this advisory only for archive precondition failures.
        // Its separate advisory for an incomplete check leaves execution errors to the archive.
        if issue.level == "INFO"
            && issue
                .message
                .starts_with("Archive would refuse this delta: ")
        {
            issue.level = "ERROR".into();
            result.valid = false;
        }
    }
    result
}

pub(super) fn inspect(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    gateway: &OpenSpecGateway,
    change_root: &Path,
    resolution: &GovernanceResolution,
) -> Result<Vec<OpenSpecValidationIssue>, OpenSpecRuntimeError> {
    match resolution.workflow().materials() {
        PlanMaterialContract::Official => Ok(Vec::new()),
        PlanMaterialContract::Sdable => {
            super::inspect_local_context_map(workspace)?;
            Ok(Vec::new())
        }
        PlanMaterialContract::External(artifacts) => {
            let outputs = resolve_artifact_outputs_with_gateway(
                executor,
                workspace,
                gateway,
                change_root,
                artifacts,
            )?;
            Ok(external_issues(artifacts, &outputs, None))
        }
    }
}

pub fn inspect_external_submission(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    artifacts: &[super::SchemaArtifact],
    submitted: &[DefinitionFileDocument],
) -> Result<Vec<OpenSpecValidationIssue>, OpenSpecRuntimeError> {
    let path_error = |error: std::io::Error| {
        OpenSpecRuntimeError::ProcessFailed(format!(
            "Prepare artifact paths for validation: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    };
    if let Err((index, message)) = crate::session::validate_document_file_paths(submitted) {
        return Ok(vec![OpenSpecValidationIssue {
            level: "error".into(),
            path: submitted[index].path.clone(),
            message,
        }]);
    }
    let paths = tempfile::tempdir().map_err(path_error)?;
    for file in submitted {
        let path = paths.path().join(file.path.trim());
        fs::create_dir_all(path.parent().unwrap_or(paths.path())).map_err(path_error)?;
        fs::File::create(path).map_err(path_error)?;
    }
    let outputs = super::resolve_artifact_outputs(
        executor,
        workspace,
        resources,
        node,
        paths.path(),
        artifacts,
    )?;
    Ok(external_issues(artifacts, &outputs, Some(submitted)))
}

fn external_issues(
    artifacts: &[super::SchemaArtifact],
    outputs: &[Vec<String>],
    submitted: Option<&[DefinitionFileDocument]>,
) -> Vec<OpenSpecValidationIssue> {
    let supplied = submitted.map(|files| {
        files
            .iter()
            .map(|file| file.path.trim())
            .collect::<BTreeSet<_>>()
    });
    let mut issues: Vec<_> = artifacts
        .iter()
        .zip(outputs)
        .filter(|(artifact, paths)| {
            artifact.required
                && !paths.iter().any(|path| {
                    supplied
                        .as_ref()
                        .is_none_or(|files| files.contains(path.as_str()))
                })
        })
        .map(|(artifact, _)| OpenSpecValidationIssue {
            level: "error".into(),
            path: artifact.generates.clone(),
            message: format!("Missing required workflow artifact {}", artifact.id),
        })
        .collect();
    if let Some(supplied) = supplied {
        let declared = outputs
            .iter()
            .flatten()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        issues.extend(
            supplied
                .difference(&declared)
                .map(|path| OpenSpecValidationIssue {
                    level: "error".into(),
                    path: (*path).to_owned(),
                    message: "The workflow does not declare this path".into(),
                }),
        );
    }
    issues
}

pub(super) fn require(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    gateway: &OpenSpecGateway,
    change_root: &Path,
    resolution: &GovernanceResolution,
) -> Result<(), OpenSpecRuntimeError> {
    let issues = inspect(executor, workspace, gateway, change_root, resolution)?;
    if issues.is_empty() {
        return Ok(());
    }
    Err(OpenSpecRuntimeError::Governance(
        issues
            .iter()
            .map(|issue| format!("{}: {}", issue.path, issue.message))
            .collect::<Vec<_>>()
            .join("\n"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_rejection_preserves_the_producer_code_and_leaves_execution_failures_untouched() {
        let failure = |code| OpenSpecRuntimeError::CommandFailed {
            detail: "OpenSpec archive failed".into(),
            issues: vec![
                serde_json::json!({"severity":"error","code":code,"message":"Original archive diagnostic"}),
            ],
        };
        let content = failure("archive_spec_validation_failed");
        let issues = content.archive_spec_rejection_data().unwrap();
        assert_eq!(
            issues["issues"][0]["code"],
            "archive_spec_validation_failed"
        );
        assert_eq!(issues["issues"][0]["path"], "documents.specs");
        assert_eq!(
            issues["issues"][0]["message"],
            "Original archive diagnostic"
        );
        assert!(
            failure("archive_spec_update_failed")
                .archive_spec_rejection_data()
                .is_none()
        );
        assert!(
            failure("archive_error")
                .archive_spec_rejection_data()
                .is_none()
        );
    }

    #[test]
    fn saved_artifacts_do_not_supply_missing_submitted_files() {
        let artifacts = [super::super::SchemaArtifact {
            id: "review".into(),
            generates: "review.md".into(),
            required: true,
        }];
        let outputs = [vec!["review.md".into()]];
        assert!(external_issues(&artifacts, &outputs, None).is_empty());
        let files = [DefinitionFileDocument {
            path: "notes.md".into(),
            content: "# Notes".into(),
        }];
        let issues = external_issues(&artifacts, &outputs, Some(&files));
        assert_eq!(
            issues
                .iter()
                .map(|issue| issue.path.as_str())
                .collect::<Vec<_>>(),
            ["review.md", "notes.md"]
        );
    }
}
