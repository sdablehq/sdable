use super::*;
use sdable_core::initiative_plan::{Initiative, resolve_ancestors};
use sdable_core::session::ProjectPlanConfirmation;
use std::collections::BTreeSet;

pub(super) fn deliver_members(
    state: &RegistryState,
    project: &ProjectId,
    plans: &DefinitionPlanRepository,
    repository: &InitiativePlanRepository,
    group_command: &str,
    initiative_plan_id: &str,
    version_id: &str,
    accepted: &Initiative,
) -> Result<(), ErrorInput> {
    let draft = repository
        .read_draft(initiative_plan_id, Some(version_id))
        .map_err(ErrorInput::source)?;
    let mut version = draft
        .current
        .ok_or("Confirmed initiative version is unavailable")?;
    let mapped = accepted
        .mappings
        .iter()
        .map(|mapping| mapping.plan_id.as_str())
        .collect::<BTreeSet<_>>();
    let skipped = version
        .members
        .iter()
        .filter_map(|member| match &member.member {
            InitiativeMemberRef::Plan { plan_id, .. } if !mapped.contains(plan_id.as_str()) => {
                Some(plan_id.clone())
            }
            _ => None,
        })
        .collect();
    version.members = checks::effective_members(&version.members, &skipped)?;
    for member in &version.members {
        let InitiativeMemberRef::Plan { plan_id, .. } = &member.member else {
            continue;
        };
        let id = ProjectPlanConfirmation::member_command(group_command, plan_id);
        let Some(command) = plans
            .project_plan_confirmation(&id)
            .map_err(ErrorInput::source)?
        else {
            continue;
        };
        let predecessors = if member.depends_on.is_empty() {
            None
        } else {
            Some(
                resolve_ancestors(
                    initiative_plan_id,
                    &version,
                    &draft.destination_ref,
                    &draft.base_commit,
                    &member.depends_on,
                )
                .map_err(ErrorInput::source)?,
            )
        };
        crate::commands::project_plan_confirmation::deliver_member(
            state,
            project,
            plans,
            command,
            predecessors,
        )?;
    }
    Ok(())
}
