
use crate::error::ErrorInput;
use crate::{
    ProjectId,
    authority::{ChangeId, ExecutionPreflight},
    change_runtime::ChangeRuntime,
    session::SessionId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeContextPhase {
    Received,
    Loaded,
    Planned,
    Prepared,
    Executing,
    Settling,
    Completed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeCommandMeta {
    pub command_id: String,
    pub phase: ChangeContextPhase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeScope {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChangeFacts {
    pub runtime: ChangeRuntime,
    pub preflight: Option<ExecutionPreflight>,
}

#[derive(Debug, Clone, Default)]
pub struct ChangeEnvironment {
    pub host_ready: bool,
    pub execution_session: Option<ExecutionSessionDisposition>,
}

#[derive(Debug, Clone)]
pub enum ExecutionSessionDisposition {
    Create,
    Blocked(ErrorInput),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectState {
    Planned,
    Applied,
    Compensated,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeEffect {
    pub key: String,
    pub state: EffectState,
    pub detail: Option<String>,
}

pub trait ChangeAction {
    type Input;
    type State: Default;
    type Output;
}

#[derive(Debug)]
pub struct ChangeContext<A: ChangeAction> {
    pub meta: ChangeCommandMeta,
    pub request: A::Input,
    pub scope: ChangeScope,
    pub facts: Option<ChangeFacts>,
    pub environment: ChangeEnvironment,
    pub action: A::State,
    pub effects: Vec<ChangeEffect>,
    pub outcome: Option<Result<A::Output, ErrorInput>>,
}

impl<A: ChangeAction> ChangeContext<A> {
    pub fn new(command_id: String, request: A::Input, scope: ChangeScope) -> Self {
        Self {
            meta: ChangeCommandMeta {
                command_id,
                phase: ChangeContextPhase::Received,
            },
            request,
            scope,
            facts: None,
            environment: ChangeEnvironment::default(),
            action: A::State::default(),
            effects: Vec::new(),
            outcome: None,
        }
    }

    pub fn advance(&mut self, next: ChangeContextPhase) -> Result<(), String> {
        if next <= self.meta.phase {
            return Err(format!(
                "Change context phase cannot move from {:?} to {:?}",
                self.meta.phase, next
            ));
        }
        self.meta.phase = next;
        Ok(())
    }

    pub fn plan_effect(&mut self, key: impl Into<String>) {
        self.effects.push(ChangeEffect {
            key: key.into(),
            state: EffectState::Planned,
            detail: None,
        });
    }

    pub fn settle_effect(
        &mut self,
        key: &str,
        state: EffectState,
        detail: Option<String>,
    ) -> Result<(), String> {
        let effect = self
            .effects
            .iter_mut()
            .find(|effect| effect.key == key)
            .ok_or_else(|| format!("Change effect was not planned: {key}"))?;
        effect.state = state;
        effect.detail = detail;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    ApproveAndRun,
    Resume,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunInput {
    pub mode: RunMode,
    pub expected_revision: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunState {
    pub session_id: Option<SessionId>,
    pub attempt_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutput {
    pub change_revision: u64,
    pub session_id: SessionId,
}

pub struct RunAction;

impl ChangeAction for RunAction {
    type Input = RunInput;
    type State = RunState;
    type Output = RunOutput;
}

#[cfg(test)]
mod tests;
