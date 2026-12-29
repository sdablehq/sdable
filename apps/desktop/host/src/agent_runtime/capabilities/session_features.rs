use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use super::{ContextSource, RoleGrant, for_session};
use crate::agents::{self, SdableTool, ToolName};
use sdable_core::{
    authority::Stage,
    error::ErrorInput,
    session::{AgentSession, SessionSpace, SessionSubject},
};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) enum SessionViewId {
    #[serde(rename = "definition-plan")]
    DefinitionPlan,
    #[serde(rename = "subsessions")]
    Subsessions,
    #[serde(rename = "ideas")]
    Ideas,
}

impl SessionViewId {
    pub(crate) const ALL: [SessionViewId; 3] = [
        SessionViewId::DefinitionPlan,
        SessionViewId::Subsessions,
        SessionViewId::Ideas,
    ];
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ToolFacts {
    pub verify_candidate_available: bool,
    pub preview_enabled: bool,
    pub sdable_workflow: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ResolvedSurface {
    pub tools: Vec<ToolName>,
    pub features: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolRule {
    Always,
    Ordinary,
    Chat,
    ChangeDefinition,
    InitiativePlan,
    ChangesOverview,
    Explore,
    CaptureIdeas,
    SessionWorkspace,
    PrincipleProject,
    Principles,
    Guide,
    RecordGuideScope,
    Settings,
    Running,
    RunningReady,
    ReadyQuery,
    ReadySubmit,
    Verify,
    Delegation,
    Parent,
    Review,
}

struct Environment<'a> {
    session: &'a AgentSession,
    stage: Option<Stage>,
    facts: ToolFacts,
    profile: super::SessionRoleContract,
}

impl Environment<'_> {
    fn matches(&self, rule: ToolRule) -> bool {
        let session = self.session;
        let profile = &self.profile;
        let ordinary = profile.allows(RoleGrant::StandardTools);
        let chat = ordinary
            && !session.is_legacy()
            && agents::adapter_chat_capability_implemented(&session.adapter);
        let space = session.session_space;
        let bound = session.change_id().is_some();
        let draft = self.stage == Some(Stage::Draft);
        let running = self.stage == Some(Stage::Running);
        let running_ready = matches!(self.stage, Some(Stage::Running | Stage::Ready));
        let project_change = space == Some(SessionSpace::Changes) && session.subject.is_none();
        match rule {
            ToolRule::Always => true,
            ToolRule::Ordinary => ordinary && !session.is_legacy(),
            ToolRule::Chat => chat,
            ToolRule::ChangeDefinition => chat && bound && (draft || running_ready),
            ToolRule::InitiativePlan => chat && self.facts.sdable_workflow,
            ToolRule::CaptureIdeas => chat && session.captures_ideas(),
            ToolRule::SessionWorkspace => {
                chat && project_change
                    && session.parent_session_id.is_none()
                    && matches!(
                        session.trigger,
                        Some(
                            sdable_core::session::AgentTrigger::ProjectAssistant
                                | sdable_core::session::AgentTrigger::ChangesNewSession
                        )
                    )
            }
            ToolRule::Explore => chat && session.can_explore(),
            ToolRule::ChangesOverview => chat && project_change,
            ToolRule::PrincipleProject => {
                chat && space == Some(SessionSpace::Principles) && session.subject.is_none()
            }
            ToolRule::Principles => chat && space == Some(SessionSpace::Principles),
            ToolRule::Guide => chat && space == Some(SessionSpace::Guide),
            ToolRule::RecordGuideScope => chat && bound && (draft || running),
            ToolRule::Settings => chat && space == Some(SessionSpace::Settings),
            ToolRule::Running => chat && bound && running,
            ToolRule::RunningReady => chat && bound && running_ready,
            ToolRule::ReadyQuery => {
                chat && bound && running_ready && profile.allows(RoleGrant::QueryReady)
            }
            ToolRule::ReadySubmit => {
                chat && bound && running_ready && profile.allows(RoleGrant::SubmitReady)
            }
            ToolRule::Verify => chat && bound && running && self.facts.verify_candidate_available,
            ToolRule::Delegation => {
                profile.allows(RoleGrant::ManageSubagents)
                    && !session.is_legacy()
                    && profile.managed_delegation
            }
            ToolRule::Parent => profile.allows(RoleGrant::MessageParent) && !session.is_legacy(),
            ToolRule::Review => profile.context == ContextSource::EvidenceReview,
        }
    }
}

#[derive(Clone, Copy)]
struct SessionFeature {
    name: &'static str,
    tools: &'static [(SdableTool, ToolRule)],
    views: &'static [SessionViewId],
    tools_require_preview: bool,
    forwarded_preview: Option<ToolRule>,
}

const fn feature(
    name: &'static str,
    tools: &'static [(SdableTool, ToolRule)],
    views: &'static [SessionViewId],
) -> SessionFeature {
    SessionFeature {
        name,
        tools,
        views,
        tools_require_preview: false,
        forwarded_preview: None,
    }
}

const FEATURES: &[SessionFeature] = {
    use SdableTool::*;
    use ToolRule::*;
    &[
        feature(
            "ContextAccess",
            &[
                (ListCapabilities, Always),
                (ReadContext, Ordinary),
                (ReadContextBatch, Ordinary),
            ],
            &[],
        ),
        feature(
            "Exploration",
            &[
                (ReadExploration, Explore),
                (SetWorkRelation, Explore),
                (ExperimentStart, Explore),
                (ExperimentUpdate, Explore),
                (ArtifactExtract, Explore),
                (ExperimentFinish, Explore),
                (RecordInsight, Explore),
                (CreateSpace, Explore),
                (ContinueSpace, Explore),
                (ConsultProfile, Explore),
                (AnswerConsultation, Explore),
                (OpenSpace, Explore),
            ],
            &[],
        ),
        feature(
            "SessionWorkspace",
            &[
                (CreateWorkspace, SessionWorkspace),
                (ReadWorkspace, SessionWorkspace),
            ],
            &[],
        ),
        feature(
            "Ideas",
            &[
                (ReadIdeas, CaptureIdeas),
                (CapturePoints, CaptureIdeas),
                (OrganizeIdeas, CaptureIdeas),
            ],
            &[SessionViewId::Ideas],
        ),
        feature(
            "HumanInteraction",
            &[
                (RequestUserInput, Ordinary),
                (RequestForm, Ordinary),
                (RequestUrl, Ordinary),
            ],
            &[],
        ),
        feature(
            "Plan",
            &[
                (CreateDefinitionPlan, Chat),
                (EditDefinitionPlan, ChangesOverview),
                (ListDefinitionPlans, ChangesOverview),
                (GetOpenspecDefinitionInstructions, ChangeDefinition),
                (ProposeDefinitionRevision, ChangeDefinition),
            ],
            &[SessionViewId::DefinitionPlan],
        ),
        feature(
            "Initiative",
            &[
                (CreateInitiativePlan, InitiativePlan),
                (LinkInitiativePlanMember, InitiativePlan),
                (SubmitInitiativePlan, InitiativePlan),
            ],
            &[],
        ),
        feature("Change", &[(CreateChange, ChangesOverview)], &[]),
        feature(
            "Principles",
            &[
                (CreatePrinciple, PrincipleProject),
                (ReadPrinciples, Principles),
                (UpdatePrinciple, Principles),
                (DeletePrinciple, Principles),
            ],
            &[],
        ),
        feature(
            "Guides",
            &[
                (ReadGuides, Guide),
                (CreateGuide, Guide),
                (UpdateGuide, Guide),
                (DeleteGuide, Guide),
                (RecordGuide, RecordGuideScope),
            ],
            &[],
        ),
        SessionFeature {
            tools_require_preview: true,
            ..feature(
                "ProjectServices",
                &[
                    (GetWorkspaceEnvironment, Settings),
                    (SetWorkspaceTargets, Settings),
                    (ListProjectServices, Settings),
                    (CreateProjectService, Settings),
                    (UpdateProjectService, Settings),
                    (DeleteProjectService, Settings),
                    (ConnectProjectServiceDependency, Settings),
                    (DisconnectProjectServiceDependency, Settings),
                ],
                &[],
            )
        },
        feature(
            "AgentSettings",
            &[
                (ReadAgentSettings, Settings),
                (UpdateAgentIntents, Settings),
            ],
            &[],
        ),
        feature(
            "ChangeDelivery",
            &[
                (PrepareTerminalCapture, Running),
                (SubmitEvidence, Running),
                (BindEvidence, Running),
                (VerifyCandidate, Verify),
                (ReadReadyReceipt, ReadyQuery),
                (SubmitReadyRequest, ReadySubmit),
                (ReportBlocker, RunningReady),
            ],
            &[],
        ),
        SessionFeature {
            tools_require_preview: true,
            forwarded_preview: Some(RunningReady),
            ..feature(
                "Preview",
                &[
                    (ReadPreviewRuntime, RunningReady),
                    (StartPreviewRuntime, RunningReady),
                    (StopPreviewRuntime, RunningReady),
                    (ReadPreviewServices, RunningReady),
                    (ConnectPreview, RunningReady),
                    (DisconnectPreview, RunningReady),
                    (PreviewComputer, RunningReady),
                    (PreviewCapture, RunningReady),
                ],
                &[],
            )
        },
        feature(
            "Subagents",
            &[
                (CreateSubagent, Delegation),
                (ListSubagents, Delegation),
                (MessageSubagent, Delegation),
                (FollowupSubagent, Delegation),
                (WaitSubagents, Delegation),
                (StopSubagent, Delegation),
                (MessageParent, Parent),
            ],
            &[SessionViewId::Subsessions],
        ),
        feature("EvidenceReview", &[(SubmitEvidenceReview, Review)], &[]),
    ]
};

fn validate(features: &[SessionFeature]) -> Result<(), ErrorInput> {
    let mut names = BTreeSet::new();
    let mut tools = BTreeMap::new();
    let mut views = BTreeSet::new();
    let mut forwarded = None;
    for feature in features {
        if !names.insert(feature.name) {
            return Err(ErrorInput::message(format!(
                "Duplicate SessionFeature: {}",
                feature.name
            )));
        }
        if let Some(rule) = feature.forwarded_preview {
            let condition = (rule, feature.tools_require_preview);
            if forwarded
                .replace(condition)
                .is_some_and(|previous| previous != condition)
            {
                return Err(ErrorInput::message(format!(
                    "Conflicting Preview catalog definition in {}",
                    feature.name
                )));
            }
        }
        for &(tool, rule) in feature.tools {
            let condition = (rule, feature.tools_require_preview);
            if tools
                .insert(tool.as_str(), condition)
                .is_some_and(|old| old != condition)
            {
                return Err(ErrorInput::message(format!(
                    "Conflicting tool definition for {tool} in {}",
                    feature.name
                )));
            }
        }
        views.extend(feature.views.iter().copied());
    }
    if forwarded.is_none() {
        return Err(ErrorInput::message(
            "No SessionFeature declares the forwarded Preview catalogs",
        ));
    }
    for tool in SdableTool::ALL {
        if !tools.contains_key(tool.as_str()) {
            return Err(ErrorInput::message(format!(
                "No SessionFeature declares tool {tool}"
            )));
        }
    }
    for view in SessionViewId::ALL {
        if !views.contains(&view) {
            return Err(ErrorInput::message(format!(
                "No SessionFeature declares view {view:?}"
            )));
        }
    }
    Ok(())
}

fn features() -> Result<&'static [SessionFeature], ErrorInput> {
    static VALID: OnceLock<Result<(), ErrorInput>> = OnceLock::new();
    VALID
        .get_or_init(|| validate(FEATURES))
        .as_ref()
        .map_err(Clone::clone)?;
    Ok(FEATURES)
}

fn forwarded_tools() -> Result<&'static [ToolName], ErrorInput> {
    static TOOLS: OnceLock<Result<Vec<ToolName>, ErrorInput>> = OnceLock::new();
    TOOLS
        .get_or_init(|| {
            let mut names: BTreeSet<_> = SdableTool::ALL
                .iter()
                .copied()
                .map(ToolName::from)
                .collect();
            let mut tools = Vec::new();
            let browser = crate::preview_browser::tools()
                .into_iter()
                .map(|tool| ToolName::preview_browser(&tool.name));
            let native = crate::native_preview::capabilities::tools()
                .into_iter()
                .map(|tool| ToolName::preview_native(&tool.name));
            for name in browser.chain(native) {
                let name = name?;
                if !names.insert(name.clone()) {
                    return Err(ErrorInput::message(format!(
                        "Conflicting Preview tool identity: {name}"
                    )));
                }
                tools.push(name);
            }
            Ok(tools)
        })
        .as_deref()
        .map_err(Clone::clone)
}

fn validate_scope(session: &AgentSession) -> Result<(), ErrorInput> {
    if let Some(subject) = &session.subject
        && !session.is_legacy()
    {
        let valid = matches!(
            (session.session_space, subject),
            (Some(SessionSpace::Changes), SessionSubject::Change { .. })
                | (Some(SessionSpace::Specs), SessionSubject::Spec { .. })
                | (
                    Some(SessionSpace::Principles),
                    SessionSubject::Principle { .. }
                )
        );
        if !valid {
            return Err(ErrorInput::message(
                "Session space and subject are inconsistent",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn resolve_tools(
    session: &AgentSession,
    stage: Option<Stage>,
    facts: ToolFacts,
) -> Result<Vec<ToolName>, ErrorInput> {
    resolve_surface(session, stage, facts).map(|surface| surface.tools)
}

pub(crate) fn resolve_surface(
    session: &AgentSession,
    stage: Option<Stage>,
    facts: ToolFacts,
) -> Result<ResolvedSurface, ErrorInput> {
    if !session.is_legacy() && session.change_id().is_some() != stage.is_some() {
        return Err(ErrorInput::message(
            "Session Change and authority stage are inconsistent",
        ));
    }
    validate_scope(session)?;
    let declarations = features()?;
    if session.is_legacy() {
        return Ok(ResolvedSurface::default());
    }
    let env = Environment {
        session,
        stage,
        facts,
        profile: for_session(session),
    };
    select_surface(declarations, &env)
}

#[cfg(test)]
fn select_tools(
    declarations: &[SessionFeature],
    env: &Environment<'_>,
) -> Result<Vec<ToolName>, ErrorInput> {
    select_surface(declarations, env).map(|surface| surface.tools)
}

fn select_surface(
    declarations: &[SessionFeature],
    env: &Environment<'_>,
) -> Result<ResolvedSurface, ErrorInput> {
    let mut seen = BTreeSet::new();
    let mut tools = Vec::new();
    let mut features = Vec::new();
    for feature in declarations {
        if feature.tools_require_preview && !env.facts.preview_enabled {
            continue;
        }
        let mut contributed = false;
        for &(tool, rule) in feature.tools {
            if env.matches(rule) && seen.insert(tool.as_str()) {
                tools.push(tool.into());
                contributed = true;
            }
        }
        if feature
            .forwarded_preview
            .is_some_and(|rule| env.matches(rule))
        {
            for name in forwarded_tools()? {
                if seen.insert(name.as_str()) {
                    tools.push(name.clone());
                }
            }
            contributed = true;
        }
        if contributed {
            features.push(feature.name);
        }
    }
    Ok(ResolvedSurface { tools, features })
}

pub(crate) fn resolve_views(session: &AgentSession) -> Result<Vec<SessionViewId>, ErrorInput> {
    validate_scope(session)?;
    if session.is_legacy() {
        return Ok(Vec::new());
    }
    let env = Environment {
        session,
        stage: None,
        facts: ToolFacts::default(),
        profile: for_session(session),
    };
    Ok(select_views(features()?, &env))
}

fn select_views(declarations: &[SessionFeature], env: &Environment<'_>) -> Vec<SessionViewId> {
    let mut views = Vec::new();
    for feature in declarations {
        if feature.views.is_empty() {
            continue;
        }
        let enabled = feature.tools.iter().any(|(_, rule)| env.matches(*rule));
        if !enabled {
            continue;
        }
        for view in feature.views {
            if !views.contains(view) {
                views.push(*view);
            }
        }
    }
    views
}

#[cfg(test)]
mod tests;
