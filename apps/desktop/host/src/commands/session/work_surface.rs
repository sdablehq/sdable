use super::*;
use sdable_core::{error::ErrorInput, session::ExplorationQuery};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{Emitter, Manager};

const LABEL: &str = "work-surface";

// App commands are dispatched separately from Tauri's plugin capabilities.
pub(crate) fn allowed(label: &str, command: &str) -> bool {
    match command {
        "open_work_surface" => label == MAIN_WINDOW_LABEL,
        "read_work_surface" => label == LABEL,
        _ => label != LABEL,
    }
}

#[derive(Default)]
pub(crate) struct WindowState(tokio::sync::Mutex<Option<Selection>>);

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Item {
    Workspace { id: String },
    Artifact { id: String },
}

impl Item {
    fn id(&self) -> &str {
        match self {
            Self::Workspace { id } | Self::Artifact { id } => id,
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Selection {
    token: String,
    project_id: String,
    space: String,
    items: Vec<Item>,
    selected: String,
    zh: bool,
}

impl Selection {
    fn same_items(&self, other: &Self) -> bool {
        self.project_id == other.project_id
            && self.space == other.space
            && self.items == other.items
    }

    fn validate(&self) -> Result<(), ErrorInput> {
        let mut ids = std::collections::HashSet::new();
        if self.token.is_empty()
            || self
                .items
                .iter()
                .any(|item| item.id().is_empty() || !ids.insert(item.id()))
            || !ids.contains(self.selected.as_str())
        {
            return Err(ErrorInput::message("Invalid work surface selection"));
        }
        Ok(())
    }

    // The viewer can request just the indicated item, never its editable files,
    // a different project, or an arbitrary query from the Space.
    fn query(
        &self,
        item: &str,
        token: Option<&str>,
        revision: Option<i64>,
    ) -> Result<ExplorationQuery, ErrorInput> {
        if token != Some(self.token.as_str()) {
            return Err(ErrorInput::message("Work surface selection changed"));
        }
        let space = self.space.clone();
        match self.items.iter().find(|v| v.id() == item) {
            Some(Item::Workspace { id }) => Ok(ExplorationQuery::preview_workspace(
                space,
                id.clone(),
                revision.ok_or_else(|| ErrorInput::message("Missing workspace revision"))?,
            )),
            Some(Item::Artifact { id }) => {
                Ok(ExplorationQuery::preview_artifact(space, id.clone()))
            }
            None => Err(ErrorInput::message("Item is not on this work surface")),
        }
    }

    fn describe(&self, detail: &Value) -> Value {
        let experiments = detail["experiments"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let items: Vec<_> = self
            .items
            .iter()
            .map(|item| {
                let id = item.id();
                experiments
                    .iter()
                    .find_map(|experiment| {
                        let content = match item {
                            Item::Workspace { .. } => &experiment["workspace"],
                            Item::Artifact { .. } => experiment["versions"]
                                .as_array()?
                                .iter()
                                .find(|v| v["id"] == id && v["available"] == true)?,
                        };
                        (content["id"] == id).then(|| {
                            json!({
                                "id":id, "title":experiment["title"], "version":content,
                            })
                        })
                    })
                    .unwrap_or_else(|| json!({"id":id,"title":"","version":null}))
            })
            .collect();
        json!({"token": self.token, "projectId": self.project_id, "space": self.space,
               "items":items, "selected":self.selected, "zh":self.zh})
    }
}

#[tauri::command(async, root = "crate")]
pub(crate) async fn open_work_surface(
    app: tauri::AppHandle,
    selection: Selection,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("open_work_surface", async {
        let mut selection = selection;
        selection.validate()?;
        let state = app.state::<WindowState>();
        let mut current = state.0.lock().await;
        let title = if selection.zh {
            "Sdable · 预览"
        } else {
            "Sdable · Preview"
        };
        let window = match app.get_webview_window(LABEL) {
            Some(window) => {
                // Focusing the same view must not reset scroll, forms or iframe navigation.
                if let Some(previous) = current.as_ref().filter(|old| old.same_items(&selection)) {
                    selection.token.clone_from(&previous.token);
                }
                window.set_title(title).map_err(ErrorInput::source)?;
                window
            }
            None => tauri::WebviewWindowBuilder::new(
                &app,
                LABEL,
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title(title)
            .inner_size(1160., 780.)
            .min_inner_size(380., 360.)
            .disable_drag_drop_handler()
            .build()
            .map_err(ErrorInput::source)?,
        };
        *current = Some(selection);
        drop(current);
        app.emit("sdable-work-surface-changed", ())
            .map_err(ErrorInput::source)?;
        window.show().map_err(ErrorInput::source)?;
        window.unminimize().map_err(ErrorInput::source)?;
        window.set_focus().map_err(ErrorInput::source)
    })
}

#[tauri::command(async, root = "crate")]
pub(crate) async fn read_work_surface(
    app: tauri::AppHandle,
    item: Option<String>,
    token: Option<String>,
    revision: Option<i64>,
) -> Result<Value, crate::response::CommandError> {
    crate::command_error_scope!("read_work_surface", async {
        let selection = app
            .state::<WindowState>()
            .0
            .lock()
            .await
            .clone()
            .ok_or_else(|| ErrorInput::message("No work surface selected"))?;
        crate::control_plane::blocking::run("read_work_surface", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(selection.project_id.clone());
            ensure_registered_project(&state, &project)?;
            if let Some(id) = item {
                let query = selection.query(&id, token.as_deref(), revision)?;
                return state.sessions.read_exploration(&project, query);
            }
            let query = ExplorationQuery::PreviewSurface {
                space: selection.space.clone(),
            };
            let detail = state.sessions.read_exploration(&project, query)?;
            Ok(selection.describe(&detail))
        })
        .await
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection() -> Selection {
        serde_json::from_value(json!({
            "projectId":"p", "token":"new", "space":"s", "zh":true, "selected":"c",
            "items":[{"kind":"workspace","id":"c"},{"kind":"artifact","id":"v"}]
        }))
        .unwrap()
    }

    #[test]
    fn same_surface_ignores_focus_but_not_order_or_scope() {
        let view = selection();
        let mut second = selection();
        second.selected = "v".into();
        assert!(view.same_items(&second));
        second.items.reverse();
        assert!(!view.same_items(&second));
        second.items.reverse();
        second.space = "other".into();
        assert!(!view.same_items(&second));
    }

    #[test]
    fn window_is_read_only_and_cannot_redirect_queries() {
        assert!(allowed(LABEL, "read_work_surface"));
        for cmd in [
            "open_work_surface",
            "update_exploration",
            "read_exploration",
            "force_quit_app",
        ] {
            assert!(!allowed(LABEL, cmd));
        }
        assert!(allowed(MAIN_WINDOW_LABEL, "open_work_surface"));
        assert!(!allowed(MAIN_WINDOW_LABEL, "read_work_surface"));
        let mut view = selection();
        assert!(view.validate().is_ok());
        assert!(view.query("c", Some("old"), Some(1)).is_err());
        assert!(view.query("unknown", Some("new"), Some(1)).is_err());
        assert!(view.query("c", Some("new"), None).is_err());
        assert!(
            matches!(view.query("c",Some("new"),Some(3)).unwrap(),ExplorationQuery::Workspace{mode,revision:3,..} if json!(mode)=="preview")
        );
        assert!(
            matches!(view.query("v",Some("new"),None).unwrap(),ExplorationQuery::Artifact{mode,..} if json!(mode)=="preview")
        );
        view.items.push(Item::Artifact { id: "v".to_owned() });
        assert!(view.validate().is_err());
    }

    #[test]
    fn projection_excludes_other_materials_and_never_substitutes_a_finished_workspace() {
        let view = selection();
        let mut detail = json!({"notes":["private"], "experiments":[
            {"title":"First","versions":[{"id":"v","available":true},{"id":"other","available":true}]},
            {"title":"Second","workspace":{"id":"c","revision":8}}
        ]});
        let result = view.describe(&detail);
        assert!(result.get("notes").is_none());
        assert_eq!(result["items"].as_array().unwrap().len(), 2);
        assert_eq!(result["items"][0]["version"]["revision"], 8);
        assert_eq!(result["items"][1]["version"]["id"], "v");
        detail["experiments"][1]["workspace"] = Value::Null;
        detail["experiments"][0]["versions"][0]["available"] = json!(false);
        assert!(
            view.describe(&detail)["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v["version"].is_null())
        );
    }
}
