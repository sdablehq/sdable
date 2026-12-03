use super::*;
use crate::control_plane::session_realtime::{DefinitionMaterialCause, publish_plan_generation};
use sdable_core::session::{AgentSession, SessionId};

type Scope = (ProjectId, SessionId);

pub(in crate::commands) fn is_generating(
    state: &RegistryState,
    project: &ProjectId,
    session: &SessionId,
) -> Result<bool, ErrorInput> {
    let registry = state
        .execution_registry
        .lock()
        .map_err(|_| "execution registry lock poisoned")?;
    Ok(registry
        .project_plan_generations
        .contains_key(&(project.clone(), session.clone())))
}

pub(in crate::commands) fn observe_submission<'a>(
    state: &'a RegistryState,
    session: &'a AgentSession,
) -> Result<impl Drop + 'a, ErrorInput> {
    Generation::start(
        &state.execution_registry,
        (session.project_id.clone(), session.id.clone()),
        move || publish_plan_generation(state, session, DefinitionMaterialCause::PlanGeneration),
    )
}

struct Generation<'a, F: Fn()> {
    registry: &'a Mutex<crate::ExecutionRegistry>,
    scope: Scope,
    notify: F,
}

impl<'a, F: Fn()> Generation<'a, F> {
    fn start(
        registry: &'a Mutex<crate::ExecutionRegistry>,
        scope: Scope,
        notify: F,
    ) -> Result<Self, ErrorInput> {
        let first = {
            let mut registry = registry
                .lock()
                .map_err(|_| "execution registry lock poisoned")?;
            let count = registry
                .project_plan_generations
                .entry(scope.clone())
                .or_default();
            *count += 1;
            *count == 1
        };
        if first {
            notify();
        }
        Ok(Self {
            registry,
            scope,
            notify,
        })
    }
}

impl<F: Fn()> Drop for Generation<'_, F> {
    fn drop(&mut self) {
        {
            let mut registry = self
                .registry
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let Some(count) = registry.project_plan_generations.get_mut(&self.scope) else {
                return;
            };
            *count -= 1;
            if *count != 0 {
                return;
            }
            registry.project_plan_generations.remove(&self.scope);
        }
        (self.notify)();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_generation_publishes_settlement_only_after_the_last_owner() {
        let registry = Mutex::new(crate::ExecutionRegistry::default());
        let scope = (
            ProjectId::from("project".to_owned()),
            SessionId::from("source".to_owned()),
        );
        let seen = std::cell::RefCell::new(Vec::new());
        let notify = || {
            seen.borrow_mut().push(
                registry
                    .lock()
                    .unwrap()
                    .project_plan_generations
                    .contains_key(&scope),
            )
        };
        let request = crate::agents::ToolRequestCancellation::default();
        let first = Generation::start(&registry, scope.clone(), notify).unwrap();
        let cancel = || {
            let _overlap = Generation::start(&registry, scope.clone(), notify).unwrap();
            request.cancel();
            request.check()
        };
        assert!(cancel().is_err());
        assert_eq!(&*seen.borrow(), &[true]);
        drop(first);
        assert_eq!(&*seen.borrow(), &[true, false]);
    }
}
