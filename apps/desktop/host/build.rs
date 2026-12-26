#[path = "src/agents/tool_contract.rs"]
mod tool_contract;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/process_observation/bridge.c");
        cc::Build::new()
            .file("src/process_observation/bridge.c")
            .compile("sdable_process_observation");
        println!("cargo:rerun-if-changed=src/app_bootstrap/window_controls.m");
        cc::Build::new()
            .file("src/app_bootstrap/window_controls.m")
            .flag("-fobjc-arc")
            .compile("sdable_window_controls");
        println!("cargo:rustc-link-lib=framework=AppKit");
        // handy-recorder 0.1.2 references CoreAudio symbols introduced in macOS 14.2.
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,CoreAudio");
    }
    println!("cargo:rerun-if-changed=src/agents/tool_contract.rs");
    println!("cargo:rerun-if-changed=../src/types/toolNames.generated.ts");
    let generated = std::fs::read_to_string("../src/types/toolNames.generated.ts")
        .expect("Run node scripts/generate-tool-types.ts --write");
    assert!(
        generated.starts_with(&tool_contract::typescript()),
        "Tool types are stale: run node scripts/generate-tool-types.ts --write and complete all tool labels"
    );
    println!("cargo:rerun-if-env-changed=SDABLE_APPLICATION_CONFIGURATION_FILE");
    let configuration = std::env::var_os("SDABLE_APPLICATION_CONFIGURATION_FILE")
        .expect("Use a supported Sdable build entry: application configuration input is required");
    let configuration = std::path::PathBuf::from(configuration);
    assert!(
        configuration.is_file(),
        "Application configuration input must be a complete generated file"
    );
    println!("cargo:rerun-if-changed={}", configuration.display());
    let output =
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo output directory"));
    std::fs::copy(configuration, output.join("application-configuration.json"))
        .expect("Could not embed the application configuration input");
    tauri_build::build();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // Tauri passes resource.lib only to binary targets. Cargo's lib test
        // harness also loads the dialog APIs and needs the same v6 manifest.
        let resource = output.join("resource.lib");
        assert!(resource.is_file(), "Missing Tauri desktop resources");
        println!("cargo:rustc-link-search=native={}", output.display());
    }
}
