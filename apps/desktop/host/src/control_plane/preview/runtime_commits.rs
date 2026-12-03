use super::*;
use sdable_core::runtime::AttemptServiceBinding;

impl PreviewController {
    pub(crate) fn record_runtime_observation(
        &self,
        expected: &AttemptServiceBinding,
        observed: &AttemptServiceBinding,
    ) -> Result<(Option<AttemptServiceBinding>, bool), ErrorInput> {
        let applied = self
            .with_runtime_observation(&expected.attempt_id, || {
                self.stores.update(&expected.project_id, |store| {
                    Ok(store.apply_runtime_observation(expected, observed))
                })
            })?
            .unwrap_or(false);
        let current = self
            .snapshot(&expected.project_id)?
            .binding(&expected.attempt_id, &expected.service_id);
        Ok((current, applied))
    }
}
