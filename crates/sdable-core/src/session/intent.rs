use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentIntent {
    Discuss,
    Draft,
    Execute,
    Review,
    /// Background role only. No user session trigger maps to this intent.
    Observe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentTrigger {
    ProjectAssistant,
    ChangesNewSession,
    ChangeNewSession,
    RefinePlan,
    DraftDefinition,
    ApproveAndRun,
    Run,
    Rerun,
    SpecsNewSession,
    PrinciplesNewSession,
    GuideNewSession,
    SettingsNewSession,
    EvidenceReview,
}

impl AgentTrigger {
    pub fn intent(self) -> AgentIntent {
        match self {
            Self::ProjectAssistant
            | Self::ChangesNewSession
            | Self::SpecsNewSession
            | Self::PrinciplesNewSession
            | Self::GuideNewSession
            | Self::SettingsNewSession => AgentIntent::Discuss,
            Self::ChangeNewSession | Self::RefinePlan | Self::DraftDefinition => AgentIntent::Draft,
            Self::ApproveAndRun | Self::Run | Self::Rerun => AgentIntent::Execute,
            Self::EvidenceReview => AgentIntent::Review,
        }
    }

    pub fn validate_scope(
        self,
        space: SessionSpace,
        subject: Option<&SessionSubject>,
    ) -> Result<(), String> {
        let valid = match self {
            Self::ProjectAssistant | Self::ChangesNewSession => {
                space == SessionSpace::Changes && subject.is_none()
            }
            Self::SpecsNewSession => space == SessionSpace::Specs,
            Self::PrinciplesNewSession => space == SessionSpace::Principles,
            Self::GuideNewSession => space == SessionSpace::Guide,
            Self::SettingsNewSession => space == SessionSpace::Settings,
            _ => {
                space == SessionSpace::Changes
                    && matches!(subject, Some(SessionSubject::Change { .. }))
            }
        };
        if valid {
            Ok(())
        } else {
            Err("Agent trigger does not match Session scope".into())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IntentPromptSnapshot {
    pub intent: AgentIntent,
    pub configuration_revision: u64,
    pub prompt: String,
    #[serde(deserialize_with = "deserialize_preference")]
    pub subagent_model_preference: Option<SubagentModelPreference>,
}

pub const SESSION_ROLE_REVISION_PREFIX: &str = "\n\nSession role contract revision: ";

pub fn with_session_role_revision(prompt: &str, revision: u32) -> String {
    format!("{prompt}{SESSION_ROLE_REVISION_PREFIX}{revision}")
}

pub fn session_role_revision(prompt: &str) -> Option<u32> {
    let (_, suffix) = prompt.rsplit_once(SESSION_ROLE_REVISION_PREFIX)?;
    if valid_role_revision(suffix) {
        suffix.parse().ok()
    } else {
        None
    }
}

pub fn strip_session_role_revision(prompt: &str) -> &str {
    prompt
        .rsplit_once(SESSION_ROLE_REVISION_PREFIX)
        .filter(|(_, suffix)| valid_role_revision(suffix))
        .map_or(prompt, |(base, _)| base)
}

fn valid_role_revision(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 10
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && !(value.len() > 1 && value.starts_with('0'))
}

pub fn review_prompt_is_bound(prompt: &str) -> bool {
    let prompt = strip_session_role_revision(prompt);
    let Some(suffix) = prompt.strip_prefix(crate::evidence::review::POLICY) else {
        return false;
    };
    suffix.is_empty()
        || suffix.strip_prefix("\n\n").is_some_and(|section| {
            section.starts_with(crate::session_context::HUMAN_GUIDANCE_PREFIX)
        })
}

fn deserialize_preference<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<SubagentModelPreference>, D::Error> {
    Option::deserialize(deserializer)
}

impl SessionStore {
    pub fn bind_intent(
        &mut self,
        id: &SessionId,
        trigger: AgentTrigger,
    ) -> Result<AgentSession, String> {
        let session = self.sessions.get(id).ok_or("Session is missing")?;
        if session.status == SessionStatus::Archived {
            return Err("Archived Session cannot acquire an activity identity".into());
        }
        trigger.validate_scope(
            session.session_space.ok_or("Legacy Session is read-only")?,
            session.subject.as_ref(),
        )?;
        if let Some(existing) = session.trigger {
            return if existing == trigger {
                Ok(session.clone())
            } else {
                Err("Session intent is immutable".into())
            };
        }
        if session.provider_session_id.is_some()
            || self.turns.values().any(|turn| &turn.session_id == id)
            || self
                .anchors
                .get(id)
                .is_some_and(|anchors| !anchors.is_empty())
        {
            return Err("Historical Session has no activity identity; open a new Session".into());
        }
        let session = self.sessions.get_mut(id).expect("checked Session");
        session.trigger = Some(trigger);
        Ok(session.clone())
    }

    pub fn bind_turn_intent(
        &mut self,
        id: &TurnId,
        snapshot: IntentPromptSnapshot,
    ) -> Result<(), String> {
        let turn = self.turns.get(id).ok_or("Turn is missing")?;
        if snapshot.intent == AgentIntent::Review && !review_prompt_is_bound(&snapshot.prompt) {
            return Err("Review policy is owned by Core".into());
        }
        let owner = self
            .sessions
            .get(&turn.session_id)
            .ok_or("Session is missing")?;
        if owner.trigger.map(AgentTrigger::intent) != Some(snapshot.intent) {
            return Err("Turn intent does not match its Session".into());
        }
        if let Some(existing) = &turn.intent_snapshot {
            return if existing == &snapshot {
                Ok(())
            } else {
                Err("Turn intent snapshot is immutable".into())
            };
        }
        if turn.phase != AgentTurnPhase::Accepted {
            return Err("Turn already crossed admission".into());
        }
        self.turns
            .get_mut(id)
            .expect("checked Turn")
            .intent_snapshot = Some(snapshot);
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../quality/cases/rust/sdable-core/session/intent/tests.rs"]
mod tests;
