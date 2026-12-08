use sdable_core::authority::{DefinitionDocuments, RequirementDefinition, SpecImpact};
use sdable_core::command_execution::CommandExecutor;
use sdable_core::error::ErrorInput;
#[cfg(test)]
use sdable_core::openspec::OpenSpecCatalog;
use sdable_core::openspec::{OpenSpecSchema, PlanMaterialContract};
use sdable_core::session::DefinitionReviewBundle;
#[cfg(test)]
use sdable_core::session_context::ContextDocument;
use std::path::Path;

pub(super) mod committed_specs;
pub(super) mod external_files;
pub(super) mod temporary;

pub(crate) trait DefinitionSteps {
    fn run<T>(
        &self,
        key: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput>;
    fn begin(&self, _key: &str) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn end(&self, _key: &str) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn group<T>(
        &self,
        _key: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        work()
    }
    fn children(
        &self,
        _parent: &str,
        _children: Vec<sdable_core::action::ActionStep>,
    ) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn child<T>(
        &self,
        _parent: &str,
        _key: &str,
        _label: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        work()
    }
    fn skip(&self, key: &str, _reason: &str) -> Result<(), ErrorInput> {
        self.run(key, || Ok(()))
    }
}

pub(super) struct DirectSteps;
impl DefinitionSteps for DirectSteps {
    fn run<T>(
        &self,
        _key: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        work()
    }
}

#[derive(Debug)]
pub(super) struct ValidatedDefinition {
    pub documents: DefinitionDocuments,
    pub requirements: Vec<RequirementDefinition>,
    pub spec_impacts: Vec<SpecImpact>,
    pub projection_metadata: String,
    pub governance_binding_digest: Option<String>,
}

pub(super) fn check_inputs(workspace: &Path) -> Result<(), ErrorInput> {
    plain_directory(&workspace.join("openspec"))?;
    for relative in ["openspec/config.yaml", "openspec/schemas", "openspec/specs"] {
        let path = workspace.join(relative);
        match std::fs::symlink_metadata(&path) {
            Ok(_) => super::definition_validation::regular_tree(&path, workspace, &mut Vec::new())?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn plain_directory(path: &Path) -> Result<(), ErrorInput> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() && !metadata.is_symlink() => Ok(()),
        Ok(_) => Err(ErrorInput::message(format!(
            "Definition material directory must be regular and must not follow symlinks: {}",
            path.display()
        ))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn check_plan_inputs(workspace: &Path, name: &str) -> Result<(), ErrorInput> {
    let root = check_plan_root(workspace, name)?;
    match std::fs::symlink_metadata(&root) {
        Ok(_) => super::definition_validation::regular_tree(&root, workspace, &mut Vec::new()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn check_plan_root(
    workspace: &Path,
    name: &str,
) -> Result<std::path::PathBuf, ErrorInput> {
    plain_directory(&workspace.join("openspec"))?;
    plain_directory(&workspace.join("openspec/changes"))?;
    let root = workspace.join("openspec/changes").join(name);
    plain_directory(&root)?;
    Ok(root)
}

#[cfg(test)]
pub(super) fn current_specs(
    workspace: &Path,
    commit: &str,
) -> Result<Vec<ContextDocument>, ErrorInput> {
    check_inputs(workspace)?;
    OpenSpecCatalog::read_baseline(workspace)
        .map_err(ErrorInput::source)?
        .specs
        .into_iter()
        .map(|document| {
            let relative = document
                .path
                .strip_prefix(workspace)
                .map_err(ErrorInput::source)?;
            Ok(ContextDocument {
                kind: "spec".into(),
                key: document.key,
                path: format!("git:{commit}:{}", relative.display()),
                content: document.raw_source,
            })
        })
        .collect()
}

pub(super) fn instructions(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
    description: &str,
    title: &str,
    pin: Option<&[u8]>,
    schema: Option<&OpenSpecSchema>,
) -> Result<serde_json::Value, ErrorInput> {
    check_plan_root(workspace, name)?;
    if let Some(schema) = schema {
        sdable_core::openspec::prepare_change_for_schema(
            executor,
            workspace,
            resources,
            node,
            name,
            description,
            title,
            schema.binding(),
        )
        .map_err(ErrorInput::source)?;
    } else if let Some(pin) = pin {
        sdable_core::openspec::prepare_pinned_change(
            executor,
            workspace,
            resources,
            node,
            name,
            description,
            title,
            pin,
        )
        .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)?;
    } else if !workspace.join("openspec/changes").join(name).is_dir() {
        sdable_core::openspec::create_openspec_change(
            executor,
            workspace,
            resources,
            node,
            name,
            description,
            title,
        )
        .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)?;
    }
    sdable_core::openspec::inspect_openspec_change_instructions(
        executor, workspace, resources, node, name,
    )
    .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)
}

#[cfg(test)]
pub(super) fn validate(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
    title: &str,
    review: &DefinitionReviewBundle,
) -> Result<ValidatedDefinition, ErrorInput> {
    validate_with_steps(
        executor,
        workspace,
        resources,
        node,
        name,
        title,
        review,
        &DirectSteps,
        None,
    )
}

/// Derive Requirements from an external workflow's declared Spec deltas with
/// the native OpenSpec parser. The external workflow may declare no
/// `proposal.md`, and `openspec show` requires one, so parse the same deltas
/// in a temporary native change instead of depending on the workflow's other
/// artifacts.
fn external_requirement_deltas(
    executor: &dyn CommandExecutor,
    resources: &Path,
    node: Option<&Path>,
    specs: &[sdable_core::authority::DefinitionSpecDocument],
) -> Result<Vec<sdable_core::openspec::OpenSpecRequirementDelta>, ErrorInput> {
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let temp = tempfile::tempdir().map_err(ErrorInput::from)?;
    let root = temp.path();
    std::fs::create_dir_all(root.join("openspec/specs")).map_err(ErrorInput::from)?;
    std::fs::write(root.join("openspec/config.yaml"), "schema: spec-driven\n")
        .map_err(ErrorInput::from)?;
    let name = "external-requirements";
    sdable_core::openspec::create_openspec_change(
        executor,
        root,
        resources,
        node,
        name,
        "External workflow requirements",
        "External workflow requirements",
    )
    .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)?;
    let change_root = root.join("openspec/changes").join(name);
    std::fs::write(
        change_root.join("proposal.md"),
        "## Why\n\nDerive Requirements from declared Spec deltas.\n\n## What Changes\n\n- Read the declared Spec deltas.\n\n## Impact\n\nSpecification material only.\n",
    )
    .map_err(ErrorInput::from)?;
    for spec in specs {
        let capability = spec.capability.trim();
        let path = change_root.join("specs").join(capability).join("spec.md");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(ErrorInput::from)?;
        }
        std::fs::write(&path, &spec.content).map_err(ErrorInput::from)?;
    }
    sdable_core::openspec::inspect_openspec_change_requirements(
        executor, root, resources, node, name,
    )
    .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)
}

fn workflow_resolution(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
    review: &DefinitionReviewBundle,
) -> Result<sdable_core::openspec::GovernanceResolution, ErrorInput> {
    if let Some(binding) = &review.schema_binding {
        return sdable_core::openspec::resolve_schema(
            executor,
            workspace,
            resources,
            node,
            &binding.schema,
        )
        .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error);
    }
    if workspace.join("openspec/changes").join(name).is_dir() {
        return sdable_core::openspec::verify_change_governance(
            executor, workspace, resources, node, name,
        )
        .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error);
    }
    sdable_core::openspec::resolve_project_schema(executor, workspace, resources, node)
        .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)
}

pub(super) fn validate_with_steps(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
    title: &str,
    review: &DefinitionReviewBundle,
    steps: &impl DefinitionSteps,
    pin: Option<&[u8]>,
) -> Result<ValidatedDefinition, ErrorInput> {
    check_inputs(workspace)?;
    let workflow = workflow_resolution(executor, workspace, resources, node, name, review)?;
    if let Some(binding) = &review.schema_binding
        && !binding.matches(&workflow)
    {
        return Err(super::definition_validation::rejection_at(
            "review.schemaBinding",
            "Definition materials do not resolve to their recorded workflow identity",
        ));
    }
    validate_under_workflow(
        executor,
        workspace,
        resources,
        node,
        name,
        title,
        review,
        steps,
        pin,
        workflow.workflow(),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn validate_under_workflow(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
    title: &str,
    review: &DefinitionReviewBundle,
    steps: &impl DefinitionSteps,
    pin: Option<&[u8]>,
    workflow: &OpenSpecSchema,
) -> Result<ValidatedDefinition, ErrorInput> {
    sdable_core::session::validate_definition_review(review)
        .map_err(super::definition_validation::rejection)?;
    sdable_core::session::validate_documents_for_contract(&review.documents, workflow)
        .map_err(|message| super::definition_validation::rejection_at("documents", message))?;
    let external_specs = if let PlanMaterialContract::External(artifacts) = workflow.materials() {
        external_files::validate_external_paths(&review.documents)?;
        let issues = sdable_core::openspec::inspect_external_submission(
            executor,
            workspace,
            resources,
            node,
            artifacts,
            &review.documents.files,
        )
        .map_err(ErrorInput::source)?;
        require_valid_documents(issues)?;
        review.documents.file_spec_documents()
    } else {
        Vec::new()
    };
    for spec in review.documents.specs.iter().chain(external_specs.iter()) {
        super::definition_materialization::safe_capability(&spec.capability)
            .map_err(super::definition_validation::rejection_source)?;
    }
    let spec_source = if external_specs.is_empty() {
        review.documents.specs.clone()
    } else {
        external_specs
    };
    let spec_impacts = super::definition_validation::spec_impacts(workspace, &spec_source)?;
    steps.end("prepareWorkspace")?;
    super::definition_documents::write_validation_documents_with_steps(
        executor,
        workspace,
        resources,
        node,
        name,
        &review.description,
        title,
        &review.documents,
        steps,
        pin,
        match workflow.materials() {
            PlanMaterialContract::External(artifacts) => Some(artifacts),
            _ => None,
        },
    )?;
    steps.run("validate", || {
        let validation = sdable_core::openspec::validate_openspec_definition(
            executor, workspace, resources, node, name,
        )
        .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)?;
        if !validation.valid {
            return require_valid_documents(validation.issues);
        }
        Ok(())
    })?;
    steps.run("projectRequirements", || {
        let deltas = if matches!(workflow.materials(), PlanMaterialContract::External(_)) {
            external_requirement_deltas(executor, resources, node, &spec_source)?
        } else {
            sdable_core::openspec::inspect_openspec_change_requirements(
                executor, workspace, resources, node, name,
            )
            .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_requirement_read_error)?
        };
        let requirements = super::definition_validation::requirement_definitions(deltas);
        Ok(ValidatedDefinition {
            spec_impacts,
            documents: review.documents.clone(),
            requirements,
            projection_metadata: std::fs::read_to_string(
                workspace
                    .join("openspec/changes")
                    .join(name)
                    .join(".openspec.yaml"),
            )
            .map_err(ErrorInput::from)?,
            governance_binding_digest: sdable_core::openspec::change_governance_binding_digest(
                workspace,
                &workspace.join("openspec/changes").join(name),
            )
            .map_err(ErrorInput::source)?,
        })
    })
}

fn require_valid_documents(
    issues: Vec<sdable_core::openspec::OpenSpecValidationIssue>,
) -> Result<(), ErrorInput> {
    if issues.is_empty() {
        return Ok(());
    }
    let message = issues
        .iter()
        .map(|issue| format!("{}: {}", issue.path, issue.message))
        .collect::<Vec<_>>()
        .join("\n");
    Err(super::agents::tool_rejection_data(
        message,
        serde_json::json!({"issues": issues}),
    ))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) fn test_git() -> crate::git::GitSession {
    crate::git::test_session()
}

#[cfg(test)]
pub(crate) fn test_output(
    executor: &dyn CommandExecutor,
    command: &mut std::process::Command,
    input: Option<Vec<u8>>,
) -> Result<std::process::Output, ErrorInput> {
    let command = std::mem::replace(command, std::process::Command::new("/usr/bin/true"));
    executor.output(
        command,
        input,
        std::time::Duration::from_secs(120),
        Box::new(()),
    )
}
