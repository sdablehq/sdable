use super::definition_materials::temporary::MaterialContext;
use super::definition_materials::{DirectSteps, validate_with_steps};
use super::trial_archive::{archive_and_read_back, has_material_delta, spec_capabilities};
use crate::git::GitSession;
use sdable_core::ProjectId;
use sdable_core::authority::DefinitionDocuments;
use sdable_core::command_execution::CommandExecutor;
use sdable_core::error::{ErrorInput, OperationRejection};
use sdable_core::initiative_plan::{
    BaselineGraph, BaselineSnapshot, BaselineSpec, InitiativeBaselineConflict,
    InitiativeBaselineContext, InitiativeBaselineMember, InitiativeBaselineSpec,
    InitiativeMemberBasis, InitiativeMemberMaterial, InitiativeMemberRef, InitiativePlanAncestors,
    InitiativePlanBaseline, InitiativePlanRepository, baseline_fingerprint, merge_snapshots,
};
use sdable_core::openspec::OpenSpecCatalog;
use sdable_core::session::DefinitionReviewBundle;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) struct BaselineInputs<'a> {
    pub git: &'a GitSession,
    pub source: &'a Path,
    pub database: &'a Path,
    pub project: &'a ProjectId,
    pub resources: &'a Path,
    pub node: Option<&'a Path>,
}

struct MemberDeclaration {
    contexts: BTreeSet<String>,
    capabilities: BTreeSet<String>,
}

struct AncestorInputs {
    ancestors: InitiativePlanAncestors,
    graph: BaselineGraph,
    materials: BTreeMap<String, Option<InitiativeMemberMaterial>>,
    declarations: BTreeMap<String, MemberDeclaration>,
}

fn load_ancestor_materials(
    inputs: &BaselineInputs<'_>,
    ancestors: InitiativePlanAncestors,
) -> Result<AncestorInputs, ErrorInput> {
    let repository = InitiativePlanRepository::open(inputs.database, inputs.project)
        .map_err(ErrorInput::source)?;
    let graph = BaselineGraph::new(&ancestors.members);
    let mut materials = BTreeMap::new();
    let mut declarations = BTreeMap::new();
    for member in &ancestors.members {
        let key = member.member.key().to_owned();
        let material = repository
            .read_member_material(&member.member)
            .map_err(ErrorInput::source)?;
        if let Some(material) = &material {
            declarations.insert(
                key.clone(),
                MemberDeclaration {
                    contexts: material
                        .documents
                        .contexts
                        .iter()
                        .map(|context| context.context.trim().to_owned())
                        .filter(|context| !context.is_empty())
                        .collect(),
                    capabilities: declared_capabilities(&material.documents),
                },
            );
        }
        materials.insert(key, material);
    }
    Ok(AncestorInputs {
        ancestors,
        graph,
        materials,
        declarations,
    })
}

fn load_ancestor_inputs(
    inputs: &BaselineInputs<'_>,
    initiative_id: &str,
    direct_predecessors: &[String],
) -> Result<AncestorInputs, ErrorInput> {
    let repository = InitiativePlanRepository::open(inputs.database, inputs.project)
        .map_err(ErrorInput::source)?;
    let ancestors = repository
        .read_predecessors(initiative_id, direct_predecessors)
        .map_err(ErrorInput::source)?;
    load_ancestor_materials(inputs, ancestors)
}

fn run_baseline(
    inputs: &BaselineInputs<'_>,
    ancestor_inputs: AncestorInputs,
    direct_predecessors: &[String],
) -> Result<InitiativePlanBaseline, ErrorInput> {
    let AncestorInputs {
        ancestors,
        graph,
        materials,
        declarations,
    } = ancestor_inputs;
    let request = uuid::Uuid::new_v4().to_string();
    let owner = format!("initiative-baseline:{}:{request}", ancestors.initiative_id);
    let context = MaterialContext {
        on_started: None,
        project_id: inputs.project,
        change_id: None,
        database_path: inputs.database,
        owner: &owner,
        request_id: &request,
    };
    super::definition_materials::temporary::with_material(
        inputs.git,
        inputs.source,
        &context,
        &ancestors.base_commit,
        &ancestors.destination_ref,
        |_git, workspace, executor| {
            let mut builder = BaselineBuilder::new(
                &graph,
                &materials,
                workspace,
                executor,
                inputs.resources,
                inputs.node,
            )?;
            let snapshot = builder.common_baseline(direct_predecessors)?;
            builder.finish(
                &ancestors,
                &ancestors.initiative_id,
                direct_predecessors,
                &declarations,
                &snapshot,
            )
        },
    )
}

pub(crate) fn read_baseline(
    inputs: &BaselineInputs<'_>,
    initiative_id: &str,
    direct_predecessors: &[String],
) -> Result<serde_json::Value, ErrorInput> {
    let ancestor_inputs = load_ancestor_inputs(inputs, initiative_id, direct_predecessors)?;
    let baseline = run_baseline(inputs, ancestor_inputs, direct_predecessors)?;
    serde_json::to_value(baseline).map_err(ErrorInput::from)
}

/// Composes exactly the supplied effective member graph. Host checks use this to keep the
/// requested candidate version and the skipped-member filter in one authoritative graph.
pub(crate) fn read_baseline_members(
    inputs: &BaselineInputs<'_>,
    ancestors: InitiativePlanAncestors,
) -> Result<serde_json::Value, ErrorInput> {
    let direct_predecessors = ancestors.direct_predecessors.clone();
    let ancestor_inputs = load_ancestor_materials(inputs, ancestors)?;
    let baseline = run_baseline(inputs, ancestor_inputs, &direct_predecessors)?;
    serde_json::to_value(baseline).map_err(ErrorInput::from)
}

/// Applies the exact predecessor baseline into an existing isolated workspace and returns the
/// basis recorded with the member submission.
pub(crate) fn compose_member_baseline(
    inputs: &BaselineInputs<'_>,
    ancestors: InitiativePlanAncestors,
    workspace: &Path,
    executor: &dyn CommandExecutor,
) -> Result<InitiativeMemberBasis, ErrorInput> {
    let AncestorInputs {
        ancestors,
        graph,
        materials,
        declarations,
    } = load_ancestor_materials(inputs, ancestors)?;
    let direct_predecessors = &ancestors.direct_predecessors;
    let mut builder = BaselineBuilder::new(
        &graph,
        &materials,
        workspace,
        executor,
        inputs.resources,
        inputs.node,
    )?;
    let snapshot = builder.common_baseline(direct_predecessors)?;
    let baseline = builder.finish(
        &ancestors,
        &ancestors.initiative_id,
        direct_predecessors,
        &declarations,
        &snapshot,
    )?;
    write_snapshot(workspace, &snapshot)?;
    Ok(InitiativeMemberBasis {
        initiative_id: baseline.initiative_id,
        version_id: baseline.version_id,
        destination_ref: baseline.destination_ref,
        base_commit: baseline.base_commit,
        direct_predecessors: baseline.direct_predecessors,
        fingerprint: baseline.fingerprint,
    })
}

fn declared_capabilities(documents: &DefinitionDocuments) -> BTreeSet<String> {
    let mut capabilities = documents
        .specs
        .iter()
        .map(|spec| spec.capability.trim().to_owned())
        .filter(|capability| !capability.is_empty())
        .collect::<BTreeSet<_>>();
    capabilities.extend(
        documents
            .file_spec_documents()
            .into_iter()
            .map(|spec| spec.capability),
    );
    capabilities
}

struct BaselineBuilder<'a> {
    graph: &'a BaselineGraph,
    materials: &'a BTreeMap<String, Option<InitiativeMemberMaterial>>,
    workspace: &'a Path,
    executor: &'a dyn CommandExecutor,
    resources: &'a Path,
    node: Option<&'a Path>,
    base: BaselineSnapshot,
    memo: BTreeMap<String, BaselineSnapshot>,
    applied: BTreeMap<String, bool>,
}

impl<'a> BaselineBuilder<'a> {
    fn new(
        graph: &'a BaselineGraph,
        materials: &'a BTreeMap<String, Option<InitiativeMemberMaterial>>,
        workspace: &'a Path,
        executor: &'a dyn CommandExecutor,
        resources: &'a Path,
        node: Option<&'a Path>,
    ) -> Result<Self, ErrorInput> {
        Ok(Self {
            graph,
            materials,
            workspace,
            executor,
            resources,
            node,
            base: read_snapshot(workspace)?,
            memo: BTreeMap::new(),
            applied: BTreeMap::new(),
        })
    }

    fn member_ref(&self, key: &str) -> Result<InitiativeMemberRef, ErrorInput> {
        self.graph
            .member(key)
            .map(|member| member.member.clone())
            .ok_or_else(|| {
                ErrorInput::message(format!(
                    "Initiative member is missing from the current candidate version: {key}"
                ))
            })
    }

    fn common_baseline(&mut self, dependencies: &[String]) -> Result<BaselineSnapshot, ErrorInput> {
        self.merge_branches(dependencies)
    }

    fn merge_branches(&mut self, keys: &[String]) -> Result<BaselineSnapshot, ErrorInput> {
        let keys = self.graph.maximal(keys);
        match keys.as_slice() {
            [] => Ok(self.base.clone()),
            [only] => self.baseline_of(only),
            _ => {
                let common = self.graph.common_ancestors(&keys);
                let base = self.merge_branches(&common)?;
                let mut current = self.baseline_of(&keys[0])?;
                let mut branches = vec![self.member_ref(&keys[0])?];
                for key in &keys[1..] {
                    let right = self.baseline_of(key)?;
                    let right_branch = self.member_ref(key)?;
                    current = merge_snapshots(
                        &base,
                        &current,
                        &right,
                        &branches,
                        std::slice::from_ref(&right_branch),
                    )
                    .map_err(conflict_error)?;
                    branches.push(right_branch);
                }
                Ok(current)
            }
        }
    }

    fn baseline_of(&mut self, key: &str) -> Result<BaselineSnapshot, ErrorInput> {
        if let Some(snapshot) = self.memo.get(key) {
            return Ok(snapshot.clone());
        }
        let member =
            self.graph.member(key).cloned().ok_or_else(|| {
                ErrorInput::message(format!("Initiative member is missing: {key}"))
            })?;
        let common = self.common_baseline(&member.depends_on)?;
        write_snapshot(self.workspace, &common)?;
        let material = self
            .materials
            .get(key)
            .and_then(|material| material.clone());
        let applied = match &material {
            Some(material) if has_material_delta(&material.documents) => {
                self.apply_member(key, &member.member, material)?;
                true
            }
            _ => false,
        };
        let snapshot = read_snapshot(self.workspace)?;
        self.memo.insert(key.to_owned(), snapshot.clone());
        self.applied.insert(key.to_owned(), applied);
        Ok(snapshot)
    }

    fn apply_member(
        &self,
        key: &str,
        member: &InitiativeMemberRef,
        material: &InitiativeMemberMaterial,
    ) -> Result<(), ErrorInput> {
        let review = DefinitionReviewBundle {
            version: 1,
            locale: "en-US".to_owned(),
            title: Some(material.title.clone()),
            destination_ref: None,
            description: material.description.clone(),
            documents: material.documents.clone(),
            schema_binding: material.schema_binding.clone(),
        };
        if let Some(binding) = &review.schema_binding {
            let resolution = sdable_core::openspec::resolve_schema(
                self.executor,
                self.workspace,
                self.resources,
                self.node,
                &binding.schema,
            )
            .map_err(|error| apply_error(member, "workflow", error.into_definition_error()))?;
            if !binding.matches(&resolution) {
                return Err(crate::agents::tool_rejection_data(
                    "The Plan workflow basis differs from the fixed material",
                    serde_json::json!({
                        "reason": "initiative-predecessor-workflow-mismatch",
                        "stage": "workflow",
                        "member": member,
                        "schema": binding.schema,
                        "materialIdentity": binding.identity,
                        "resolvedIdentity": resolution.identity(),
                    }),
                ));
            }
        }
        let name = predecessor_change_name(key);
        validate_with_steps(
            self.executor,
            self.workspace,
            self.resources,
            self.node,
            &name,
            &material.title,
            &review,
            &DirectSteps,
            None,
        )
        .map_err(|error| apply_error(member, "validate", error))?;
        let capabilities = spec_capabilities(&material.documents);
        archive_and_read_back(
            self.executor,
            self.workspace,
            self.resources,
            self.node,
            &name,
            &capabilities,
            &material.documents.contexts,
        )
        .map_err(|error| apply_error(member, "archive", error))?;
        Ok(())
    }

    fn finish(
        &self,
        ancestors: &InitiativePlanAncestors,
        initiative_id: &str,
        direct_predecessors: &[String],
        declarations: &BTreeMap<String, MemberDeclaration>,
        snapshot: &BaselineSnapshot,
    ) -> Result<InitiativePlanBaseline, ErrorInput> {
        let mut contexts_used = BTreeSet::new();
        let mut capabilities_used = BTreeSet::new();
        let mut members = Vec::new();
        for member in &ancestors.members {
            let key = member.member.key().to_owned();
            let applied = self.applied.get(&key).copied().unwrap_or(false);
            let (declared_contexts, declared_capabilities) = declarations
                .get(&key)
                .map(|declaration| {
                    (
                        declaration.contexts.iter().cloned().collect::<Vec<_>>(),
                        declaration.capabilities.iter().cloned().collect::<Vec<_>>(),
                    )
                })
                .unwrap_or_default();
            if applied {
                for context in &declared_contexts {
                    if !snapshot.contexts.contains_key(context) {
                        return Err(incomplete_error(&member.member, "context", context));
                    }
                    contexts_used.insert(context.clone());
                }
                for capability in &declared_capabilities {
                    let present = snapshot
                        .specs
                        .get(capability)
                        .is_some_and(|spec| !spec.raw.trim().is_empty());
                    if !present {
                        return Err(incomplete_error(&member.member, "capability", capability));
                    }
                    capabilities_used.insert(capability.clone());
                }
            }
            members.push(InitiativeBaselineMember {
                member: member.member.clone(),
                applied,
                contexts: declared_contexts,
                capabilities: declared_capabilities,
            });
        }
        let contexts = contexts_used
            .into_iter()
            .map(|context| InitiativeBaselineContext {
                content: snapshot.contexts.get(&context).cloned().unwrap_or_default(),
                context,
            })
            .collect::<Vec<_>>();
        let specs = capabilities_used
            .into_iter()
            .map(|capability| InitiativeBaselineSpec {
                content: snapshot
                    .specs
                    .get(&capability)
                    .map(|spec| spec.raw.clone())
                    .unwrap_or_default(),
                capability,
            })
            .collect::<Vec<_>>();
        let fingerprint = baseline_fingerprint(&contexts, &specs).map_err(ErrorInput::source)?;
        Ok(InitiativePlanBaseline {
            initiative_id: initiative_id.to_owned(),
            version_id: ancestors.version_id.clone(),
            destination_ref: ancestors.destination_ref.clone(),
            base_commit: ancestors.base_commit.clone(),
            direct_predecessors: direct_predecessors.to_vec(),
            members,
            contexts,
            specs,
            fingerprint,
        })
    }
}

fn predecessor_change_name(key: &str) -> String {
    let mut name = format!("predecessor-{:x}", Sha256::digest(key.as_bytes()));
    name.truncate("predecessor-".len() + 16);
    name
}

fn read_snapshot(workspace: &Path) -> Result<BaselineSnapshot, ErrorInput> {
    let catalog = OpenSpecCatalog::read_baseline(workspace).map_err(ErrorInput::source)?;
    let mut specs = BTreeMap::new();
    for document in catalog.specs {
        let capability = document.capability_id().to_owned();
        let spec = BaselineSpec::parse(document.raw_source).map_err(|message| {
            crate::agents::tool_rejection_data(
                message,
                serde_json::json!({
                    "reason": "initiative-baseline-spec-invalid",
                    "capability": capability,
                }),
            )
        })?;
        specs.insert(capability, spec);
    }
    Ok(BaselineSnapshot {
        contexts: read_context_paths(workspace)?
            .into_iter()
            .map(|(id, path)| {
                std::fs::read_to_string(path)
                    .map(|content| (id, content))
                    .map_err(ErrorInput::from)
            })
            .collect::<Result<_, _>>()?,
        specs,
    })
}

fn read_context_paths(workspace: &Path) -> Result<Vec<(String, PathBuf)>, ErrorInput> {
    let root = workspace.join("openspec/specs");
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut contexts = Vec::new();
    for entry in entries {
        let entry = entry.map_err(ErrorInput::from)?;
        if !entry.file_type().map_err(ErrorInput::from)?.is_dir() {
            continue;
        }
        let path = entry.path().join("context.yaml");
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {
                contexts.push((entry.file_name().to_string_lossy().to_string(), path));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(contexts)
}

fn write_snapshot(workspace: &Path, snapshot: &BaselineSnapshot) -> Result<(), ErrorInput> {
    let root = workspace.join("openspec/specs");
    let locations = OpenSpecCatalog::locations(workspace).map_err(ErrorInput::source)?;
    for document in locations {
        if snapshot.specs.contains_key(document.capability_id()) {
            continue;
        }
        std::fs::remove_file(&document.path).map_err(ErrorInput::from)?;
        remove_empty_parents(&document.path, &root)?;
    }
    for (capability, spec) in &snapshot.specs {
        let path = root.join(capability).join("spec.md");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(ErrorInput::from)?;
        }
        std::fs::write(path, &spec.raw).map_err(ErrorInput::from)?;
    }
    for (id, path) in read_context_paths(workspace)? {
        if snapshot.contexts.contains_key(&id) {
            continue;
        }
        std::fs::remove_file(&path).map_err(ErrorInput::from)?;
        remove_empty_parents(&path, &root)?;
    }
    for (id, content) in &snapshot.contexts {
        let path = root.join(id).join("context.yaml");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(ErrorInput::from)?;
        }
        std::fs::write(path, content).map_err(ErrorInput::from)?;
    }
    Ok(())
}

fn remove_empty_parents(path: &Path, root: &Path) -> Result<(), ErrorInput> {
    let mut current = path.parent();
    while let Some(directory) = current {
        if directory == root || !directory.starts_with(root) {
            break;
        }
        let empty = std::fs::read_dir(directory)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(false);
        if !empty {
            break;
        }
        std::fs::remove_dir(directory).map_err(ErrorInput::from)?;
        current = directory.parent();
    }
    Ok(())
}

fn conflict_error(conflicts: Vec<InitiativeBaselineConflict>) -> ErrorInput {
    let target = conflicts
        .first()
        .map(|conflict| conflict.target.clone())
        .unwrap_or_default();
    crate::agents::tool_rejection_data(
        format!("Predecessor Specs cannot be composed at {target}"),
        serde_json::json!({
            "reason": "initiative-predecessor-spec-conflict",
            "conflicts": conflicts,
        }),
    )
}

fn apply_error(member: &InitiativeMemberRef, stage: &str, error: ErrorInput) -> ErrorInput {
    ErrorInput::source(OperationRejection {
        message: format!("Predecessor material could not be applied at {stage}"),
        data: Some(serde_json::json!({
            "reason": "initiative-predecessor-apply-failed",
            "stage": stage,
            "member": member,
        })),
        source: Some(error.into_error()),
    })
}

fn incomplete_error(member: &InitiativeMemberRef, kind: &str, target: &str) -> ErrorInput {
    crate::agents::tool_rejection_data(
        format!("Predecessor material is missing from the composed baseline: {target}"),
        serde_json::json!({
            "reason": "initiative-baseline-incomplete",
            "targetKind": kind,
            "target": target,
            "member": member,
        }),
    )
}

#[cfg(test)]
mod tests;
