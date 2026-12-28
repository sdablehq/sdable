//! Interactive Tauri fixture. Never load a project or use a shared browser profile.
// Cargo examples need the same common-controls v6 manifest as the lib harness.
#[cfg(all(windows, target_env = "msvc"))]
#[link(name = "resource")]
unsafe extern "C" {}

#[cfg(windows)]
mod preview {
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../previews/tauri/integration/src/managed_preview.rs.in"));
}

#[cfg(windows)]
fn main() {
    assert!(cfg!(debug_assertions));
    let profile = std::path::PathBuf::from(std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").unwrap());
    assert!(profile.is_absolute() && profile.file_name().unwrap() == "probe-webview");
    let app = preview::configure(tauri::Builder::default());
    app.run(tauri::generate_context!(
        "test-support/windows-preview/tauri.conf.json"
    ))
    .expect("Windows Preview fixture");
}

#[cfg(not(windows))]
fn main() {}
