use crate::project_storage::{ACTIVATION_SCHEMA_VERSION, PROJECT_LAYOUT_VERSION, upgrade};
use serde_json::{Value, json};

pub fn compatibility_manifest() -> Value {
    let formats = [
        ("project.layout", "project", PROJECT_LAYOUT_VERSION),
        ("project.authority", "project", PROJECT_LAYOUT_VERSION),
        ("project.sessions", "project", PROJECT_LAYOUT_VERSION),
        ("project.runtime", "project", PROJECT_LAYOUT_VERSION),
        ("project.principles", "project", PROJECT_LAYOUT_VERSION),
        ("project.guides", "project", PROJECT_LAYOUT_VERSION),
        (
            "project.activation",
            "project",
            i64::from(ACTIVATION_SCHEMA_VERSION),
        ),
    ]
    .into_iter()
    .map(|(kind, scope, current)| {
        let mut format = json!({
            "kind": kind, "scope": scope, "currentDataVersion": current,
            "supportedSources": [], "steps": []
        });
        if kind != "project.activation" {
            format["supportedSources"] = json!(
                upgrade::STEPS
                    .iter()
                    .map(|step| step.from)
                    .collect::<Vec<_>>()
            );
            if kind == "project.layout" {
                format["steps"] = json!(upgrade::STEPS);
            } else {
                format["databaseKind"] = json!("project.layout");
            }
        }
        format
    })
    .collect::<Vec<_>>();
    json!({"manifestVersion":1,"owner":"sdable-core","formats":formats})
}

#[cfg(test)]
mod tests;
