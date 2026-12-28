//! Interactive Tauri fixture. Never load a project or use a shared browser profile.
// Cargo examples need the same common-controls v6 manifest as the lib harness.
#[cfg(all(windows, target_env = "msvc"))]
#[link(name = "resource")]
unsafe extern "C" {}

#[cfg(windows)]
fn main() {
    assert!(cfg!(debug_assertions));
    let profile = std::path::PathBuf::from(std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").unwrap());
    assert!(profile.is_absolute() && profile.file_name().unwrap() == "probe-webview");
    let app = tauri::Builder::default();
    let app = {
        let port: u16 = std::env::var("TAURI_WEBDRIVER_PORT")
            .expect("an explicit test port")
            .parse()
            .unwrap();
        assert!(port > 1024);
        app.plugin(tauri_plugin_wdio_webdriver::init())
    };
    app.run(tauri::generate_context!(
        "test-support/windows-preview/tauri.conf.json"
    ))
    .expect("Windows Preview fixture");
}

#[cfg(not(windows))]
fn main() {}
