use super::*;
use sdable_core::authority::{DefinitionContextDocument, DefinitionSpecDocument};
use sdable_core::error::ErrorInput;
use sdable_core::session::{ProjectPlanEntry, ProjectPlanVersion, SessionEvent, SessionId};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionMaterialPage {
    governance_events: Vec<SessionEvent>,
    definition_plans: Vec<DefinitionPlanMaterial>,
    governance_read_through_sequence: Option<u64>,
    definition_save_commands: Vec<serde_json::Value>,
    definition_save_results: Vec<serde_json::Value>,
    initiative_materials: InitiativeSessionReading,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct InitiativeSessionReading {
    #[serde(flatten)]
    materials: sdable_core::initiative_plan::InitiativePlanSessionMaterials,
    plan_readings: BTreeMap<String, InitiativePlanReading>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct InitiativePlanReading {
    review: sdable_core::session::DefinitionReviewBundle,
    #[serde(flatten)]
    baseline: PlanReadingBaseline,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct DefinitionSpecMaterial {
    capability: String,
    content: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct DefinitionContextMaterial {
    context: String,
    content: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionPlanMaterial {
    plan_id: String,
    creation_sequence: i64,
    version_sequence: i64,
    latest_proposal_event_id: Option<String>,
    current_proposal_event_id: Option<String>,
    fingerprint: Option<String>,
    submission_event_id: Option<String>,
    source_anchor: Option<sdable_core::session::SessionSourceAnchor>,
    qualification_basis: Option<String>,
    #[serde(flatten)]
    baseline: PlanReadingBaseline,
    terminal: bool,
    abandoned: bool,
    can_abandon: bool,
    version_confirmed: bool,
    created_change: Option<serde_json::Value>,
    diagnostics: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<sdable_core::session::DefinitionReviewBundle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    review_reason: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanReadingBaseline {
    current_specs: Vec<DefinitionSpecMaterial>,
    #[serde(skip_serializing_if = "Option::is_none")]
    current_specs_error: Option<serde_json::Value>,
    current_contexts: Vec<DefinitionContextMaterial>,
    #[serde(skip_serializing_if = "Option::is_none")]
    current_contexts_error: Option<serde_json::Value>,
}

type ReadSpecs<'a> = dyn FnMut(
        Option<&str>,
        &[DefinitionSpecDocument],
    ) -> (Vec<DefinitionSpecMaterial>, Option<serde_json::Value>)
    + 'a;
type ReadContexts<'a> = dyn FnMut(
        Option<&str>,
        &[DefinitionContextDocument],
    ) -> (Vec<DefinitionContextMaterial>, Option<serde_json::Value>)
    + 'a;

fn plan_reading_baseline(
    version: &ProjectPlanVersion,
    current_specs: &mut ReadSpecs<'_>,
    current_contexts: &mut ReadContexts<'_>,
) -> PlanReadingBaseline {
    let commit = version.material_commit.as_deref();
    let documents = &version.review.documents;
    let (current_specs, current_specs_error) = if documents.specs.is_empty() {
        (Vec::new(), None)
    } else {
        current_specs(commit, &documents.specs)
    };
    let (current_contexts, current_contexts_error) = if documents.contexts.is_empty() {
        (Vec::new(), None)
    } else {
        current_contexts(commit, &documents.contexts)
    };
    PlanReadingBaseline {
        current_specs,
        current_specs_error,
        current_contexts,
        current_contexts_error,
    }
}

pub(crate) fn list_project_plans(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    include_initiatives: bool,
) -> Result<serde_json::Value, ErrorInput> {
    let repository = super::project_plan_confirmation::repository(state, &session.project_id)?;
    let plans = repository
        .linked_project_plans(session.id.as_str())
        .map_err(ErrorInput::source)?;
    let entries: Vec<_> = plans
        .into_iter()
        .filter(|plan| !plan.abandoned)
        .map(|plan| {
            serde_json::json!({
                "planId": plan.version.plan_id,
                "versionId": plan.version.version_id,
                "review": plan.version.review,
                "verified": plan.version.verified,
                "terminal": plan.abandoned,
                "versionConfirmed": plan.version_confirmed,
            })
        })
        .collect();
    let mut data = serde_json::json!({"definitionPlans": entries});
    if include_initiatives {
        let database =
            super::definition_instructions::project_database_path(state, &session.project_id)?;
        let versions = sdable_core::initiative_plan::InitiativePlanRepository::open(
            &database,
            &session.project_id,
        )
        .and_then(|repository| repository.session_draft_versions(session.id.as_str()))
        .map_err(ErrorInput::source)?;
        data["initiativeDrafts"] = serde_json::to_value(versions).map_err(ErrorInput::from)?;
    }
    Ok(data)
}

fn current_specs_failure(error: ErrorInput) -> serde_json::Value {
    crate::response::diagnostic("internalCommandFailed", error)
}

fn current_specs_at(
    git: &crate::git::GitSession,
    source: &Path,
    commit: Option<&str>,
    specs: &[DefinitionSpecDocument],
) -> (Vec<DefinitionSpecMaterial>, Option<serde_json::Value>) {
    let Some(commit) = commit else {
        return (
            Vec::new(),
            Some(current_specs_failure(ErrorInput::message(
                "Definition material commit is unavailable",
            ))),
        );
    };
    match project_spec_baselines(git, source, commit, specs) {
        Ok(documents) => (documents, None),
        Err(error) => (Vec::new(), Some(current_specs_failure(error))),
    }
}

fn project_spec_baselines(
    git: &crate::git::GitSession,
    source: &Path,
    commit: &str,
    specs: &[DefinitionSpecDocument],
) -> Result<Vec<DefinitionSpecMaterial>, ErrorInput> {
    let paths: Vec<_> = specs
        .iter()
        .map(|spec| format!("openspec/specs/{}/spec.md", spec.capability))
        .collect();
    let mut files = git
        .read_selected_commit_files(source, commit, &paths)
        .map_err(ErrorInput::source)?;
    let mut documents = Vec::new();
    for (spec, path) in specs.iter().zip(paths) {
        if let Some(bytes) = files.remove(Path::new(&path)) {
            documents.push(DefinitionSpecMaterial {
                capability: spec.capability.clone(),
                content: String::from_utf8(bytes).map_err(ErrorInput::source)?,
            });
        }
    }
    Ok(documents)
}

fn read_current_specs(
    state: &RegistryState,
    project: &ProjectId,
    commit: Option<&str>,
    specs: &[DefinitionSpecDocument],
) -> (Vec<DefinitionSpecMaterial>, Option<serde_json::Value>) {
    let source = match registered_project_source(state, project) {
        Ok(source) => source,
        Err(error) => return (Vec::new(), Some(current_specs_failure(error))),
    };
    state
        .git
        .execute_sync(|git| Ok(current_specs_at(git, &source, commit, specs)))
        .unwrap_or_else(|error| (Vec::new(), Some(current_specs_failure(error))))
}

fn project_context_baselines(
    git: &crate::git::GitSession,
    source: &Path,
    commit: &str,
    contexts: &[DefinitionContextDocument],
) -> Result<Vec<DefinitionContextMaterial>, ErrorInput> {
    let paths: Vec<_> = contexts
        .iter()
        .map(|context| format!("openspec/specs/{}/context.yaml", context.context.trim()))
        .collect();
    let mut files = git
        .read_selected_commit_files(source, commit, &paths)
        .map_err(ErrorInput::source)?;
    let mut documents = Vec::new();
    for (context, path) in contexts.iter().zip(paths) {
        documents.push(DefinitionContextMaterial {
            context: context.context.trim().to_owned(),
            content: files
                .remove(Path::new(&path))
                .map(String::from_utf8)
                .transpose()
                .map_err(ErrorInput::source)?,
        });
    }
    Ok(documents)
}

fn current_contexts_at(
    git: &crate::git::GitSession,
    source: &Path,
    commit: Option<&str>,
    contexts: &[DefinitionContextDocument],
) -> (Vec<DefinitionContextMaterial>, Option<serde_json::Value>) {
    let Some(commit) = commit else {
        return (
            Vec::new(),
            Some(current_specs_failure(ErrorInput::message(
                "Definition material commit is unavailable",
            ))),
        );
    };
    match project_context_baselines(git, source, commit, contexts) {
        Ok(documents) => (documents, None),
        Err(error) => (Vec::new(), Some(current_specs_failure(error))),
    }
}

fn read_current_contexts(
    state: &RegistryState,
    project: &ProjectId,
    commit: Option<&str>,
    contexts: &[DefinitionContextDocument],
) -> (Vec<DefinitionContextMaterial>, Option<serde_json::Value>) {
    let source = match registered_project_source(state, project) {
        Ok(source) => source,
        Err(error) => return (Vec::new(), Some(current_specs_failure(error))),
    };
    state
        .git
        .execute_sync(|git| Ok(current_contexts_at(git, &source, commit, contexts)))
        .unwrap_or_else(|error| (Vec::new(), Some(current_specs_failure(error))))
}

fn project_plan_materials(
    plans: Vec<ProjectPlanEntry>,
    results: &[serde_json::Value],
    current_specs: &mut ReadSpecs<'_>,
    current_contexts: &mut ReadContexts<'_>,
) -> Vec<DefinitionPlanMaterial> {
    plans
        .into_iter()
        .map(|plan| {
            let version = plan.version;
            let created = results
                .iter()
                .filter(|result| {
                    result["planId"].as_str() == Some(version.plan_id.as_str())
                        && result["command"]["proposal"]["eventId"].as_str()
                            == Some(version.version_id.as_str())
                })
                .find_map(|result| {
                    result
                        .get("createdChange")
                        .filter(|value| !value.is_null())
                        .cloned()
                });
            let terminal = plan.abandoned;
            let baseline = plan_reading_baseline(&version, current_specs, current_contexts);
            DefinitionPlanMaterial {
                plan_id: version.plan_id,
                creation_sequence: plan.creation_sequence,
                version_sequence: version.sequence,
                latest_proposal_event_id: Some(version.version_id.clone()),
                current_proposal_event_id: (version.verified
                    && !terminal
                    && !plan.version_confirmed)
                    .then(|| version.version_id.clone()),
                fingerprint: Some(version.fingerprint),
                submission_event_id: Some(version.version_id),
                source_anchor: plan.source_anchor,
                qualification_basis: version.material_commit,
                baseline,
                terminal,
                abandoned: plan.abandoned,
                can_abandon: !plan.abandoned && !plan.save_admitted,
                version_confirmed: plan.version_confirmed,
                created_change: created,
                diagnostics: vec![],
                review: Some(version.review),
                review_reason: (!version.verified).then_some("unverified-version"),
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DefinitionQualificationState {
    Eligible,
    Initiative,
    Unavailable,
    NotApplicable,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionQualification {
    proposal_event_id: String,
    fingerprint: Option<String>,
    state: DefinitionQualificationState,
    reason: Option<String>,
    basis: String,
    diagnostics: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    initiative: Option<sdable_core::initiative_plan::InitiativeMembershipLink>,
}

pub(super) fn material_page(
    state: &RegistryState,
    session_id: &SessionId,
) -> Result<DefinitionMaterialPage, ErrorInput> {
    let session = ensure_registered_session(state, session_id)?;
    let (governance_events, governance_read_through_sequence) = state
        .sessions
        .inspect_session_turn(session_id, |sessions, _| {
            Ok((
                super::session_governance_projection::ordinary_governance_events(
                    sessions, session_id,
                )?,
                sessions.latest_anchor_sequence(session_id),
            ))
        })?;
    let mut commands = Vec::new();
    let mut results = Vec::new();
    let mut plans = Vec::new();
    if !session.is_legacy() {
        let repo = super::project_plan_confirmation::repository(state, &session.project_id)?;
        plans = repo
            .linked_project_plans(session.id.as_str())
            .map_err(ErrorInput::source)?;
        for linked in &plans {
            for confirmation in repo
                .confirmations_for_project_plan(&linked.version.plan_id)
                .map_err(ErrorInput::source)?
            {
                let projection = super::project_plan_confirmation::projection(
                    state,
                    &session.project_id,
                    &confirmation,
                    sdable_core::session_context::OutputLocale::EnUs,
                )?;
                commands.push(projection["command"].clone());
                results.push(projection);
            }
        }
    }
    let read_specs = &mut |commit: Option<&str>, specs: &[DefinitionSpecDocument]| {
        read_current_specs(state, &session.project_id, commit, specs)
    };
    let read_contexts = &mut |commit: Option<&str>, contexts: &[DefinitionContextDocument]| {
        read_current_contexts(state, &session.project_id, commit, contexts)
    };
    let definition_plans = project_plan_materials(plans, &results, read_specs, read_contexts);
    let database =
        super::definition_instructions::project_database_path(state, &session.project_id)?;
    let initiative_materials = sdable_core::initiative_plan::InitiativePlanRepository::open(
        &database,
        &session.project_id,
    )
    .map_err(ErrorInput::source)?
    .session_materials(session.id.as_str())
    .map_err(ErrorInput::source)?;
    let plan_repo = super::project_plan_confirmation::repository(state, &session.project_id)?;
    let mut plan_readings = BTreeMap::new();
    for member in initiative_materials
        .proposals
        .iter()
        .flat_map(|proposal| &proposal.versions)
        .flat_map(|version| &version.members)
    {
        let sdable_core::initiative_plan::InitiativeMemberRef::Plan {
            plan_id,
            version_id,
        } = &member.member
        else {
            continue;
        };
        if plan_readings.contains_key(version_id) {
            continue;
        }
        let version = plan_repo
            .project_plan_version(version_id)
            .map_err(ErrorInput::source)?
            .filter(|version| version.plan_id == *plan_id)
            .ok_or_else(|| {
                ErrorInput::message("The exact initiative member Plan version is unavailable")
            })?;
        let baseline = plan_reading_baseline(&version, read_specs, read_contexts);
        plan_readings.insert(
            version_id.clone(),
            InitiativePlanReading {
                review: version.review,
                baseline,
            },
        );
    }
    Ok(DefinitionMaterialPage {
        definition_plans,
        governance_events,
        governance_read_through_sequence,
        definition_save_commands: commands,
        definition_save_results: results,
        initiative_materials: InitiativeSessionReading {
            materials: initiative_materials,
            plan_readings,
        },
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_project_plan_entry(
    state: State<'_, RegistryState>,
    project_id: String,
    session_id: String,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_project_plan_entry", async {
        crate::control_plane::blocking::run("read_project_plan_entry", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let session = SessionId::from(session_id);
            let (revision, _) =
                state
                    .session_realtime
                    .definition_marker(&project, Some(&session), None);
            let (epoch, _) = state.session_realtime.marker(&project);
            let entry = state.change.authority.read_owned(&project, |authority| {
                authority
                    .project_plan_reader_entry(&project, session.as_str())
                    .map_err(ErrorInput::source)
            })?;
            let complete = entry.complete
                && !super::plan_generation::is_generating(&state, &project, &session)?;
            Ok(serde_json::json!({
                "epoch": epoch, "sessionRevision": revision, "available": entry.available,
                "latestVersions": entry.latest_versions, "anchors": entry.anchors,
                "initiativeAnchors": entry.initiative_anchors, "initiativeEntries": entry.initiative_entries,
                "complete": complete
            }))
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_definition_materials(
    state: State<'_, RegistryState>,
    session_id: String,
) -> Result<DefinitionMaterialPage, crate::response::CommandError> {
    let worker_app = state.app_handle.clone();
    crate::command_error_scope!("read_definition_materials", async {
        crate::control_plane::blocking::run("read_definition_materials", move || {
            let state = worker_app.state::<RegistryState>();
            material_page(&state, &SessionId::from(session_id))
        })
        .await
    })
}

fn qualification(
    state: &RegistryState,
    project: &ProjectId,
    version_id: &str,
) -> Result<DefinitionQualification, ErrorInput> {
    use sdable_core::session::ProjectPlanConfirmationRoute;
    ensure_registered_project(state, project)?;
    let repository = super::project_plan_confirmation::repository(state, project)?;
    let mut result = DefinitionQualification {
        proposal_event_id: version_id.to_owned(),
        fingerprint: None,
        state: DefinitionQualificationState::NotApplicable,
        reason: Some("proposal-unavailable".into()),
        basis: String::new(),
        diagnostics: Vec::new(),
        initiative: None,
    };
    let Some(version) = repository
        .project_plan_version(version_id)
        .map_err(ErrorInput::source)?
    else {
        return Ok(result);
    };
    result.fingerprint = Some(version.fingerprint.clone());
    result.reason = Some("not-current".into());
    if !version.verified {
        return Ok(result);
    }
    let current = match repository
        .project_plan_confirmation_route(&version.plan_id, version_id, &version.fingerprint)
        .map_err(ErrorInput::source)?
    {
        ProjectPlanConfirmationRoute::Individual(current) => current,
        ProjectPlanConfirmationRoute::Initiative(link) => {
            result.state = DefinitionQualificationState::Initiative;
            result.reason = None;
            result.initiative = Some(link);
            return Ok(result);
        }
        ProjectPlanConfirmationRoute::Unavailable => return Ok(result),
    };
    let material = current
        .material_commit
        .as_deref()
        .ok_or("Project plan material is unavailable")?;
    result.basis = material.to_owned();
    match super::project_plan_confirmation::resolve_target(
        state,
        project,
        &current.review,
        current.schema_binding.as_ref(),
        material,
    ) {
        Ok(_) => {
            result.state = DefinitionQualificationState::Eligible;
            result.reason = None;
        }
        Err(error) => {
            result.state = DefinitionQualificationState::Unavailable;
            result.reason = Some("target-conflict".into());
            result.diagnostics.push(
                serde_json::to_value(crate::response::AppResponse::from_scoped_result::<(), _>(
                    sdable_core::error::ErrorScope::named("read_definition_qualification"),
                    sdable_core::session_context::OutputLocale::EnUs,
                    Err(error),
                ))
                .map_err(ErrorInput::from)?,
            );
        }
    }
    Ok(result)
}

#[tauri::command(async, root = "crate")]
pub async fn read_definition_qualification(
    state: State<'_, RegistryState>,
    project_id: String,
    proposal_event_id: String,
) -> Result<DefinitionQualification, crate::response::CommandError> {
    let worker_app = state.app_handle.clone();
    crate::command_error_scope!("read_definition_qualification", async {
        crate::control_plane::blocking::run("read_definition_qualification", move || {
            let state = worker_app.state::<RegistryState>();
            qualification(&state, &ProjectId::from(project_id), &proposal_event_id)
        })
        .await
    })
}
