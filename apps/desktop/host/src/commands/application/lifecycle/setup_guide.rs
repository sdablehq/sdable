use super::*;

#[tauri::command(root = "crate")]
pub fn get_setup_guide_preferences(
    state: State<'_, RegistryState>,
) -> Result<sdable_core::preferences::SetupGuidePreferences, crate::response::CommandError> {
    crate::command_error_scope!("get_setup_guide_preferences", {
        let preferences = state.preferences.lock()?;
        Ok(preferences.setup_guide())
    })
}

#[tauri::command(root = "crate")]
pub fn set_global_setup_guide_completed(
    state: State<'_, RegistryState>,
    completed: bool,
) -> Result<sdable_core::preferences::SetupGuidePreferences, crate::response::CommandError> {
    crate::command_error_scope!("set_global_setup_guide_completed", {
        let mut preferences = state.preferences.lock()?;
        let mut next = preferences.clone();
        let result = next.set_setup_guide_completed_global(completed);
        preferences.commit(next)?;
        Ok(result)
    })
}
