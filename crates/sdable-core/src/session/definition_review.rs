use crate::authority::{
    DefinitionContextDocument, DefinitionDocuments, DefinitionFileDocument, DefinitionSpecDocument,
};
use crate::openspec::SchemaBinding;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionReviewBundle {
    pub version: u8,
    pub locale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination_ref: Option<String>,
    pub description: String,
    #[serde(default, rename = "delivery", skip_serializing_if = "Option::is_none")]
    pub legacy_scope: Option<crate::authority::legacy_scope::LegacyScope>,
    #[serde(default, deserialize_with = "strict_documents")]
    pub documents: DefinitionDocuments,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_binding: Option<SchemaBinding>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StrictSpecDocument {
    capability: String,
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StrictContextDocument {
    context: String,
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StrictFileDocument {
    path: String,
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StrictDocuments {
    #[serde(default)]
    references: Vec<crate::authority::references::DefinitionReference>,
    #[serde(default)]
    proposal: String,
    #[serde(default)]
    specs: Vec<StrictSpecDocument>,
    #[serde(default)]
    contexts: Vec<StrictContextDocument>,
    #[serde(default)]
    design: String,
    #[serde(default)]
    tasks: String,
    #[serde(default)]
    files: Vec<StrictFileDocument>,
}

pub(crate) fn strict_documents<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<DefinitionDocuments, D::Error> {
    let documents = StrictDocuments::deserialize(deserializer)?;
    Ok(DefinitionDocuments {
        references: documents.references,
        proposal: documents.proposal,
        specs: documents
            .specs
            .into_iter()
            .map(|spec| DefinitionSpecDocument {
                capability: spec.capability,
                content: spec.content,
            })
            .collect(),
        design: documents.design,
        tasks: documents.tasks,
        contexts: documents
            .contexts
            .into_iter()
            .map(|context| DefinitionContextDocument {
                context: context.context,
                content: context.content,
            })
            .collect(),
        files: documents
            .files
            .into_iter()
            .map(|file| DefinitionFileDocument {
                path: file.path,
                content: file.content,
            })
            .collect(),
    })
}

impl DefinitionReviewBundle {
    pub fn is_legacy_standalone(&self) -> bool {
        self.legacy_scope.is_some() && self.documents == DefinitionDocuments::default()
    }

    pub fn validate_existing_intent(&self, description: &str) -> Result<(), String> {
        self.validate_existing_identity()?;
        self.validate_description(description)
    }

    pub fn validate_existing_identity(&self) -> Result<(), String> {
        if self.title.is_some() || self.destination_ref.is_some() {
            return Err(
                "Existing Change OpenSpec updates cannot change title or destinationRef".into(),
            );
        }
        Ok(())
    }

    pub fn validate_description(&self, description: &str) -> Result<(), String> {
        if self.description != description {
            return Err(
                "OpenSpec must preserve the exact Description; explicitly edit user intent first"
                    .into(),
            );
        }
        Ok(())
    }
}

pub(super) fn validate_definition_review_v1_shape(
    review: &DefinitionReviewBundle,
) -> Result<(), String> {
    if review.version != 1 {
        return Err(format!(
            "unsupported Definition review version: {}",
            review.version
        ));
    }
    if review
        .title
        .as_ref()
        .is_some_and(|value| value.trim().is_empty())
        || review
            .destination_ref
            .as_ref()
            .is_some_and(|value| value.trim().is_empty())
    {
        return Err("Definition title and destinationRef must be nonempty when supplied".into());
    }
    if review.locale.trim().is_empty() || review.description.trim().is_empty() {
        return Err("Definition review locale and Description are required".into());
    }
    if let Some(definition) = &review.legacy_scope {
        definition.validate().map_err(|e| e.to_string())?;
        if review.is_legacy_standalone() {
            return Ok(());
        }
    }
    validate_documents_shape(&review.documents)
}

fn validate_documents_shape(documents: &DefinitionDocuments) -> Result<(), String> {
    if documents.uses_files() {
        let has_internal = !documents.proposal.trim().is_empty()
            || !documents.design.trim().is_empty()
            || !documents.tasks.trim().is_empty()
            || !documents.specs.is_empty()
            || !documents.contexts.is_empty();
        if has_internal {
            return Err(
                "Definition documents.files cannot be combined with proposal, design, tasks, Specs or Context declarations"
                    .into(),
            );
        }
        validate_document_file_paths(&documents.files).map_err(|(_, message)| message)?;
        for file in &documents.files {
            let path = file.path.trim();
            if file.content.trim().is_empty() {
                return Err(format!("Definition file content is required: {path}"));
            }
        }
        return Ok(());
    }
    if documents.proposal.trim().is_empty()
        || documents.design.trim().is_empty()
        || documents.tasks.trim().is_empty()
    {
        return Err("Definition proposal, design, and tasks are required".into());
    }
    if documents
        .specs
        .iter()
        .any(|spec| spec.capability.trim().is_empty() || spec.content.trim().is_empty())
    {
        return Err("Definition Spec capability and content are required".into());
    }
    if documents
        .contexts
        .iter()
        .any(|context| context.context.trim().is_empty() || context.content.trim().is_empty())
    {
        return Err("Definition Context declaration and content are required".into());
    }
    Ok(())
}

pub fn valid_document_file_path(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('/')
        && !value.contains('\\')
        && value
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

pub fn validate_document_file_paths(
    files: &[crate::authority::DefinitionFileDocument],
) -> Result<(), (usize, String)> {
    let mut paths = std::collections::BTreeSet::new();
    for (index, file) in files.iter().enumerate() {
        let path = file.path.trim();
        if !valid_document_file_path(path) {
            return Err((index, format!("invalid Definition file path: {path}")));
        }
        if !paths.insert(path) {
            return Err((index, format!("Definition file path is duplicated: {path}")));
        }
    }
    for (index, file) in files.iter().enumerate() {
        let mut remaining = file.path.trim();
        while let Some((parent, _)) = remaining.rsplit_once('/') {
            if paths.contains(parent) {
                return Err((
                    index,
                    format!(
                        "Definition file path uses another submitted file as a directory: {parent}"
                    ),
                ));
            }
            remaining = parent;
        }
    }
    Ok(())
}

pub fn validate_definition_review(review: &DefinitionReviewBundle) -> Result<(), String> {
    validate_definition_review_v1_shape(review)?;
    validate_document_capabilities(&review.documents)?;
    validate_document_contexts(&review.documents)
}

pub fn validate_documents_for_contract(
    documents: &DefinitionDocuments,
    workflow: &crate::openspec::OpenSpecSchema,
) -> Result<(), String> {
    validate_documents_for_mode(
        documents,
        &workflow.binding().schema,
        workflow.materials().mode(),
    )
}

pub fn validate_documents_for_workflow(
    documents: &DefinitionDocuments,
    schema: &str,
    supports_contexts: bool,
) -> Result<(), String> {
    use crate::openspec::ProjectGovernanceMode;
    let mode = if crate::openspec::is_external_schema(schema) {
        ProjectGovernanceMode::External
    } else if supports_contexts {
        ProjectGovernanceMode::Sdable
    } else {
        ProjectGovernanceMode::Pure
    };
    validate_documents_for_mode(documents, schema, mode)
}

fn validate_documents_for_mode(
    documents: &DefinitionDocuments,
    schema: &str,
    mode: crate::openspec::ProjectGovernanceMode,
) -> Result<(), String> {
    use crate::openspec::ProjectGovernanceMode;
    if mode == ProjectGovernanceMode::External {
        if !documents.uses_files() {
            return Err(format!(
                "Workflow {schema} submits documents.files; supply each declared artifact path and its full text"
            ));
        }
        return Ok(());
    }
    if documents.uses_files() {
        return Err(format!(
            "Workflow {schema} accepts proposal, design, tasks and Spec deltas; documents.files is only for external workflows"
        ));
    }
    if mode != ProjectGovernanceMode::Sdable && !documents.contexts.is_empty() {
        return Err(format!(
            "Workflow {schema} does not accept documents.contexts; submit proposal, design, tasks and Spec deltas only"
        ));
    }
    Ok(())
}

pub fn validate_definition_review_for_binding(
    review: &DefinitionReviewBundle,
) -> Result<(), String> {
    validate_definition_review(review)?;
    if let Some(binding) = &review.schema_binding {
        validate_documents_for_workflow(
            &review.documents,
            &binding.schema,
            binding.supports_contexts(),
        )?;
    }
    Ok(())
}

pub(crate) fn validate_definition_documents(documents: &DefinitionDocuments) -> Result<(), String> {
    validate_documents_shape(documents)?;
    validate_document_capabilities(documents)?;
    validate_document_contexts(documents)
}

fn validate_document_capabilities(documents: &DefinitionDocuments) -> Result<(), String> {
    let mut capabilities = std::collections::BTreeSet::new();
    for spec in &documents.specs {
        if !capabilities.insert(spec.capability.trim()) {
            return Err(format!(
                "Definition Spec capability is duplicated: {}",
                spec.capability.trim()
            ));
        }
    }
    Ok(())
}

fn validate_document_contexts(documents: &DefinitionDocuments) -> Result<(), String> {
    let mut contexts = std::collections::BTreeSet::new();
    for context in &documents.contexts {
        let id = context.context.trim();
        if !crate::openspec::valid_context_id(id) {
            return Err(format!("invalid Definition Context id: {id}"));
        }
        if !contexts.insert(id) {
            return Err(format!("Definition Context is duplicated: {id}"));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "definition_review/admission_tests.rs"]
mod admission_tests;

#[cfg(test)]
#[path = "../../../../quality/cases/rust/sdable-core/session/definition_review/tests.rs"]
mod tests;
