pub(crate) mod apps;
pub(crate) mod inspection;
pub(crate) mod runtime;

pub fn run_manifest_if_requested() -> Option<i32> {
    if std::env::args_os().nth(1).as_deref()
        != Some(std::ffi::OsStr::new("--sdable-storage-manifest"))
    {
        return None;
    }
    let manifest = serde_json::json!({
        "manifestVersion": 1,
        "release": env!("CARGO_PKG_VERSION"),
        "application": [
            crate::application_storage::format_manifest(),
            crate::resource_owner::format_manifest(),
            crate::attempt_runtime_removal::format_manifest(),
            crate::preview_bundle::installation_format_manifest()
        ],
        "core": sdable_core::storage_compatibility::compatibility_manifest()
    });
    println!("{manifest}");
    Some(0)
}
