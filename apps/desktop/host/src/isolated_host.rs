use super::*;
use crate::control_plane::task_supervisor::supervisor;
use std::{future::Future, path::Path, time::Duration};

pub(crate) fn drive<F: Future>(app: &tauri::AppHandle, future: F) -> F::Output {
    let owner = supervisor(app).unwrap();
    tauri::async_runtime::block_on(async {
        tokio::pin!(future);
        tokio::time::timeout(Duration::from_secs(50), async {
            loop {
                owner.poll();
                tokio::select! {
                    result = &mut future => break result,
                    _ = tokio::time::sleep(Duration::from_millis(10)) => {},
                }
            }
        })
        .await
        .expect("Host exit probe exceeded its deadline")
    })
}

pub(crate) fn select_node(state: &RegistryState, node: &Path) {
    let mut current = state.node_runtime_configuration.lock().unwrap();
    let mut next = current.clone();
    next.add_and_select(node.to_owned());
    current.commit(next).unwrap();
}

pub(crate) fn run_probe_at(root: &Path, cases: impl FnOnce(&tauri::AppHandle, &Path, &Path)) {
    run_isolated(root, |app, application, resources, git, node| {
        let opened = crate::application_storage::open_application_with_git(
            &application,
            &git,
            &mut |_| Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap();
        let mut diagnostics = vec![];
        let state =
            crate::app_initialization::initialize_at(app, &mut diagnostics, opened, resources, git)
                .unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        select_node(&state, &node);
        assert!(app.manage(state));
        cases(app, root, &node);
    });
}

pub(crate) fn run_isolated(
    root: &Path,
    cases: impl FnOnce(&tauri::AppHandle, PathBuf, PathBuf, Arc<crate::git::Git>, PathBuf),
) {
    let resources =
        PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES"));
    let node = PathBuf::from(std::env::var("SDABLE_TEST_NODE").expect("SDABLE_TEST_NODE"));
    let mut context = crate::app_bootstrap::application_context();
    context.config_mut().app.windows.clear();
    let app = tauri::Builder::default()
        .manage(Arc::new(
            crate::control_plane::exit::ExitCoordinator::default(),
        ))
        .build(context)
        .unwrap();
    let application = root.join("application");
    crate::runtime_log::host_diagnostics::install(
        root.join("diagnostics"),
        "isolated-command-probe",
    )
    .unwrap();
    let diagnostic_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        eprintln!("{info}");
        diagnostic_hook(info);
    }));
    assert!(app.manage(crate::startup::StartupDiagnostics::default()));
    let git = crate::git::Git::application(
        crate::control_plane::process::command_executor_for_cleanup(),
        resources.clone(),
    );
    cases(app.handle(), application, resources, git, node);
    println!(
        "{}",
        serde_json::json!({"observation":"result","value":{"status":"passed","realHostCommands":true,"nativeWindowsCreated":0}})
    );
    drop(app);
}
