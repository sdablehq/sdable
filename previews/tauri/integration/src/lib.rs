use preview_integration_protocol::{
    PREVIEW_INTEGRATION_PROTOCOL_VERSION,
    PreviewIntegrationChange as TauriPreviewIntegrationChange, PreviewIntegrationMutation,
    PreviewIntegrationPlan as TauriPreviewIntegrationPlan, PreviewIntegrationRequest,
    PreviewIntegrationResponse,
};

const WDIO_INTEGRATION_VERSION: &str = "1.3.0";
mod builder_inspection;
pub mod project;

#[derive(Debug, Clone)]
struct IntegrationMutation {
    relative_path: String,
    previous_contents: Option<String>,
    contents: String,
    operation: &'static str,
    patch: String,
}

fn stable_revision(mutations: &[IntegrationMutation]) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for mutation in mutations {
        let before = mutation
            .previous_contents
            .as_deref()
            .unwrap_or("<new-file>");
        for byte in mutation
            .relative_path
            .bytes()
            .chain([0])
            .chain(before.bytes())
            .chain([0])
            .chain(mutation.contents.bytes())
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    format!("tauri-preview:{hash:016x}")
}

fn read_required(path: &std::path::Path, label: &str) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|error| format!("{label} is required at {}: {error}", path.display()))
}

fn managed_service_root(
    project_root: &std::path::Path,
    working_directory: &str,
) -> Result<std::path::PathBuf, String> {
    let service_root = project_root
        .join(working_directory)
        .canonicalize()
        .map_err(|error| format!("could not resolve service working directory: {error}"))?;
    if !service_root.starts_with(project_root) {
        return Err("service working directory resolves outside the managed project".into());
    }
    Ok(service_root)
}

fn ensure_managed_existing_path(
    project_root: &std::path::Path,
    path: &std::path::Path,
) -> Result<(), String> {
    let resolved = path
        .canonicalize()
        .map_err(|error| format!("could not resolve {}: {error}", path.display()))?;
    if !resolved.starts_with(project_root) {
        return Err(format!(
            "{} resolves outside the managed project",
            path.display()
        ));
    }
    Ok(())
}

fn pretty_json(value: &serde_json::Value) -> Result<String, String> {
    serde_json::to_string_pretty(value)
        .map(|contents| format!("{contents}\n"))
        .map_err(|error| error.to_string())
}

fn cargo_with_wdio(contents: &str) -> Result<String, String> {
    let dependency_keys = ["tauri-plugin-wdio", "tauri-plugin-wdio-webdriver"];
    let expected = format!("\"{WDIO_INTEGRATION_VERSION}\"");
    let assignments = contents
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with('#') {
                return None;
            }
            line.split_once('=')
                .map(|(key, value)| (key.trim(), value.trim()))
        })
        .collect::<Vec<_>>();
    for key in dependency_keys {
        if assignments
            .iter()
            .any(|(candidate, value)| *candidate == key && *value != expected)
        {
            return Err("existing WDIO Cargo dependencies use a different definition; update them manually before enabling Tauri Preview".into());
        }
    }
    let dependencies = dependency_keys
        .into_iter()
        .filter(|key| {
            !assignments
                .iter()
                .any(|(candidate, value)| candidate == key && *value == expected)
        })
        .map(|key| format!("{key} = {expected}"))
        .collect::<Vec<_>>();
    if dependencies.is_empty() {
        return Ok(contents.to_string());
    }
    let header = "[dependencies]";
    if let Some(offset) = contents.find(header) {
        let insert_at = offset + header.len();
        let mut next = contents.to_string();
        next.insert_str(insert_at, &format!("\n{}", dependencies.join("\n")));
        Ok(next)
    } else {
        Ok(format!(
            "{}\n\n{header}\n{}\n",
            contents.trim_end(),
            dependencies.join("\n")
        ))
    }
}

fn direct_rust_module_name(line: &str) -> Option<&str> {
    let line = line.trim();
    let declaration = [
        "mod ",
        "pub mod ",
        "pub(crate) mod ",
        "mod ",
        "pub(self) mod ",
    ]
    .into_iter()
    .find_map(|prefix| line.strip_prefix(prefix))?
    .strip_suffix(';')?
    .trim();
    (!declaration.is_empty()
        && declaration
            .chars()
            .all(|character| character == '_' || character.is_ascii_alphanumeric()))
    .then_some(declaration)
}

fn direct_rust_module_sources(
    project_root: &std::path::Path,
    entry_path: &std::path::Path,
    entry: &str,
) -> Result<Vec<String>, String> {
    let source_root = entry_path
        .parent()
        .ok_or_else(|| "Tauri Rust entry has no source directory".to_string())?;
    let mut sources = Vec::new();
    for module in entry.lines().filter_map(direct_rust_module_name) {
        let path = [
            source_root.join(format!("{module}.rs")),
            source_root.join(module).join("mod.rs"),
        ]
        .into_iter()
        .find(|path| path.is_file());
        let Some(path) = path else {
            continue;
        };
        ensure_managed_existing_path(project_root, &path)?;
        sources.push(read_required(&path, "Tauri Rust entry module")?);
    }
    Ok(sources)
}

fn rust_entry_with_wdio(
    contents: &str,
    direct_module_sources: &[String],
) -> Result<String, String> {
    let configured = "sdable_preview::configure(tauri::Builder::default())";
    let mut integration_sources =
        std::iter::once(contents).chain(direct_module_sources.iter().map(String::as_str));
    if builder_inspection::is_managed(contents, direct_module_sources) {
        return Ok(contents.to_string());
    }
    if integration_sources.any(|source| source.contains("sdable_preview")) {
        return Err(
            "the Rust entry already contains a different sdable_preview integration".into(),
        );
    }
    if contents.matches("tauri::Builder::default()").count() != 1 {
        return Err(
            "the Rust entry must contain exactly one tauri::Builder::default() expression".into(),
        );
    }
    Ok(format!(
        "mod sdable_preview;\n\n{}",
        contents.replacen("tauri::Builder::default()", configured, 1)
    ))
}

fn legacy_helper_source() -> String {
    r#"#[cfg(debug_assertions)]
fn managed_window_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    use tauri::Manager as _;

    let window_title = std::env::var("SDABLE_PREVIEW_WINDOW_TITLE")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let ready_title = window_title.clone();
    tauri::plugin::Builder::new("sdable-preview-window")
        .on_webview_ready(move |webview| {
            if let Some(title) = ready_title.as_deref() {
                let title = if webview.label() == "main" {
                    title.to_string()
                } else {
                    format!("{title} · {}", webview.label())
                };
                let _ = webview.window().set_title(&title);
            }
        })
        .on_event(move |app, event| {
            if window_title.is_some()
                && let tauri::RunEvent::WindowEvent { label, event, .. } = event
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                if let Some(window) = app.get_webview_window(label) {
                    let _ = window.hide();
                }
            }
        })
        .build()
}

#[cfg(debug_assertions)]
pub fn configure<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .plugin(tauri_plugin_wdio::init())
        .plugin(tauri_plugin_wdio_webdriver::init())
        .plugin(managed_window_plugin())
}

#[cfg(not(debug_assertions))]
pub fn configure<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
}
"#
    .to_string()
}

fn helper_source() -> String {
    include_str!("managed_preview.rs.in").to_owned()
}

fn json_with_permissions(contents: &str) -> Result<String, String> {
    let mut value: serde_json::Value = serde_json::from_str(contents)
        .map_err(|error| format!("capability file is not valid JSON: {error}"))?;
    let permissions = value
        .as_object_mut()
        .and_then(|object| object.get_mut("permissions"))
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| "capability file must contain a permissions array".to_string())?;
    for permission in [
        "wdio:default",
        "wdio-webdriver:default",
        "core:window:allow-hide",
        "core:window:allow-show",
        "core:window:allow-unminimize",
        "core:window:allow-set-focus",
        "core:app:allow-identifier",
        "core:path:allow-resolve-directory",
    ] {
        let default = match permission {
            "core:app:allow-identifier" => Some("core:app:default"),
            "core:path:allow-resolve-directory" => Some("core:path:default"),
            _ => None,
        };
        if default.is_some_and(|default| {
            permissions.iter().any(|value| {
                value.as_str() == Some("core:default") || value.as_str() == Some(default)
            })
        }) {
            continue;
        }
        if !permissions
            .iter()
            .any(|value| value.as_str() == Some(permission))
        {
            permissions.push(serde_json::Value::String(permission.into()));
        }
    }
    pretty_json(&value)
}

fn tauri_config_with_global_api(contents: &str) -> Result<String, String> {
    let mut value: serde_json::Value = serde_json::from_str(contents)
        .map_err(|error| format!("tauri.conf.json is not valid JSON: {error}"))?;
    let app = value
        .as_object_mut()
        .and_then(|object| object.get_mut("app"))
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| "tauri.conf.json must contain an app object".to_string())?;
    app.insert("withGlobalTauri".into(), serde_json::Value::Bool(true));
    pretty_json(&value)
}

fn package_with_wdio(contents: &str) -> Result<String, String> {
    let mut value: serde_json::Value = serde_json::from_str(contents)
        .map_err(|error| format!("package.json is not valid JSON: {error}"))?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| "package.json must contain an object".to_string())?;
    let dependencies = object
        .entry("devDependencies")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or_else(|| "package.json devDependencies must be an object".to_string())?;
    match dependencies
        .get("@wdio/tauri-plugin")
        .and_then(serde_json::Value::as_str)
    {
        Some(version) if version != WDIO_INTEGRATION_VERSION => {
            return Err(format!(
                "@wdio/tauri-plugin is already pinned to {version}; align it manually before enabling Tauri Preview"
            ));
        }
        Some(_) => {}
        None => {
            dependencies.insert(
                "@wdio/tauri-plugin".into(),
                serde_json::Value::String(WDIO_INTEGRATION_VERSION.into()),
            );
        }
    }
    pretty_json(&value)
}

fn frontend_with_wdio(contents: &str) -> String {
    if contents.contains("@wdio/tauri-plugin") {
        contents.to_string()
    } else {
        format!("import \"@wdio/tauri-plugin\";\n{contents}")
    }
}

fn push_mutation(
    mutations: &mut Vec<IntegrationMutation>,
    root: &std::path::Path,
    path: std::path::PathBuf,
    before: Option<String>,
    contents: String,
    patch: impl Into<String>,
) {
    if before.as_deref() == Some(contents.as_str()) {
        return;
    }
    if path
        .extension()
        .is_some_and(|extension| extension == "json")
        && let Some(before) = before.as_deref()
        && let (Ok(old), Ok(new)) = (
            serde_json::from_str::<serde_json::Value>(before),
            serde_json::from_str::<serde_json::Value>(&contents),
        )
        && old == new
    {
        return;
    }
    let operation = if before.is_some() { "modify" } else { "create" };
    let relative_path = path
        .strip_prefix(root)
        .unwrap_or(&path)
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/");
    mutations.push(IntegrationMutation {
        relative_path,
        previous_contents: before,
        contents,
        operation,
        patch: patch.into(),
    });
}

#[cfg(test)]
fn build_tauri_integration(
    project_root: &std::path::Path,
    working_directory: &str,
) -> Result<(TauriPreviewIntegrationPlan, Vec<IntegrationMutation>), String> {
    let request = PreviewIntegrationRequest {
        protocol_version: PREVIEW_INTEGRATION_PROTOCOL_VERSION,
        project_root: project_root.to_path_buf(),
        working_directory: working_directory.into(),
    };
    build_project_integration(project::resolve(
        &request,
        &project::ProjectOptions::default(),
    )?)
}

fn build_project_integration(
    project: project::TauriProject,
) -> Result<(TauriPreviewIntegrationPlan, Vec<IntegrationMutation>), String> {
    let project_root = project.project_root;
    let service_root = project.frontend_directory;
    let tauri_root = project.application_directory;
    let cargo_path = tauri_root.join("Cargo.toml");
    ensure_managed_existing_path(&project_root, &cargo_path)?;
    let cargo = read_required(&cargo_path, "Tauri Cargo.toml")?;
    let cargo_next = cargo_with_wdio(&cargo)?;

    let entry_path = [
        tauri_root.join("src/lib.rs"),
        tauri_root.join("src/main.rs"),
    ]
    .into_iter()
    .find(|path| path.is_file())
    .ok_or_else(|| {
        format!(
            "Tauri Rust entry must be src/lib.rs or src/main.rs in {}",
            tauri_root.display()
        )
    })?;
    ensure_managed_existing_path(&project_root, &entry_path)?;
    let entry = read_required(&entry_path, "Tauri Rust entry")?;
    let direct_module_sources = direct_rust_module_sources(&project_root, &entry_path, &entry)?;
    let entry_next = rust_entry_with_wdio(&entry, &direct_module_sources)?;
    let helper_path = tauri_root.join("src/sdable_preview.rs");
    let helper_before = std::fs::read_to_string(&helper_path).ok();
    if helper_before.is_some() {
        ensure_managed_existing_path(&project_root, &helper_path)?;
    }
    if helper_before
        .as_deref()
        .is_some_and(|contents| contents != helper_source() && contents != legacy_helper_source())
    {
        return Err(format!(
            "{} already exists with different contents",
            helper_path.display()
        ));
    }

    let capability_path = tauri_root.join("capabilities/default.json");
    ensure_managed_existing_path(&project_root, &capability_path)?;
    let capability = read_required(&capability_path, "default Tauri capability")?;
    let capability_next = json_with_permissions(&capability)?;
    let config_path = tauri_root.join("tauri.conf.json");
    ensure_managed_existing_path(&project_root, &config_path)?;
    let config = read_required(&config_path, "tauri.conf.json")?;
    let config_next = tauri_config_with_global_api(&config)?;
    let package_path = service_root.join("package.json");
    ensure_managed_existing_path(&project_root, &package_path)?;
    let package = read_required(&package_path, "package.json")?;
    let package_next = package_with_wdio(&package)?;

    let frontend_path = [
        "src/main.tsx",
        "src/main.ts",
        "src/index.tsx",
        "src/index.ts",
    ]
    .into_iter()
    .map(|relative| service_root.join(relative))
    .find(|path| path.is_file())
    .ok_or_else(|| {
        "frontend entry must be src/main.tsx, main.ts, index.tsx or index.ts".to_string()
    })?;
    ensure_managed_existing_path(&project_root, &frontend_path)?;
    let frontend = read_required(&frontend_path, "frontend entry")?;
    let frontend_next = frontend_with_wdio(&frontend);

    let mut mutations = Vec::new();
    push_mutation(
        &mut mutations,
        &project_root,
        cargo_path,
        Some(cargo),
        cargo_next,
        format!(
            "+ tauri-plugin-wdio = \"{WDIO_INTEGRATION_VERSION}\"\n+ tauri-plugin-wdio-webdriver = \"{WDIO_INTEGRATION_VERSION}\""
        ),
    );
    push_mutation(
        &mut mutations,
        &project_root,
        entry_path,
        Some(entry),
        entry_next,
        "+ mod sdable_preview;\n~ wrap tauri::Builder::default() with sdable_preview::configure(...)",
    );
    push_mutation(
        &mut mutations,
        &project_root,
        helper_path,
        helper_before,
        helper_source(),
        "+ Debug-only Preview registration, status only on Windows\n+ Release build no-op",
    );
    push_mutation(
        &mut mutations,
        &project_root,
        capability_path,
        Some(capability),
        capability_next,
        "+ wdio:default\n+ wdio-webdriver:default\n+ managed Preview window hide/show/focus permissions",
    );
    push_mutation(
        &mut mutations,
        &project_root,
        config_path,
        Some(config),
        config_next,
        "+ app.withGlobalTauri = true",
    );
    push_mutation(
        &mut mutations,
        &project_root,
        package_path,
        Some(package),
        package_next,
        format!("+ @wdio/tauri-plugin = \"{WDIO_INTEGRATION_VERSION}\""),
    );
    push_mutation(
        &mut mutations,
        &project_root,
        frontend_path,
        Some(frontend),
        frontend_next,
        "+ import \"@wdio/tauri-plugin\";",
    );

    let status = if mutations.is_empty() {
        "ready"
    } else {
        "changesRequired"
    };
    let revision = stable_revision(&mutations);
    let changes = mutations
        .iter()
        .map(|mutation| TauriPreviewIntegrationChange {
            path: mutation.relative_path.clone(),
            operation: mutation.operation.into(),
            patch: mutation.patch.clone(),
        })
        .collect();
    Ok((
        TauriPreviewIntegrationPlan {
            status: status.into(),
            revision,
            additions: vec![
                format!("tauri-plugin-wdio-webdriver {WDIO_INTEGRATION_VERSION}"),
                format!("tauri-plugin-wdio {WDIO_INTEGRATION_VERSION}"),
                format!("@wdio/tauri-plugin {WDIO_INTEGRATION_VERSION}"),
            ],
            changes,
            reason: None,
        },
        mutations,
    ))
}

pub fn inspect(
    request: PreviewIntegrationRequest,
    options: &project::ProjectOptions,
) -> Result<PreviewIntegrationResponse, String> {
    let (plan, mutations) = build_project_integration(project::resolve(&request, options)?)?;
    Ok(PreviewIntegrationResponse {
        protocol_version: PREVIEW_INTEGRATION_PROTOCOL_VERSION,
        plan,
        mutations: mutations
            .into_iter()
            .map(|mutation| PreviewIntegrationMutation {
                path: mutation.relative_path,
                before: mutation.previous_contents,
                after: mutation.contents,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tauri_preview_integration_tests;
