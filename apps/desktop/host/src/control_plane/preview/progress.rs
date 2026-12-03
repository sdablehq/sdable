use sdable_core::{error::ErrorInput, runtime::AttemptServiceBinding};

use crate::control_plane::domain_progress::DomainProgressReceiver;

#[expect(
    clippy::disallowed_methods,
    reason = "Preview startup owns the actual Tilt producer; its admitted caller receives and waits for the real result task."
)]
pub(crate) fn start(
    spec: crate::workspace_tilt::RunSpec,
    bundle_root: std::path::PathBuf,
    lifecycle: std::sync::Arc<crate::control_plane::preview::PreviewLifecycleLease>,
) -> (
    tauri::async_runtime::JoinHandle<Result<Vec<AttemptServiceBinding>, ErrorInput>>,
    DomainProgressReceiver<crate::workspace_tilt::Progress>,
) {
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    let task = tauri::async_runtime::spawn_blocking(move || {
        let _lifecycle = lifecycle;
        crate::workspace_tilt::start_with_progress(spec, &bundle_root, move |event| {
            let _ = sender.send(event);
        })
    });
    (task, DomainProgressReceiver::new(receiver))
}
