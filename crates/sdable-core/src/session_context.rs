
use crate::{
    ProjectId,
    authority::{AttemptRecord, ChangeId, ChangeRecord, ExecutionState, Stage},
    candidate::CandidateRecord,
    change_runtime::{ChangeRuntimeIntegrity, ChangeRuntimeState},
    evidence::{EvidenceBinding, EvidenceRecord},
    runtime::{ChangeRuntimeSelection, ProjectServiceDefinition, ServiceId},
    session::{
        AgentTurnStatus, SessionId, SessionSpace, SessionStatus, SessionStore, SessionSubject,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub const SESSION_CONTEXT_SCHEMA_VERSION: u32 = 1;
pub const PEER_SESSION_CONTEXT_LIMIT: usize = 8;
pub const CONTEXT_CHANGE_LIMIT: usize = 5;
pub const CONTEXT_CHANGE_REQUIREMENT_LIMIT: usize = 6;
const CONTEXT_CHANGE_DESCRIPTION_CHARS: usize = 800;
const CONTEXT_CHANGE_REQUIREMENT_CHARS: usize = 160;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextChangeSummary {
    pub change_id: ChangeId,
    pub title: String,
    pub stage: Stage,
    pub execution_state: ExecutionState,
    pub description: String,
    pub requirements: Vec<String>,
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<ContextChangeSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<ContextEvidenceEntry>,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    pub evidence_omitted: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ContextChangeSource {
    Manual,
    Initiative,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextEvidenceEntry {
    pub id: String,
    pub summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextInitiativeGoal {
    pub initiative_id: String,
    pub title: String,
    pub description: String,
    pub truncated: bool,
}

impl ContextInitiativeGoal {
    pub fn new(initiative_id: String, title: String, description: &str) -> Self {
        let (description, truncated) = truncate_chars(description, CONTEXT_CHANGE_DESCRIPTION_CHARS);
        Self { initiative_id, title, description, truncated }
    }
}

fn is_zero_count(count: &usize) -> bool {
    *count == 0
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContextChangeSet {
    pub changes: Vec<ContextChangeSummary>,
    pub omitted_count: usize,
}

fn truncate_chars(value: &str, limit: usize) -> (String, bool) {
    let mut chars = value.chars();
    let truncated = chars.clone().count() > limit;
    (chars.by_ref().take(limit).collect(), truncated)
}

pub fn context_change_summaries(ids: &[ChangeId], available: &[ChangeRecord]) -> ContextChangeSet {
    let omitted_by_limit = ids.len().saturating_sub(CONTEXT_CHANGE_LIMIT);
    let mut missing = 0;
    let changes = ids
        .iter()
        .take(CONTEXT_CHANGE_LIMIT)
        .filter_map(|id| {
            let Some(change) = available.iter().find(|change| &change.id == id) else {
                missing += 1;
                return None;
            };
            let (description, description_truncated) =
                truncate_chars(&change.description, CONTEXT_CHANGE_DESCRIPTION_CHARS);
            let omitted_requirements = change
                .requirements
                .len()
                .saturating_sub(CONTEXT_CHANGE_REQUIREMENT_LIMIT);
            let mut requirement_truncated = false;
            let requirements = change
                .requirements
                .iter()
                .take(CONTEXT_CHANGE_REQUIREMENT_LIMIT)
                .map(|requirement| {
                    let (content, truncated) =
                        truncate_chars(&requirement.content, CONTEXT_CHANGE_REQUIREMENT_CHARS);
                    requirement_truncated |= truncated;
                    format!("{}: {}", requirement.spec, content)
                })
                .collect();
            Some(ContextChangeSummary {
                change_id: change.id.clone(),
                title: change.title.clone(),
                stage: change.stage,
                execution_state: change.execution_state,
                description,
                requirements,
                truncated: description_truncated
                    || requirement_truncated
                    || omitted_requirements > 0,
                sources: Vec::new(),
                evidence: Vec::new(),
                evidence_omitted: 0,
            })
        })
        .collect();
    ContextChangeSet {
        changes,
        omitted_count: omitted_by_limit + missing,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputLocale {
    #[default]
    #[serde(rename = "en-US")]
    EnUs,
    #[serde(rename = "zh-CN")]
    ZhCn,
}

impl OutputLocale {
    pub fn key(self) -> &'static str {
        match self {
            Self::EnUs => "en-US",
            Self::ZhCn => "zh-CN",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecycleStageDefinition {
    pub stage: Stage,
    pub task: String,
}

pub fn current_stage_task(stage: Stage) -> &'static str {
    match stage {
        Stage::Draft => "Define and review the proposed Change description before execution.",
        Stage::Running => "Implement the frozen Definition in the managed Attempt, verify it, and submit exact-basis Evidence.",
        Stage::Ready => "Explain the Candidate and evidence. Leave acceptance and rework decisions to the Human or the authorized Host process.",
        Stage::Done => "Explain the accepted outcome and receipts without performing further workflow mutation.",
        Stage::Cancelled => "Explain the preserved terminal record and help the Human decide whether to create a successor Draft.",
    }
}

pub fn lifecycle_definitions() -> Vec<LifecycleStageDefinition> {
    [Stage::Draft, Stage::Running, Stage::Ready, Stage::Done, Stage::Cancelled]
        .into_iter()
        .map(|stage| LifecycleStageDefinition { stage, task: current_stage_task(stage).into() })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextDocument {
    pub kind: String,
    pub key: String,
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeGitContext {
    pub ref_name: String,
    pub workspace_head: String,
    pub dirty: bool,
    pub snapshot: bool,
    #[serde(default)]
    pub observed_at_ms: u64,
    #[serde(default)]
    pub basis: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceContextObservation {
    pub observed_at_ms: u64,
    pub git: crate::git_material::GitObservation,
    pub verification_basis: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextServiceSummary {
    pub service_id: ServiceId,
    pub name: String,
    pub bundle_id: String,
    pub preview_capable: bool,
    pub selected_for_change: bool,
}

pub fn context_service_summaries(
    services: &[ProjectServiceDefinition],
    selection: Option<&ChangeRuntimeSelection>,
) -> Vec<ContextServiceSummary> {
    services
        .iter()
        .map(|service| ContextServiceSummary {
            service_id: service.id.clone(),
            name: service.name.clone(),
            bundle_id: service.bundle.id.clone(),
            preview_capable: service.presentation.is_some(),
            selected_for_change: selection
                .is_some_and(|selection| selection.selected_service_ids.contains(&service.id)),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerSessionContext {
    pub session_id: SessionId,
    pub title: Option<String>,
    pub status: SessionStatus,
    pub active_turn: bool,
    pub latest_turn_status: Option<AgentTurnStatus>,
    pub last_activity_ms: Option<u64>,
    pub event_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PeerSessionContextSet {
    pub sessions: Vec<PeerSessionContext>,
    pub omitted_count: usize,
}

pub fn peer_session_context(
    current: &crate::session::AgentSession,
    store: &SessionStore,
) -> PeerSessionContextSet {
    let Some(session_space) = current.session_space else {
        return PeerSessionContextSet::default();
    };
    let sessions = store
        .sessions_for_project(&current.project_id)
        .into_iter()
        .filter(|session| {
            session.id != current.id
                && session.session_space == Some(session_space)
                && session.subject == current.subject
                && session.status != SessionStatus::Archived
        })
        .map(|session| {
            let latest_turn = store
                .turns_for_session(&session.id)
                .into_iter()
                .max_by_key(|turn| turn.started_at_ms);
            PeerSessionContext {
                session_id: session.id.clone(),
                title: session.title,
                status: session.status,
                active_turn: latest_turn
                    .as_ref()
                    .is_some_and(|turn| !turn.status.is_terminal()),
                latest_turn_status: latest_turn.as_ref().map(|turn| turn.status),
                last_activity_ms: latest_turn
                    .as_ref()
                    .and_then(|turn| turn.finished_at_ms.or(Some(turn.started_at_ms))),
                event_count: store.anchors_for_session(&session.id).len(),
            }
        })
        .collect::<Vec<_>>();
    limit_peer_context(sessions)
}

pub(crate) fn limit_peer_context(mut sessions: Vec<PeerSessionContext>) -> PeerSessionContextSet {
    sessions.sort_by(|left, right| {
        right
            .active_turn
            .cmp(&left.active_turn)
            .then_with(|| right.last_activity_ms.cmp(&left.last_activity_ms))
            .then_with(|| left.session_id.cmp(&right.session_id))
    });
    let omitted_count = sessions.len().saturating_sub(PEER_SESSION_CONTEXT_LIMIT);
    sessions.truncate(PEER_SESSION_CONTEXT_LIMIT);
    PeerSessionContextSet {
        sessions,
        omitted_count,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImplementationObjective {
    pub id: crate::action::ActionExecutionId,
    pub project_id: ProjectId,
    pub change_id: Option<ChangeId>,
    pub attempt_id: Option<crate::authority::AttemptId>,
    pub objective: Option<String>,
    pub trigger: Option<String>,
    pub supersedes_execution_id: Option<crate::action::ActionExecutionId>,
}

impl From<&crate::action::ActionExecution> for ImplementationObjective {
    fn from(execution: &crate::action::ActionExecution) -> Self {
        Self {
            id: execution.id.clone(),
            project_id: execution.project_id.clone(),
            change_id: execution.change_id.clone(),
            attempt_id: execution.attempt_id.clone(),
            objective: execution.objective.clone(),
            trigger: execution.trigger.clone(),
            supersedes_execution_id: execution.supersedes_execution_id.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideDiscovery {
    Available,
    Directory(Vec<crate::guide::GuideDirectoryEntry>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionContextEnvelope {
    pub schema_version: u32,
    #[serde(default)]
    pub output_locale: OutputLocale,
    pub lifecycle: Vec<LifecycleStageDefinition>,
    pub current_stage: Option<Stage>,
    pub current_task: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implementation_execution: Option<ImplementationObjective>,
    pub session_space: SessionSpace,
    #[serde(default)]
    pub subject: Option<SessionSubject>,
    pub project_id: ProjectId,
    pub workspace: String,

    #[serde(default)]
    pub change_git: Option<ChangeGitContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rework_context: Option<crate::rework_context::ReworkContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_observation: Option<WorkspaceContextObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_material_change: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_context: Option<crate::evidence::review::ReviewPreviewContext>,
    #[serde(default)]
    pub peer_sessions: Vec<PeerSessionContext>,
    #[serde(default)]
    pub peer_sessions_omitted: usize,
    #[serde(default)]
    pub context_changes: Vec<ContextChangeSummary>,
    #[serde(default)]
    pub context_changes_omitted: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initiative_goal: Option<ContextInitiativeGoal>,
    pub change: Option<ChangeRecord>,
    pub attempt: Option<AttemptRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_integrity: Option<ChangeRuntimeIntegrity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_state: Option<ChangeRuntimeState>,
    #[serde(default)]
    pub available_services: Vec<ContextServiceSummary>,
    pub semantic_documents: Vec<ContextDocument>,
    pub evidence: Vec<EvidenceRecord>,
    pub evidence_bindings: Vec<EvidenceBinding>,
    pub candidates: Vec<CandidateRecord>,
    #[serde(default)]
    pub accepted_guide: Vec<crate::guide::GuideRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide_discovery: Option<GuideDiscovery>,
    #[serde(default)]
    pub guide_impacts: Vec<crate::guide::GuideImpact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FeaturePromptManifest {
    requires: Vec<String>,
    prompt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InternalPromptManifest {
    schema_version: u32,
    project_work_prompt: String,
    material_reading_prompt: String,
    stage_prompts: BTreeMap<String, String>,
    output_locale_prompts: BTreeMap<String, String>,
    peer_session_coordination_prompt: String,
    feature_prompts: Vec<FeaturePromptManifest>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FeaturePrompt {
    requires: Vec<String>,
    text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalPromptConfiguration {
    project_work_prompt: String,
    material_reading_prompt: String,
    stage_prompts: BTreeMap<String, String>,
    output_locale_prompts: BTreeMap<String, String>,
    peer_session_coordination_prompt: String,
    feature_prompts: Vec<FeaturePrompt>,
}

impl InternalPromptConfiguration {
    pub fn load(manifest_path: &Path) -> Result<Self, String> {
        let contents = fs::read_to_string(manifest_path).map_err(|error| error.to_string())?;
        let manifest: InternalPromptManifest =
            serde_json::from_str(&contents).map_err(|error| error.to_string())?;
        if manifest.schema_version != 1 {
            return Err(format!(
                "unsupported internal prompt schema {}",
                manifest.schema_version
            ));
        }
        let root = manifest_path
            .parent()
            .ok_or_else(|| "internal prompt manifest has no parent directory".to_string())?;
        let configuration = Self {
            project_work_prompt: read_prompt_file(root, &manifest.project_work_prompt)?,
            material_reading_prompt: read_prompt_file(root, &manifest.material_reading_prompt)?,
            stage_prompts: load_prompt_map(root, manifest.stage_prompts)?,
            output_locale_prompts: load_prompt_map(root, manifest.output_locale_prompts)?,
            peer_session_coordination_prompt: read_prompt_file(
                root,
                &manifest.peer_session_coordination_prompt,
            )?,
            feature_prompts: load_feature_prompts(root, manifest.feature_prompts)?,
        };
        configuration.validate()?;
        Ok(configuration)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.project_work_prompt.trim().is_empty() {
            return Err("internal project work prompt cannot be empty".into());
        }
        if self.material_reading_prompt.trim().is_empty() {
            return Err("internal material reading prompt cannot be empty".into());
        }
        for key in ["draft", "running", "ready", "done", "cancelled"] {
            if self
                .stage_prompts
                .get(key)
                .is_none_or(|value| value.trim().is_empty())
            {
                return Err(format!("internal prompt is missing stage {key}"));
            }
        }
        for key in [OutputLocale::EnUs.key(), OutputLocale::ZhCn.key()] {
            if self
                .output_locale_prompts
                .get(key)
                .is_none_or(|value| value.trim().is_empty())
            {
                return Err(format!(
                    "internal output locale prompt is missing locale {key}"
                ));
            }
        }
        if self.peer_session_coordination_prompt.trim().is_empty() {
            return Err("internal peer Session coordination prompt cannot be empty".into());
        }
        let mut declared_sets = BTreeSet::new();
        for prompt in &self.feature_prompts {
            if prompt.requires.is_empty() {
                return Err("internal feature prompt requires at least one SessionFeature".into());
            }
            let mut required = prompt.requires.clone();
            required.sort();
            required.dedup();
            if required.len() != prompt.requires.len() {
                return Err(format!(
                    "internal feature prompt repeats a SessionFeature: {:?}",
                    prompt.requires
                ));
            }
            if !declared_sets.insert(required) {
                return Err(format!(
                    "internal feature prompts declare the same SessionFeature set twice: {:?}",
                    prompt.requires
                ));
            }
        }
        Ok(())
    }

    /// Returns the ordered guidance whose declared SessionFeature set is fully
    /// available in this Turn. Each declaration contributes at most once.
    pub fn feature_guidance<'a>(
        &'a self,
        available: &[&str],
    ) -> impl Iterator<Item = &'a str> + 'a {
        let matched = self
            .feature_prompts
            .iter()
            .filter(|prompt| {
                prompt
                    .requires
                    .iter()
                    .all(|required| available.contains(&required.as_str()))
            })
            .map(|prompt| prompt.text.as_str())
            .collect::<Vec<_>>();
        matched.into_iter()
    }

    pub fn stage_prompt(&self, stage: Option<Stage>) -> &str {
        let key = stage.map(stage_key).unwrap_or("project");
        self.stage_prompts
            .get(key)
            .map(String::as_str)
            .unwrap_or("")
    }

    fn output_locale_prompt(&self, locale: OutputLocale) -> &str {
        self.output_locale_prompts
            .get(locale.key())
            .map(String::as_str)
            .unwrap_or("")
    }
}

fn read_prompt_file(root: &Path, relative_path: &str) -> Result<String, String> {
    let prompt = fs::read_to_string(root.join(relative_path)).map_err(|error| error.to_string())?;
    let prompt = prompt.trim().to_string();
    if prompt.is_empty() {
        return Err(format!("internal prompt file is empty: {relative_path}"));
    }
    Ok(prompt)
}

fn load_prompt_map(
    root: &Path,
    paths: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    paths
        .into_iter()
        .map(|(key, path)| Ok((key, read_prompt_file(root, &path)?)))
        .collect()
}

fn load_feature_prompts(
    root: &Path,
    declarations: Vec<FeaturePromptManifest>,
) -> Result<Vec<FeaturePrompt>, String> {
    declarations
        .into_iter()
        .map(|declaration| {
            Ok(FeaturePrompt {
                text: read_prompt_file(root, &declaration.prompt)?,
                requires: declaration.requires,
            })
        })
        .collect()
}

pub fn stage_key(stage: Stage) -> &'static str {
    match stage {
        Stage::Draft => "draft",
        Stage::Running => "running",
        Stage::Ready => "ready",
        Stage::Done => "done",
        Stage::Cancelled => "cancelled",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentInput {
    pub instructions: String,
    pub context: serde_json::Value,
    pub user_message: String,
}

#[derive(Clone, Copy)]
pub struct TurnContextPolicy {
    intent: crate::session::AgentIntent,
}

impl TurnContextPolicy {
    pub fn new(intent: crate::session::AgentIntent) -> Self {
        Self { intent }
    }

    pub fn includes_execution(self) -> bool {
        self.intent == crate::session::AgentIntent::Execute
    }

    pub fn discussion_guidance(self, stage: Option<Stage>) -> Option<&'static str> {
        (stage == Some(Stage::Running) && !self.includes_execution()).then_some(
            "Address the current request for this running Change. To propose a requested Definition revision, use the published preparation and revision tools. A discussion or proposal does not authorize implementation or apply a revision.",
        )
    }
}

pub(crate) const HUMAN_GUIDANCE_PREFIX: &str = "Human intent guidance:\n";

pub(crate) fn human_intent_guidance(template: &str) -> Option<String> {
    (!template.trim().is_empty()).then(|| format!("{HUMAN_GUIDANCE_PREFIX}{template}"))
}

pub fn assemble_agent_input(
    context: &SessionContextEnvelope,
    intent: crate::session::AgentIntent,
    internal: &InternalPromptConfiguration,
    available_features: &[&str],
    user_template: &str,
    user_message: &str,
) -> Result<AgentInput, String> {
    let policy = TurnContextPolicy::new(intent);
    let projected = crate::agent_context::AgentContextAssembly::turn_input(context, policy)?;
    let mut sections = vec![
        internal
            .output_locale_prompt(context.output_locale)
            .to_owned(),
    ];
    let materials = &projected["materials"];
    if materials["available"].as_bool() == Some(true)
        || materials["total"].as_u64().unwrap_or(0) > 0
    {
        sections.push(format!(
            "Sdable material reading:\n{}",
            internal.material_reading_prompt
        ));
    }
    if context.session_space == SessionSpace::Changes
        && context.subject.is_none()
        && context.current_stage.is_none()
    {
        sections.push(internal.project_work_prompt.clone());
    }
    let stage = internal.stage_prompt(context.current_stage);
    if let Some(guidance) = policy.discussion_guidance(context.current_stage) {
        sections.push(guidance.into());
    } else if !stage.is_empty() {
        sections.push(format!("Current-stage internal instructions:\n{stage}"));
    }
    sections.extend(
        internal
            .feature_guidance(available_features)
            .map(str::to_owned),
    );
    if policy.includes_execution() && context.rework_context.is_some() {
        sections.push("Continue the committed Human Rework from the supplied handoff. Reuse valid completed work, verify unknown results before retrying, and resolve the documented gaps against the current material. Use the exact references for supporting records.".into());
    }
    if let Some(guidance) = human_intent_guidance(user_template) {
        sections.push(guidance);
    }
    if context.subject.is_some() || !context.peer_sessions.is_empty() {
        sections.push(format!(
            "Peer Session coordination:\n{}",
            internal.peer_session_coordination_prompt
        ));
    }
    Ok(AgentInput {
        instructions: sections.join("\n\n"),
        context: projected,
        user_message: user_message.to_owned(),
    })
}

#[cfg(test)]
mod tests;
