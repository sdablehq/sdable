use tauri::Manager as _;

pub fn configure<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .plugin(tauri_plugin_wdio::init())
        .plugin(tauri_plugin_wdio_webdriver::init())
        .plugin(
            tauri::plugin::Builder::<R, ()>::new("quality-automation-permissions")
                .setup(|app, _| {
                    app.add_capability(include_str!("../test-support/desktop-automation.json"))?;
                    Ok(())
                })
                .build(),
        )
}
