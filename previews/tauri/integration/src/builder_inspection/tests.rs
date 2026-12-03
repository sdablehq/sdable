#![cfg(test)]
use super::*;

fn accepts(body: &str) -> bool {
    is_managed(
        "mod sdable_preview; mod app_bootstrap;",
        &[format!("fn run() {{ {body} }}")],
    )
}

#[test]
fn local_plugin_chain_preserves_standard_origin() {
    assert!(accepts(
        "let builder = tauri::Builder::default(); let builder = builder.plugin(init()); let app = sdable_preview::configure(builder);"
    ));
    assert!(accepts(
        "let app = sdable_preview :: configure (tauri::Builder::default());"
    ));
}

#[test]
fn unknown_mutable_duplicate_and_text_only_are_rejected() {
    for body in [
        "let builder = custom_builder(); sdable_preview::configure(builder);",
        "let mut builder = tauri::Builder::default(); sdable_preview::configure(builder);",
        "let builder = tauri::Builder::default(); let builder = custom_builder(); sdable_preview::configure(builder);",
        "sdable_preview::configure(tauri::Builder::default()); sdable_preview::configure(tauri::Builder::default());",
        "// sdable_preview::configure(tauri::Builder::default());\n",
        "let text = \"sdable_preview::configure(tauri::Builder::default())\";",
        "let builder = tauri::Builder::default(); fn other() { sdable_preview::configure(builder); }",
    ] {
        assert!(!accepts(body), "{body}");
    }
}
