use super::*;
use crate::commands::definition_materials::DefinitionSteps;
use sdable_core::action::{ActionExecutionId, ActionStep, ActionStepStatus};

pub(super) struct SaveSteps<'a> {
    app: &'a tauri::AppHandle,
    action: &'a str,
    legacy: bool,
    owner: control_plane::change::DefinitionProgressOwner<'a>,
}
impl<'a> SaveSteps<'a> {
    pub(super) fn new(
        app: &'a tauri::AppHandle,
        action: &'a str,
        owner: control_plane::change::DefinitionProgressOwner<'a>,
    ) -> Result<Self, ErrorInput> {
        let state = app.state::<RegistryState>();
        let id = ActionExecutionId::from(action.to_owned());
        let snapshot = state.change.persisted_action_snapshot_with_continuation(
            owner.project,
            &ActionReadScope::Execution(id.clone()),
            owner.permit,
        )?;
        let execution = snapshot
            .execution(&id)
            .ok_or("Definition execution unavailable")?;
        sdable_core::action::definition_plan::validate(&execution.steps)
            .map_err(ErrorInput::message)?;
        Ok(Self {
            app,
            action,
            legacy: sdable_core::action::definition_plan::is_legacy(&execution.steps),
            owner,
        })
    }
    fn phase(
        &self,
        key: &str,
        status: ActionStepStatus,
        detail: Option<String>,
    ) -> Result<(), ErrorInput> {
        let state = self.app.state::<RegistryState>();
        let id = ActionExecutionId::from(self.action.to_owned());
        let snapshot = state.change.persisted_action_snapshot_with_continuation(
            self.owner.project,
            &ActionReadScope::Execution(id.clone()),
            self.owner.permit,
        )?;
        let execution = snapshot
            .execution(&id)
            .ok_or("Definition execution unavailable")?;
        if execution.steps.iter().any(|step| {
            step.key == key
                && matches!(
                    step.status,
                    ActionStepStatus::Completed | ActionStepStatus::Skipped
                )
        }) {
            return Ok(());
        }
        if !matches!(
            (key, status),
            (
                "prepareWorkspace",
                ActionStepStatus::Active | ActionStepStatus::Completed
            ) | ("finish", ActionStepStatus::Active)
                | ("writeSpecs", ActionStepStatus::Skipped)
        ) {
            return Err("Unknown Definition material phase".into());
        }
        let receipt = state.change.definition_step_fact_with_owner(
            self.action,
            key,
            status,
            detail,
            None,
            Some(self.owner),
        )?;
        let _ = self.app.emit("sdable-action-execution-progress", &receipt);
        Ok(())
    }
}
impl DefinitionSteps for SaveSteps<'_> {
    fn run<T>(
        &self,
        key: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        execute_definition_step(self.app, self.action, key, self.owner, work)
    }
    fn begin(&self, key: &str) -> Result<(), ErrorInput> {
        self.phase(key, ActionStepStatus::Active, None)
    }
    fn end(&self, key: &str) -> Result<(), ErrorInput> {
        self.phase(key, ActionStepStatus::Completed, None)
    }
    fn skip(&self, key: &str, reason: &str) -> Result<(), ErrorInput> {
        self.phase(key, ActionStepStatus::Skipped, Some(reason.into()))
    }
    fn group<T>(
        &self,
        key: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        if self.legacy {
            work()
        } else {
            self.run(key, work)
        }
    }
    fn children(&self, parent: &str, children: Vec<ActionStep>) -> Result<(), ErrorInput> {
        if !self.legacy {
            let receipt = self
                .app
                .state::<RegistryState>()
                .change
                .admit_definition_children_with_owner(
                    self.action,
                    parent,
                    children,
                    Some(self.owner),
                )?;
            let _ = self.app.emit("sdable-action-execution-progress", &receipt);
        }
        Ok(())
    }
    fn child<T>(
        &self,
        parent: &str,
        key: &str,
        label: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        if self.legacy {
            return work();
        }
        self.children(
            parent,
            vec![ActionStep {
                key: key.into(),
                label: Some(label.into()),
                depends_on: Some(vec![]),
                ..Default::default()
            }],
        )?;
        self.run(key, work)
    }
}
