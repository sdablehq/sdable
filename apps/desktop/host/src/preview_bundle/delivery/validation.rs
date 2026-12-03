use super::{PreviewBundleId, RemoteBundle};
use sdable_core::error::ErrorInput;
use std::path::Path;

pub(super) fn validate_staged_bundle(
    id: PreviewBundleId,
    bundle: &RemoteBundle,
    staging: &Path,
) -> Result<(), ErrorInput> {
    super::super::materials::validate(staging, id, &bundle.entry)?;
    super::super::service::validate_service_protocol(staging)?;
    Ok(())
}
