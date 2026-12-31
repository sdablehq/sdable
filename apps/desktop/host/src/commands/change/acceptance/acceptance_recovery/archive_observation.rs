use sdable_core::acceptance::{AcceptProgress, AcceptStep, AcceptStepState};
use sdable_core::error::ErrorInput;
use std::path::{Component, Path};

pub(super) fn verify_interrupted_archive_basis(
    progress: &AcceptProgress,
    workspace: &Path,
    name: Option<&str>,
    verify_original: impl FnOnce() -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    let interrupted = progress
        .step(AcceptStep::ArchiveOpenSpec)
        .is_some_and(|step| {
            matches!(
                step.state,
                AcceptStepState::Active | AcceptStepState::Failed
            )
        });
    if !interrupted {
        return Ok(());
    }
    let name = name.ok_or("Interrupted archive has no OpenSpec identity")?;
    if !matches!(
        Path::new(name).components().collect::<Vec<_>>().as_slice(),
        [Component::Normal(_)]
    ) {
        return Err("Interrupted archive has an invalid OpenSpec identity".into());
    }
    if workspace
        .join("openspec/changes")
        .join(name)
        .try_exists()
        .map_err(ErrorInput::source)?
    {
        verify_original()?;
    }
    Ok(())
}
