use super::*;
use crate::commands::predecessor_sync::{BaselineInputs, read_baseline_members};
use crate::git::GitSession;
use sdable_core::error::OperationRejection;
use sdable_core::initiative_plan::{
    BaselineGraph, CANVAS_CHECK_PREFIX, InitiativeCheckMemberResult, InitiativeCheckRecord,
    InitiativeCheckResult, InitiativeMember, InitiativeMemberRef, InitiativePlanAncestors,
    InitiativePlanMember, InitiativePlanRepository,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct CheckEnvironment<'a> {
    pub git: &'a GitSession,
    pub source: &'a Path,
    pub database: &'a Path,
    pub project: &'a ProjectId,
    pub resources: &'a Path,
    pub node: Option<&'a Path>,
}

fn hash(value: &serde_json::Value) -> Result<String, ErrorInput> {
    let bytes = serde_json::to_vec(value).map_err(ErrorInput::from)?;
    Ok(format!("sha256:{:x}", Sha256::digest(bytes)))
}

/// The graph that actually takes part in this check and confirmation. Skipped members leave the
/// graph together with their edges, so an abandoned pending Plan cannot block the remaining
/// members.
pub(super) fn effective_members(
    members: &[InitiativePlanMember],
    skip: &BTreeSet<String>,
) -> Result<Vec<InitiativePlanMember>, ErrorInput> {
    let known = members
        .iter()
        .map(|member| member.member.key().to_owned())
        .collect::<BTreeSet<_>>();
    for key in skip {
        if !known.contains(key) {
            return Err(agents::tool_rejection_data(
                format!("A skipped member is not in the candidate version: {key}"),
                serde_json::json!({
                    "reason": "initiative-member-unknown",
                    "member": key,
                    "issues": [{"path": "skipped", "message": "Unknown candidate member"}],
                }),
            ));
        }
    }
    Ok(members
        .iter()
        .filter(|member| !skip.contains(member.member.key()))
        .map(|member| InitiativePlanMember {
            member: member.member.clone(),
            depends_on: member
                .depends_on
                .iter()
                .filter(|dependency| !skip.contains(*dependency))
                .cloned()
                .collect(),
        })
        .collect())
}

fn member_basis(
    graph: &BaselineGraph,
    key: &str,
    target_commit: &str,
    destination_ref: &str,
    workflow: &str,
    submitted: Option<&str>,
) -> Result<Option<String>, ErrorInput> {
    let Some(member) = graph.member(key) else {
        return Ok(None);
    };
    let mut ancestors = graph.ancestors(key).into_iter().collect::<Vec<_>>();
    ancestors.sort();
    let ancestor_refs = ancestors
        .iter()
        .filter_map(|ancestor| graph.member(ancestor))
        .collect::<Vec<_>>();
    hash(&serde_json::json!({
        "member": member,
        "ancestors": ancestor_refs,
        "targetCommit": target_commit,
        "destinationRef": destination_ref,
        "workflow": workflow,
        "submitted": submitted,
    }))
    .map(Some)
}

fn conflict_branches(data: &serde_json::Value) -> BTreeSet<String> {
    data.get("conflicts")
        .and_then(|value| value.as_array())
        .into_iter()
        .flatten()
        .filter_map(|conflict| conflict.get("branches").and_then(|value| value.as_array()))
        .flatten()
        .filter_map(|branch| serde_json::from_value::<InitiativeMemberRef>(branch.clone()).ok())
        .map(|member| member.key().to_owned())
        .collect()
}

fn rejected_member(data: &serde_json::Value) -> Option<String> {
    data.get("member")
        .and_then(|value| serde_json::from_value::<InitiativeMemberRef>(value.clone()).ok())
        .map(|member| member.key().to_owned())
}

pub(super) fn require_passed(check: &InitiativeCheckResult) -> Result<(), ErrorInput> {
    if check.status == "passed" {
        return Ok(());
    }
    Err(agents::tool_rejection_data(
        "The initiative graph has not passed its final check",
        serde_json::json!({
            "reason": "initiative-check-conflict",
            "check": check,
            "issues": [{
                "path": "members",
                "message": "Resolve the reported member or Requirement conflict first",
            }],
        }),
    ))
}

pub(super) fn evaluate_with(
    environment: &CheckEnvironment<'_>,
    initiative_id: &str,
    version_id: Option<&str>,
    skip: &[String],
) -> Result<InitiativeCheckResult, ErrorInput> {
    let repository = InitiativePlanRepository::open(environment.database, environment.project)
        .map_err(ErrorInput::source)?;
    let draft = repository
        .read_draft(initiative_id, version_id)
        .map_err(ErrorInput::source)?;
    let version = draft.current.ok_or_else(|| {
        agents::tool_rejection_data(
            "The initiative draft has no candidate version to check",
            serde_json::json!({
                "reason": "initiative-version-missing",
                "issues": [{"path": "initiativeId", "message": "No candidate version"}],
            }),
        )
    })?;
    let skip = skip.iter().cloned().collect::<BTreeSet<_>>();
    let members = effective_members(&version.members, &skip)?;
    let submitted = repository
        .member_bases(&version.version_id)
        .map_err(ErrorInput::source)?;
    evaluate_graph(
        environment,
        &repository,
        InitiativePlanAncestors {
            initiative_id: initiative_id.to_owned(),
            version_id: version.version_id,
            destination_ref: draft.destination_ref,
            base_commit: draft.base_commit,
            direct_predecessors: Vec::new(),
            members,
        },
        &submitted,
        CheckSelection::Plan(skip),
    )?
    .ok_or_else(|| ErrorInput::from("The initiative check did not produce a result"))
}

enum CheckSelection {
    Plan(BTreeSet<String>),
    Canvas { read_only: bool },
}

fn evaluate_graph(
    environment: &CheckEnvironment<'_>,
    repository: &InitiativePlanRepository,
    mut input: InitiativePlanAncestors,
    submitted: &BTreeMap<String, String>,
    selection: CheckSelection,
) -> Result<Option<InitiativeCheckResult>, ErrorInput> {
    let initiative_id = input.initiative_id.clone();
    let version_id = input.version_id.clone();
    let graph = BaselineGraph::new(&input.members);
    let all_keys = input
        .members
        .iter()
        .map(|member| member.member.key().to_owned())
        .collect::<Vec<_>>();
    input.direct_predecessors = graph.maximal(&all_keys);
    let workflow = sdable_core::openspec::governance_selection(environment.source)
        .map_err(ErrorInput::source)?
        .schema;
    let fingerprint = match &selection {
        CheckSelection::Plan(skipped) => hash(&serde_json::json!({
            "initiative": initiative_id,
            "versionId": version_id,
            "targetCommit": input.base_commit,
            "destinationRef": input.destination_ref,
            "workflow": workflow,
            "members": input.members,
            "sinks": input.direct_predecessors,
            "skipped": skipped,
            "submitted": submitted,
        }))?,
        CheckSelection::Canvas { .. } => {
            let digest = hash(&serde_json::json!({ "graph": input, "workflow": workflow }))?;
            format!("{CANVAS_CHECK_PREFIX}{digest}")
        }
    };
    let existing = repository
        .find_check(&initiative_id, &fingerprint)
        .map_err(ErrorInput::source)?;
    if existing.is_some() || matches!(selection, CheckSelection::Canvas { read_only: true }) {
        return Ok(existing);
    }
    let mut bases = BTreeMap::new();
    for key in &all_keys {
        if let Some(basis) = member_basis(
            &graph,
            key,
            &input.base_commit,
            &input.destination_ref,
            &workflow,
            submitted.get(key).map(String::as_str),
        )? {
            bases.insert(key.clone(), basis);
        }
    }
    let outcome = read_baseline_members(
        &BaselineInputs {
            git: environment.git,
            source: environment.source,
            database: environment.database,
            project: environment.project,
            resources: environment.resources,
            node: environment.node,
        },
        input.clone(),
    );
    let (status, conflict_keys, diagnostics, executed) = match outcome {
        Ok(_) => ("passed", BTreeSet::new(), Vec::new(), true),
        Err(error) => {
            let rejection = error.find_source::<OperationRejection>();
            let data = rejection
                .and_then(|rejection| rejection.data.clone())
                .unwrap_or_else(|| {
                    serde_json::json!({
                        "reason": "initiative-check-failed",
                        "message": format!("{error:?}"),
                    })
                });
            let reason = data
                .get("reason")
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            let (conflict_keys, executed) = if reason == "initiative-predecessor-spec-conflict" {
                (conflict_branches(&data), true)
            } else if let Some(member) = rejected_member(&data) {
                (BTreeSet::from([member]), false)
            } else {
                (BTreeSet::new(), false)
            };
            ("conflict", conflict_keys, vec![data], executed)
        }
    };
    let mut results = Vec::with_capacity(all_keys.len());
    for key in &all_keys {
        let basis = bases
            .get(key)
            .cloned()
            .unwrap_or_else(|| format!("missing:{key}"));
        let member_status = if conflict_keys.contains(key) {
            "conflict"
        } else if executed {
            "passed"
        } else {
            "notExecuted"
        };
        // A member implicated by this composition must report that outcome even when the same
        // basis once passed; the overall conflict cannot be contradicted by a stale reuse.
        let stored = if member_status == "conflict" {
            None
        } else {
            repository
                .matching_member_basis(&initiative_id, &basis)
                .map_err(ErrorInput::source)?
        };
        if let Some(stored) = stored {
            results.push(InitiativeCheckMemberResult {
                member_key: key.clone(),
                basis_fingerprint: basis,
                status: stored.status,
                reused: true,
                diagnostics: stored.diagnostics,
            });
            continue;
        }
        results.push(InitiativeCheckMemberResult {
            member_key: key.clone(),
            basis_fingerprint: basis,
            status: member_status.to_owned(),
            reused: false,
            diagnostics: if member_status == "passed" {
                Vec::new()
            } else {
                diagnostics.clone()
            },
        });
    }
    repository
        .record_check(InitiativeCheckRecord {
            initiative_id: &initiative_id,
            version_id: &version_id,
            target_commit: &input.base_commit,
            destination_ref: &input.destination_ref,
            workflow: &workflow,
            fingerprint: &fingerprint,
            status,
            members: &results,
            diagnostics: &diagnostics,
        })
        .map(Some)
        .map_err(ErrorInput::source)
}

fn run(
    state: &RegistryState,
    project: &ProjectId,
    initiative_id: &str,
    version_id: Option<&str>,
    skip: &[String],
) -> Result<InitiativeCheckResult, ErrorInput> {
    let database = super::super::definition_instructions::project_database_path(state, project)?;
    let source = super::super::workspace_resolution::registered_project_source(state, project)?;
    let node = super::super::workspace_resolution::selected_node_command(state)?;
    let resources = state.resource_dir.clone();
    state.git.execute_sync(|git| {
        evaluate_with(
            &CheckEnvironment {
                git,
                source: &source,
                database: &database,
                project,
                resources: &resources,
                node: node.as_deref(),
            },
            initiative_id,
            version_id,
            skip,
        )
    })
}

pub(super) fn candidate(
    state: &RegistryState,
    project: &ProjectId,
    initiative_id: &str,
    members: &[InitiativeMember],
    read_only: bool,
) -> Result<Option<InitiativeCheckResult>, ErrorInput> {
    let database = super::super::definition_instructions::project_database_path(state, project)?;
    let source = super::super::workspace_resolution::registered_project_source(state, project)?;
    let node = super::super::workspace_resolution::selected_node_command(state)?;
    state.git.execute_sync(|git| {
        candidate_with(
            &CheckEnvironment {
                git,
                source: &source,
                database: &database,
                project,
                resources: &state.resource_dir,
                node: node.as_deref(),
            },
            initiative_id,
            members,
            read_only,
        )
    })
}

pub(super) fn candidate_with(
    environment: &CheckEnvironment<'_>,
    initiative_id: &str,
    members: &[InitiativeMember],
    read_only: bool,
) -> Result<Option<InitiativeCheckResult>, ErrorInput> {
    let repository = InitiativePlanRepository::open(environment.database, environment.project)
        .map_err(ErrorInput::source)?;
    let (origin, members) = repository
        .resolve_check_candidate(initiative_id, members)
        .map_err(ErrorInput::source)?;
    let draft = repository
        .read_draft(&origin.initiative_plan_id, Some(&origin.version_id))
        .map_err(ErrorInput::source)?;
    let (destination_ref, base_commit) = super::resolve_base(
        environment.git,
        environment.source,
        Some(draft.destination_ref),
    )?;
    evaluate_graph(
        environment,
        &repository,
        InitiativePlanAncestors {
            initiative_id: origin.initiative_plan_id,
            version_id: origin.version_id,
            destination_ref,
            base_commit,
            direct_predecessors: Vec::new(),
            members,
        },
        &BTreeMap::new(),
        CheckSelection::Canvas { read_only },
    )
}

pub(super) fn evaluate(
    state: &RegistryState,
    project: &ProjectId,
    initiative_id: &str,
    version_id: Option<&str>,
) -> Result<serde_json::Value, ErrorInput> {
    let check = run(state, project, initiative_id, version_id, &[])?;
    serde_json::to_value(check).map_err(ErrorInput::from)
}

pub(super) fn evaluate_for_confirmation(
    state: &RegistryState,
    project: &ProjectId,
    initiative_id: &str,
    version_id: &str,
    skip: &[String],
) -> Result<InitiativeCheckResult, ErrorInput> {
    run(state, project, initiative_id, Some(version_id), skip)
}

pub(super) fn read(
    state: &RegistryState,
    project: &ProjectId,
    initiative_id: &str,
    check_id: Option<&str>,
) -> Result<serde_json::Value, ErrorInput> {
    let repository = super::repository(state, project)?;
    let check: Option<InitiativeCheckResult> = match check_id {
        Some(check_id) => Some(
            repository
                .read_check(check_id)
                .map_err(ErrorInput::source)?,
        ),
        None => repository
            .latest_check(initiative_id)
            .map_err(ErrorInput::source)?,
    };
    serde_json::to_value(check).map_err(ErrorInput::from)
}
