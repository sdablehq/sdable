use sdable_core::{command_execution::CommandExecutor, error::ErrorInput};
mod fixed_projection;
pub(super) mod recovery;
use super::definition_materialization::set_skip_specs;
use super::definition_revision::definition_projection_target as target;
pub(super) use fixed_projection::project_scoped_documents;

enum MetadataSource<'a> {
    Projection(Option<&'a str>),
    IsolatedValidation(Option<&'a [sdable_core::openspec::SchemaArtifact]>),
}

pub(super) fn write_definition_documents(
    executor: &dyn CommandExecutor,
    workspace_path: &std::path::Path,
    resource_dir: &std::path::Path,
    selected_node: Option<&std::path::Path>,
    change: &sdable_core::authority::ChangeRecord,
    documents: &sdable_core::authority::DefinitionDocuments,
    pin: Option<&[u8]>,
) -> Result<(), ErrorInput> {
    let change_name = change
        .open_spec_change_name
        .as_deref()
        .ok_or_else(|| "OpenSpec Change name is unavailable")?;
    let change_root = workspace_path.join("openspec/changes").join(change_name);
    if pin.is_none() && change_root.try_exists().map_err(ErrorInput::source)? {
        sdable_core::openspec::verify_change_governance(
            executor,
            workspace_path,
            resource_dir,
            selected_node,
            change_name,
        )
        .map_err(ErrorInput::source)?;
    }
    write_named_documents_with_steps_and_metadata(
        executor,
        workspace_path,
        resource_dir,
        selected_node,
        change_name,
        &change.description,
        &change.title,
        documents,
        &super::definition_materials::DirectSteps,
        MetadataSource::Projection(None),
        pin,
    )
}

pub(crate) fn write_validation_documents_with_steps(
    executor: &dyn CommandExecutor,
    workspace_path: &std::path::Path,
    resource_dir: &std::path::Path,
    selected_node: Option<&std::path::Path>,
    change_name: &str,
    description: &str,
    title: &str,
    documents: &sdable_core::authority::DefinitionDocuments,
    steps: &impl super::definition_materials::DefinitionSteps,
    pin: Option<&[u8]>,
    artifacts: Option<&[sdable_core::openspec::SchemaArtifact]>,
) -> Result<(), ErrorInput> {
    write_named_documents_with_steps_and_metadata(
        executor,
        workspace_path,
        resource_dir,
        selected_node,
        change_name,
        description,
        title,
        documents,
        steps,
        MetadataSource::IsolatedValidation(artifacts),
        pin,
    )
}

fn write_named_documents_with_steps_and_metadata(
    executor: &dyn CommandExecutor,
    workspace_path: &std::path::Path,
    resource_dir: &std::path::Path,
    selected_node: Option<&std::path::Path>,
    change_name: &str,
    description: &str,
    title: &str,
    documents: &sdable_core::authority::DefinitionDocuments,
    steps: &impl super::definition_materials::DefinitionSteps,
    metadata: MetadataSource<'_>,
    pin: Option<&[u8]>,
) -> Result<(), ErrorInput> {
    let change_root = super::definition_materials::check_plan_root(workspace_path, change_name)?;
    match metadata {
        MetadataSource::IsolatedValidation(Some(_)) => {
            target::declared_files(&change_root, target::MANAGED_FILES)?;
        }
        MetadataSource::IsolatedValidation(None) | MetadataSource::Projection(_) => {
            super::definition_materials::check_plan_inputs(workspace_path, change_name)?;
        }
    }
    if documents.uses_files() {
        return write_external_documents_with_steps(
            executor,
            workspace_path,
            resource_dir,
            selected_node,
            change_name,
            description,
            title,
            documents,
            steps,
            metadata,
            pin,
        );
    }
    let expected = target::document_contents(documents, "")?;
    let observed = target::spec_files(&change_root)?;
    steps.group("writeDocuments", || {
        let mut prior: Option<&str> = None;
        let children = sdable_core::action::definition_plan::DOCUMENTS
            .iter()
            .map(|key| {
                let step = sdable_core::action::ActionStep {
                    key: (*key).into(),
                    depends_on: Some(prior.into_iter().map(str::to_owned).collect()),
                    ..Default::default()
                };
                prior = Some(key);
                step
            })
            .collect();
        steps.children("writeDocuments", children)?;
        steps.run("createChange", || match metadata {
            MetadataSource::Projection(Some(contents)) => {
                std::fs::create_dir_all(&change_root).map_err(ErrorInput::from)?;
                std::fs::write(change_root.join(".openspec.yaml"), contents)
                    .map_err(ErrorInput::from)
            }
            MetadataSource::Projection(None) | MetadataSource::IsolatedValidation(_) => {
                if let Some(pin) = pin {
                    sdable_core::openspec::prepare_pinned_change(
                        executor,
                        workspace_path,
                        resource_dir,
                        selected_node,
                        change_name,
                        description,
                        title,
                        pin,
                    )
                    .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)?;
                } else if !change_root.is_dir() {
                    sdable_core::openspec::create_openspec_change(
                        executor,
                        workspace_path,
                        resource_dir,
                        selected_node,
                        change_name,
                        description,
                        title,
                    )
                    .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)?;
                } else if matches!(metadata, MetadataSource::IsolatedValidation(_)) {
                    complete_validation_metadata(&change_root)?;
                }
                set_skip_specs(&change_root, documents.specs.is_empty())
            }
        })?;
        steps.run("writeProposal", || {
            std::fs::write(change_root.join("proposal.md"), &documents.proposal)
                .map_err(ErrorInput::from)?;
            for context in &documents.contexts {
                write_context_document(workspace_path, context)?;
            }
            Ok(())
        })?;
        for (path, digest) in &observed {
            if !expected.contains_key(path) {
                fixed_projection::remove_obsolete(
                    workspace_path,
                    &change_root,
                    &change_root.join(path),
                    digest,
                )?;
            }
        }
        if documents.specs.is_empty() {
            steps.skip("writeSpecs", "No Spec delta; no capability files written")?;
        } else {
            steps.run("writeSpecs", || {
                for spec in &documents.specs {
                    let capability = spec.capability.trim();
                    let relative = format!("specs/{capability}/spec.md");
                    steps.child(
                        "writeSpecs",
                        &format!("writeSpec:{capability}"),
                        capability,
                        || {
                            fixed_projection::publish(
                                workspace_path,
                                &change_root.join(&relative),
                                &spec.content,
                                observed.get(&relative),
                                &target::digest(&spec.content),
                            )
                        },
                    )?;
                }
                Ok(())
            })?;
        }
        steps.run("writeDesign", || {
            std::fs::write(change_root.join("design.md"), &documents.design)
                .map_err(ErrorInput::from)
        })?;
        steps.run("writeTasks", || {
            std::fs::write(change_root.join("tasks.md"), &documents.tasks).map_err(ErrorInput::from)
        })?;
        Ok(())
    })
}

#[allow(clippy::too_many_arguments)]
fn write_external_documents_with_steps(
    executor: &dyn CommandExecutor,
    workspace_path: &std::path::Path,
    resource_dir: &std::path::Path,
    selected_node: Option<&std::path::Path>,
    change_name: &str,
    description: &str,
    title: &str,
    documents: &sdable_core::authority::DefinitionDocuments,
    steps: &impl super::definition_materials::DefinitionSteps,
    metadata: MetadataSource<'_>,
    pin: Option<&[u8]>,
) -> Result<(), ErrorInput> {
    let change_root = workspace_path.join("openspec/changes").join(change_name);
    let expected = target::document_contents(documents, "")?;
    let observed = if let MetadataSource::IsolatedValidation(Some(artifacts)) = metadata {
        let outputs = target::external_outputs(
            executor,
            workspace_path,
            resource_dir,
            selected_node,
            &change_root,
            artifacts,
        )?;
        target::declared_files(&change_root, outputs.iter().flatten().map(String::as_str))?
    } else {
        target::document_files(&change_root)?
    };
    let specs = documents.file_spec_documents();
    steps.group("writeDocuments", || {
        steps.children(
            "writeDocuments",
            vec![
                sdable_core::action::ActionStep {
                    key: "createChange".into(),
                    ..Default::default()
                },
                sdable_core::action::ActionStep {
                    key: "writeSpecs".into(),
                    depends_on: Some(vec!["createChange".into()]),
                    ..Default::default()
                },
                sdable_core::action::ActionStep {
                    key: "writeFiles".into(),
                    depends_on: Some(vec!["writeSpecs".into()]),
                    ..Default::default()
                },
            ],
        )?;
        steps.run("createChange", || match metadata {
            MetadataSource::Projection(Some(contents)) => {
                std::fs::create_dir_all(&change_root).map_err(ErrorInput::from)?;
                std::fs::write(change_root.join(".openspec.yaml"), contents)
                    .map_err(ErrorInput::from)
            }
            MetadataSource::Projection(None) | MetadataSource::IsolatedValidation(_) => {
                if let Some(pin) = pin {
                    sdable_core::openspec::prepare_pinned_change(
                        executor,
                        workspace_path,
                        resource_dir,
                        selected_node,
                        change_name,
                        description,
                        title,
                        pin,
                    )
                    .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)?;
                } else if !change_root.is_dir() {
                    sdable_core::openspec::create_openspec_change(
                        executor,
                        workspace_path,
                        resource_dir,
                        selected_node,
                        change_name,
                        description,
                        title,
                    )
                    .map_err(sdable_core::openspec::OpenSpecRuntimeError::into_definition_error)?;
                } else if matches!(metadata, MetadataSource::IsolatedValidation(_)) {
                    complete_validation_metadata(&change_root)?;
                }
                set_skip_specs(&change_root, specs.is_empty())
            }
        })?;
        if specs.is_empty() {
            steps.skip("writeSpecs", "No Spec delta; no capability files written")?;
        } else {
            steps.run("writeSpecs", || {
                for spec in &specs {
                    let capability = spec.capability.trim();
                    let relative = format!("specs/{capability}/spec.md");
                    steps.child(
                        "writeSpecs",
                        &format!("writeSpec:{capability}"),
                        capability,
                        || {
                            fixed_projection::publish(
                                workspace_path,
                                &change_root.join(&relative),
                                &spec.content,
                                observed.get(&relative),
                                &target::digest(&spec.content),
                            )
                        },
                    )?;
                }
                Ok(())
            })?;
        }
        steps.run("writeFiles", || {
            let mut index = 0usize;
            for file in &documents.files {
                let path = file.path.trim();
                if is_external_spec_path(path) {
                    continue;
                }
                if !sdable_core::session::valid_document_file_path(path) {
                    return Err(ErrorInput::message(format!(
                        "invalid Definition file path: {path}"
                    )));
                }
                let key = format!("writeFile:{index}");
                steps.child("writeFiles", &key, path, || {
                    fixed_projection::publish(
                        workspace_path,
                        &change_root.join(path),
                        &file.content,
                        observed.get(path),
                        &target::digest(&file.content),
                    )
                })?;
                index += 1;
            }
            Ok(())
        })?;
        for (path, digest) in &observed {
            if !expected.contains_key(path) {
                fixed_projection::remove_obsolete(
                    workspace_path,
                    &change_root,
                    &change_root.join(path),
                    digest,
                )?;
            }
        }
        Ok(())
    })
}

fn is_external_spec_path(path: &str) -> bool {
    sdable_core::authority::DefinitionDocuments::spec_delta_capability(path).is_some()
}

fn write_context_document(
    workspace: &std::path::Path,
    context: &sdable_core::authority::DefinitionContextDocument,
) -> Result<(), ErrorInput> {
    let id = super::definition_materialization::safe_context(&context.context)?;
    let path = workspace
        .join("openspec/specs")
        .join(id)
        .join("context.yaml");
    fixed_projection::publish_context(workspace, &path, &context.content)
}

fn complete_validation_metadata(change_root: &std::path::Path) -> Result<(), ErrorInput> {
    use std::io::Write;
    let path = change_root.join(".openspec.yaml");
    let initialize = || -> std::io::Result<()> {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => file.write_all(b"schema: spec-driven\n"),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(error),
        }
    };
    initialize().map_err(|error| {
        ErrorInput::from(error).context(format!(
            "Could not initialize Definition validation metadata: {}",
            path.display()
        ))
    })
}
