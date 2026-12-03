use crate::RegistryState;
use sdable_core::{Project, ProjectId};
use sdable_core::{error::ErrorInput, project_storage::ProjectDataPaths, runtime::RuntimeStore};
use std::{collections::BTreeSet, path::Path};

pub(crate) fn occupied_bundle_ids(state: &RegistryState) -> Result<BTreeSet<String>, ErrorInput> {
    let mut occupied = occupied_component_ids(state)?;
    occupied.remove("tilt");
    Ok(occupied)
}

pub(crate) fn occupied_component_ids(
    state: &RegistryState,
) -> Result<BTreeSet<String>, ErrorInput> {
    let active = state
        .project_data
        .lock()
        .map_err(|_| "Project data lock poisoned")?
        .iter()
        .map(|(id, data)| {
            (
                id.clone(),
                data.paths.resources.join("runtime"),
                data.is_active(),
            )
        })
        .collect::<Vec<_>>();
    let registered = state.registry.lock()?.projects().to_vec();
    collect_occupied(&registered, &active, |id| state.runtime.snapshot(id))
}

fn collect_occupied(
    registered: &[Project],
    active: &[(ProjectId, std::path::PathBuf, bool)],
    snapshot: impl Fn(&ProjectId) -> Result<RuntimeStore, ErrorInput>,
) -> Result<BTreeSet<String>, ErrorInput> {
    let mut roots = BTreeSet::new();
    let mut occupied = BTreeSet::new();
    let active_ids = active
        .iter()
        .map(|(id, _, _)| id.clone())
        .collect::<BTreeSet<_>>();
    for (id, root, admitted) in active {
        roots.insert(root.clone());
        if *admitted {
            occupied.extend(occupied_runtime_bundles(&snapshot(id)?, root)?);
        }
    }
    for project in registered {
        if !active_ids.contains(&project.id) {
            roots.insert(
                ProjectDataPaths::for_project(project)
                    .map_err(ErrorInput::source)?
                    .resources
                    .join("runtime"),
            );
        }
    }
    for root in roots {
        occupied.extend(crate::service_bundle::occupied_bundle_ids(&root)?);
        occupied.extend(crate::workspace_tilt::occupied_component_ids(&root)?);
    }
    Ok(occupied)
}

fn occupied_runtime_bundles(
    runtime: &RuntimeStore,
    root: &Path,
) -> Result<BTreeSet<String>, ErrorInput> {
    let mut occupied = BTreeSet::new();
    let pending_attempts = crate::control_plane::exit::pending_preview_bindings(runtime, root)
        .into_iter()
        .map(|binding| binding.attempt_id)
        .collect::<BTreeSet<_>>();
    for attempt in pending_attempts {
        let basis = runtime.runtime_basis(&attempt).ok_or_else(|| {
            ErrorInput::from("Unsettled Preview Attempt has no frozen runtime basis")
        })?;
        occupied.extend(
            basis
                .effective_services
                .iter()
                .map(|service| service.bundle.id.clone()),
        );
    }
    for project in runtime.project_ids() {
        if let Some(run) = runtime.startup_test_run(&project) {
            if !run.cleanup_complete {
                occupied.extend(run.nodes.iter().map(|node| node.service.bundle.id.clone()));
            }
        }
    }
    Ok(occupied)
}

#[cfg(test)]
mod tests;
