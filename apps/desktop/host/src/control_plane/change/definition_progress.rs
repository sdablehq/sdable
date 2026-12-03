use super::*;
use sdable_core::action::{
    ActionExecution, ActionExecutionId, ActionKey, ActionStep, ActionStepStatus,
};

#[derive(Clone, Copy)]
pub(crate) struct DefinitionProgressOwner<'a> {
    pub(crate) project: &'a ProjectId,
    pub(crate) permit: &'a crate::control_plane::project_handle::ProjectContinuation,
}

impl ChangeController {
    #[cfg(test)]
    pub(super) fn definition_step_fact(
        &self,
        id: &str,
        key: &str,
        status: ActionStepStatus,
        detail: Option<String>,
        diagnostic: Option<serde_json::Value>,
    ) -> Result<ActionExecution, ErrorInput> {
        self.definition_step_fact_with_owner(id, key, status, detail, diagnostic, None)
    }
    pub(crate) fn definition_step_fact_with_owner(
        &self,
        id: &str,
        key: &str,
        status: ActionStepStatus,
        detail: Option<String>,
        diagnostic: Option<serde_json::Value>,
        owner: Option<DefinitionProgressOwner<'_>>,
    ) -> Result<ActionExecution, ErrorInput> {
        let id = ActionExecutionId::from(id.to_owned());
        let project = match owner {
            Some(owner) => owner.project.clone(),
            None => self.action_project(&id)?,
        };
        let update = |action: &mut ActionExecution| {
            if action.kind != ActionKey::DefineChange
                || action.status != sdable_core::action::ActionStatus::Active
            {
                return Err("Definition step requires its explicitly active execution".into());
            }
            sdable_core::action::progress::observe_fact(
                &mut action.steps,
                key,
                status,
                crate::control_plane::now_ms()?,
                detail,
                diagnostic,
                None,
                None,
            )?;
            Ok(())
        };
        match owner {
            Some(owner) => self.update_action_with_continuation(
                &project,
                &id,
                None,
                crate::control_plane::now_ms()?,
                owner.permit,
                update,
            ),
            None => {
                self.update_action(&project, &id, None, crate::control_plane::now_ms()?, update)
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn admit_definition_children(
        &self,
        id: &str,
        parent: &str,
        children: Vec<ActionStep>,
    ) -> Result<ActionExecution, ErrorInput> {
        self.admit_definition_children_with_owner(id, parent, children, None)
    }
    pub(crate) fn admit_definition_children_with_owner(
        &self,
        id: &str,
        parent: &str,
        children: Vec<ActionStep>,
        owner: Option<DefinitionProgressOwner<'_>>,
    ) -> Result<ActionExecution, ErrorInput> {
        let id = ActionExecutionId::from(id.to_owned());
        let project = match owner {
            Some(owner) => owner.project.clone(),
            None => self.action_project(&id)?,
        };
        let update = |action: &mut ActionExecution| {
            if action.kind != ActionKey::DefineChange
                || action.status != sdable_core::action::ActionStatus::Active
            {
                return Err("Definition child admission requires its active owner".into());
            }
            action.steps =
                sdable_core::action::progress::admit_children(&action.steps, parent, children)?;
            Ok(())
        };
        match owner {
            Some(owner) => self.update_action_with_continuation(
                &project,
                &id,
                None,
                crate::control_plane::now_ms()?,
                owner.permit,
                update,
            ),
            None => {
                self.update_action(&project, &id, None, crate::control_plane::now_ms()?, update)
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn run_definition_step<T>(
        &self,
        id: &str,
        key: &str,
        execute: impl FnOnce() -> Result<T, ErrorInput>,
        observe: impl FnMut(&ActionExecution),
    ) -> Result<T, ErrorInput> {
        self.run_definition_step_with_owner(id, key, execute, observe, None)
    }
    pub(crate) fn run_definition_step_with_owner<T>(
        &self,
        id: &str,
        key: &str,
        execute: impl FnOnce() -> Result<T, ErrorInput>,
        mut observe: impl FnMut(&ActionExecution),
        owner: Option<DefinitionProgressOwner<'_>>,
    ) -> Result<T, ErrorInput> {
        let current = {
            let action_id = ActionExecutionId::from(id.to_owned());
            let actions = match owner {
                Some(owner) => self.persisted_action_snapshot_with_continuation(
                    owner.project,
                    &ActionReadScope::Execution(action_id.clone()),
                    owner.permit,
                )?,
                None => {
                    let project = self.action_project(&action_id)?;
                    self.action_snapshot(&project, &ActionReadScope::Execution(action_id.clone()))?
                }
            };
            actions
                .execution(&action_id)
                .cloned()
                .ok_or("Definition execution unavailable")?
        };
        let terminal_step = current.steps.iter().any(|step| {
            step.key == key
                && matches!(
                    step.status,
                    ActionStepStatus::Completed | ActionStepStatus::Skipped
                )
        });
        if terminal_step {
            if current.status != sdable_core::action::ActionStatus::Active {
                return Err("Definition step requires its explicitly active execution".into());
            }
        } else {
            observe(&self.definition_step_fact_with_owner(
                id,
                key,
                ActionStepStatus::Active,
                None,
                None,
                owner,
            )?);
        }
        let result =
            crate::response::unwind::sync("definitionStep", std::panic::AssertUnwindSafe(execute))
                .map_err(ErrorInput::from)
                .and_then(|result| result);
        match result {
            Ok(value) => {
                if !terminal_step {
                    observe(&self.definition_step_fact_with_owner(
                        id,
                        key,
                        ActionStepStatus::Completed,
                        None,
                        None,
                        owner,
                    )?);
                }
                Ok(value)
            }
            Err(mut error) => {
                let scoped =
                    sdable_core::error::ErrorScope::named("defineChangeFailed").capture(error);
                error = scoped.clone().into();
                if !terminal_step {
                    match self.definition_step_fact_with_owner(
                        id,
                        key,
                        ActionStepStatus::Failed,
                        Some(scoped.technical_detail.clone()),
                        Some(crate::response::diagnostic("defineChangeFailed", scoped)),
                        owner,
                    ) {
                        Ok(receipt) => observe(&receipt),
                        Err(handling) => {
                            error = ErrorInput::combined(
                                "Definition step result could not be recorded",
                                vec![error, handling],
                            )
                        }
                    }
                }
                Err(error)
            }
        }
    }
}
