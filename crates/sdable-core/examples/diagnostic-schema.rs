fn main() {
    let schema = schemars::r#gen::SchemaSettings::draft07()
        .into_generator()
        .into_root_schema_for::<sdable_core::error::diagnostic_contract::DiagnosticContract>(
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&schema).expect("owned JSON schema")
    );
}
