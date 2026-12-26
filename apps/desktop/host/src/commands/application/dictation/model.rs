use super::{Action, Dictation, Outcome, Source, Update};
use crate::{
    base_component::{
        ManagedComponent,
        speech::{self, pin},
    },
    control_plane::blocking,
    response::CommandError,
};
use sdable_core::error::ErrorInput;
use speech_to_text::Recognizer;
use std::path::{Path, PathBuf};
use tauri::{Manager, State, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

fn legacy_path(app: &tauri::AppHandle) -> Result<PathBuf, ErrorInput> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(ErrorInput::source)?
        .join("speech")
        .join(&pin().entry))
}

fn owner(app: &tauri::AppHandle) -> Result<ManagedComponent, ErrorInput> {
    ManagedComponent::speech_for_state(&app.state::<crate::RegistryState>())
}

#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ModelStatus {
    Missing,
    Installed,
    Invalid,
    Busy,
    UpdateAvailable,
    CleanupPending,
}

// The settings page only reads metadata. Installation and inference verify the full digest.
async fn legacy_status(file: &Path) -> Result<ModelStatus, ErrorInput> {
    let path = file.to_owned();
    blocking::run("inspect legacy speech model", move || {
        Ok(match legacy_size(&path)? {
            Some(size) if size == pin().size_bytes => ModelStatus::Installed,
            Some(_) => ModelStatus::Invalid,
            None => ModelStatus::Missing,
        })
    })
    .await
}

// Linked directories (including Windows junctions) and special entries are not ours.
fn legacy_size(file: &Path) -> Result<Option<u64>, ErrorInput> {
    let dir = file.parent().ok_or("Invalid speech directory")?;
    let inspect = || -> std::io::Result<u64> {
        native_filesystem::directory_identity(dir)?;
        Ok(native_filesystem::open_regular(file)?.metadata()?.len())
    };
    match inspect() {
        Ok(size) => Ok(Some(size)),
        Err(err)
            if matches!(
                err.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidInput
            ) =>
        {
            Ok(None)
        }
        Err(err) => Err(err.into()),
    }
}

#[tauri::command(root = "crate")]
pub async fn get_dictation_model_status(
    app: tauri::AppHandle,
) -> Result<ModelStatus, CommandError> {
    crate::command_error_scope!("storageMaintenance", async {
        status(&owner(&app)?, &legacy_path(&app)?).await
    })
}

async fn status(component: &ManagedComponent, legacy: &Path) -> Result<ModelStatus, ErrorInput> {
    let current = component.report_status(false, false).await?;
    if current.cleanup_pending {
        return Ok(ModelStatus::CleanupPending);
    }
    if current.ready {
        return Ok(ModelStatus::Installed);
    }
    if current.error.is_some() {
        return Ok(ModelStatus::Invalid);
    }
    if current.update_available {
        return Ok(ModelStatus::UpdateAvailable);
    }
    legacy_status(legacy).await
}

#[tauri::command(root = "crate")]
pub async fn remove_dictation_model(
    app: tauri::AppHandle,
    voice: State<'_, Dictation>,
) -> Result<ModelStatus, CommandError> {
    crate::command_error_scope!("storageMaintenance", async {
        remove(&voice, &legacy_path(&app)?, Some(owner(&app)?)).await
    })
}

async fn remove(
    voice: &Dictation,
    file: &Path,
    component: Option<ManagedComponent>,
) -> Result<ModelStatus, ErrorInput> {
    let Ok(mut cached) = voice.model.try_lock() else {
        return Ok(ModelStatus::Busy);
    };
    voice.idle.lock().take();
    let model = cached.take();
    blocking::run("release dictation model", move || {
        drop(model);
        Ok(())
    })
    .await?;
    if let Some(component) = component {
        component.remove_speech().await?;
    }
    let file = file.to_owned();
    blocking::run("remove legacy speech model", move || {
        if legacy_size(&file)?.is_some() {
            std::fs::remove_file(file)?;
        }
        Ok(ModelStatus::Missing)
    })
    .await
}

pub(super) async fn path(app: &tauri::AppHandle) -> Result<Option<PathBuf>, ErrorInput> {
    let component = owner(app)?;
    let legacy = legacy_path(app)?;
    blocking::run("resolve dictation model", move || {
        if let Some(file) = component.entry()? {
            return Ok(Some(file));
        }
        Ok(legacy_size(&legacy)?.map(|_| legacy))
    })
    .await
}

pub(super) fn load(path: &Path) -> Result<Recognizer, ErrorInput> {
    speech::verify(path)?;
    Recognizer::load(path).map_err(ErrorInput::source)
}

pub(super) async fn install(
    app: &tauri::AppHandle,
    source: Source,
    events: &Channel<Update>,
    actions: &mut tokio::sync::mpsc::Receiver<Action>,
) -> Result<Outcome, ErrorInput> {
    let component = owner(app)?;
    let prepare = async {
        let import = if source == Source::Import {
            let (tx, rx) = tokio::sync::oneshot::channel();
            app.dialog()
                .file()
                .add_filter(&pin().entry, &["gguf"])
                .pick_file(move |path| {
                    let _ = tx.send(path);
                });
            let Some(path) = rx.await.map_err(ErrorInput::source)? else {
                return Ok::<_, ErrorInput>(None);
            };
            Some(path.into_path().map_err(ErrorInput::source)?)
        } else {
            None
        };
        let mut previous = 0;
        let commit = component
            .prepare_speech(import, move |bytes| {
                let percent = (bytes * 100 / pin().size_bytes) as u8;
                if percent > previous {
                    previous = percent;
                    let _ = events.send(Update::Downloading { percent });
                }
            })
            .await?;
        Ok(Some(commit))
    };
    let commit = tokio::select! {
        biased;
        _=actions.recv()=>return Ok(Outcome::Cancelled),
        result=prepare=>result?,
    };
    let Some(commit) = commit else {
        return Ok(Outcome::Setup);
    };
    let status = blocking::run("publish dictation model", commit).await?;
    if !status.ready {
        return Err("Remove the damaged speech model before reinstalling".into());
    }
    Ok(Outcome::Prepared)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn removing_the_managed_copy_respects_active_dictation_and_preserves_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(&pin().entry);
        let original = dir.path().join("original.gguf");
        std::fs::write(&original, b"original").unwrap();
        let voice = Dictation::default();
        assert_eq!(legacy_status(&file).await.unwrap(), ModelStatus::Missing);
        std::fs::write(&file, b"incomplete").unwrap();
        assert_eq!(legacy_status(&file).await.unwrap(), ModelStatus::Invalid);
        std::fs::File::create(&file)
            .unwrap()
            .set_len(pin().size_bytes)
            .unwrap();
        assert_eq!(legacy_status(&file).await.unwrap(), ModelStatus::Installed);
        let active = voice.model.lock().await;
        assert_eq!(
            remove(&voice, &file, None).await.unwrap(),
            ModelStatus::Busy
        );
        assert!(file.exists());
        drop(active);
        assert_eq!(
            remove(&voice, &file, None).await.unwrap(),
            ModelStatus::Missing
        );
        assert!(!file.exists());
        assert_eq!(std::fs::read(original).unwrap(), b"original");
        assert_eq!(
            remove(&voice, &file, None).await.unwrap(),
            ModelStatus::Missing
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn linked_legacy_directory_never_owns_external_weights() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join(&pin().entry);
        std::fs::write(&original, b"external").unwrap();
        let linked = dir.path().join("speech");
        std::os::unix::fs::symlink(dir.path(), &linked).unwrap();
        let file = linked.join(&pin().entry);
        assert_eq!(legacy_status(&file).await.unwrap(), ModelStatus::Missing);
        remove(&Dictation::default(), &file, None).await.unwrap();
        assert_eq!(std::fs::read(original).unwrap(), b"external");
    }

    #[test]
    fn only_allows_https_model_delivery_hosts() {
        for url in [
            pin().url.as_str(),
            "https://us.aws.cdn.hf.co/model?signature=abc",
            "https://cas-bridge.xethub.hf.co/model",
        ] {
            assert!(speech::permits_redirect(&url.parse().unwrap()), "{url}");
        }
        for url in [
            "http://huggingface.co/model",
            "https://localhost/model",
            "https://127.0.0.1/model",
            "https://huggingface.co.example.org/model",
            "https://fakecdn.hf.co/model",
            "https://user@huggingface.co/model",
            "https://huggingface.co:444/model",
        ] {
            assert!(!speech::permits_redirect(&url.parse().unwrap()), "{url}");
        }
    }

    #[test]
    fn rejects_unverified_model_before_inference() {
        let file = tempfile::NamedTempFile::new().unwrap();
        assert!(super::load(file.path()).is_err());
    }
}
