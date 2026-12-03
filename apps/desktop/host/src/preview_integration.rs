mod failure;
use failure::IntegrationFailure as Failure;
use sdable_core::error::ScopedError;

use sdable_core::{action::commit::ProjectFileChange, preview_integration::*};
use std::{
    collections::BTreeSet,
    path::{Component, Path},
    time::Duration,
};

pub(crate) async fn inspect(
    registry: &crate::preview_bundle::PreviewBundleRegistry,
    service: &sdable_core::runtime::ProjectServiceDefinition,
    node: &Path,
    root: &Path,
) -> Result<(PreviewIntegrationPlan, Vec<ProjectFileChange>), ScopedError> {
    let root = root
        .canonicalize()
        .map_err(|e| Failure::Workspace.source(e))?;
    registry
        .service_entry(&service.bundle)
        .map_err(|e| Failure::PlannerUnavailable.source(e))?;
    let result=crate::service_bundle::call(registry,node,&service.bundle,serde_json::json!({
        "protocolVersion":1,"action":"integration","workspace":root,"configuration":service.configuration.configuration
    }),Duration::from_secs(30)).await.map_err(|e|Failure::PlannerFailed.source(e))?;
    let request = PreviewIntegrationRequest {
        protocol_version: PREVIEW_INTEGRATION_PROTOCOL_VERSION,
        project_root: root,
        working_directory: result["workingDirectory"]
            .as_str()
            .ok_or_else(|| Failure::Protocol.message("Integration scope missing"))?
            .into(),
    };
    let response: PreviewIntegrationResponse = serde_json::from_value(result["response"].clone())
        .map_err(|e| Failure::Protocol.source(e))?;
    let changes = validate(&request, &response)?;
    Ok((response.plan, changes))
}

fn validate(
    request: &PreviewIntegrationRequest,
    response: &PreviewIntegrationResponse,
) -> Result<Vec<ProjectFileChange>, ScopedError> {
    if response.protocol_version != PREVIEW_INTEGRATION_PROTOCOL_VERSION {
        return Err(Failure::Protocol.message("unsupported Preview integration response"));
    }
    let root = request
        .project_root
        .canonicalize()
        .map_err(|e| Failure::Workspace.source(e))?;
    let scope = root
        .join(&request.working_directory)
        .canonicalize()
        .map_err(|e| Failure::Workspace.source(e))?;
    if !scope.starts_with(&root) {
        return Err(Failure::UnsafePath.message("Integration scope escapes managed project"));
    }
    if response.plan.status != "ready" && response.plan.status != "changesRequired" {
        return Err(Failure::Protocol.message("Unsupported integration plan status"));
    }
    if (response.plan.status == "ready") != response.mutations.is_empty() {
        return Err(Failure::Protocol.message("Integration plan does not match its mutations"));
    }
    if response.plan.revision.is_empty()
        || response.plan.changes.len() != response.mutations.len()
        || response.mutations.iter().any(|mutation| {
            !response.plan.changes.iter().any(|change| {
                change.path == mutation.path
                    && change.operation
                        == if mutation.before.is_some() {
                            "modify"
                        } else {
                            "create"
                        }
            })
        })
    {
        return Err(
            Failure::Protocol.message("Integration review does not describe all proposed writes")
        );
    }
    let mut paths = BTreeSet::new();
    response
        .mutations
        .iter()
        .map(|mutation| {
            let relative = Path::new(&mutation.path);
            if relative.as_os_str().is_empty()
                || relative
                    .components()
                    .any(|part| !matches!(part, Component::Normal(_)))
                || !paths.insert(relative.to_path_buf())
            {
                return Err(Failure::UnsafePath.message("Invalid or duplicate integration path"));
            }
            let path = root.join(relative);
            if std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_symlink()) {
                return Err(
                    Failure::UnsafePath.message("Integration cannot replace a symbolic link")
                );
            }
            let parent = path
                .parent()
                .ok_or_else(|| Failure::UnsafePath.message("Integration path has no parent"))?
                .canonicalize()
                .map_err(|e| Failure::Workspace.source(e))?;
            if !parent.starts_with(&scope)
                || (path.exists()
                    && !path
                        .canonicalize()
                        .map_err(|e| Failure::Workspace.source(e))?
                        .starts_with(&scope))
            {
                return Err(
                    Failure::UnsafePath.message("Integration mutation escapes selected service")
                );
            }
            let before = match std::fs::read_to_string(&path) {
                Ok(text) => Some(text),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(Failure::Workspace.source(e)),
            };
            if before != mutation.before {
                return Err(Failure::StaleMaterial.message(
                    "Integration material changed after Bundle inspection; inspect again",
                ));
            }
            Ok(ProjectFileChange {
                path,
                before,
                after: mutation.after.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
