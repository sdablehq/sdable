use super::{Dictation, Source, Update};
use crate::response::CommandError;
use crate::{application_http, control_plane::blocking};
use sdable_core::error::ErrorInput;
use sha2::{Digest, Sha256};
use speech_to_text::Recognizer;
use std::{path::Path, time::Duration};
use tauri::{Manager, State, ipc::Channel};
use tauri_plugin_dialog::DialogExt;
use tokio::io::AsyncWriteExt;

const NAME: &str = "Qwen3-ASR-0.6B-Q8_0.gguf";
const URL: &str = "https://huggingface.co/handy-computer/Qwen3-ASR-0.6B-gguf/resolve/e4e16599b900eb0cb36e524514756bb92eb092b7/Qwen3-ASR-0.6B-Q8_0.gguf";
const SIZE: u64 = 850_423_456;
const HASH: &str = "f081b2d5e23bd669d92cc331d722a8a0681943b8e6f34b48996fd5c319b5acd8";

pub(super) fn path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, ErrorInput> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(ErrorInput::source)?
        .join("speech")
        .join(NAME))
}

#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ModelStatus {
    Missing,
    Installed,
    Invalid,
    Busy,
}

// The settings page only reads metadata. Installation and inference verify the full digest.
async fn status(file: &Path) -> Result<ModelStatus, ErrorInput> {
    match tokio::fs::symlink_metadata(file).await {
        Ok(meta) if meta.is_file() && meta.len() == SIZE => Ok(ModelStatus::Installed),
        Ok(_) => Ok(ModelStatus::Invalid),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ModelStatus::Missing),
        Err(e) => Err(ErrorInput::source(e)),
    }
}

#[tauri::command(root = "crate")]
pub async fn get_dictation_model_status(
    app: tauri::AppHandle,
) -> Result<ModelStatus, CommandError> {
    crate::command_error_scope!("get_dictation_model_status", async {
        status(&path(&app)?).await
    })
}

#[tauri::command(root = "crate")]
pub async fn remove_dictation_model(
    app: tauri::AppHandle,
    voice: State<'_, Dictation>,
) -> Result<ModelStatus, CommandError> {
    crate::command_error_scope!("remove_dictation_model", async {
        remove(&voice, &path(&app)?).await
    })
}

async fn remove(voice: &Dictation, file: &Path) -> Result<ModelStatus, ErrorInput> {
    let Ok(mut cached) = voice.model.try_lock() else {
        return Ok(ModelStatus::Busy);
    };
    voice.idle.lock().take();
    let model = cached.take();
    let file = file.to_owned();
    blocking::run("remove dictation model", move || {
        drop(model);
        match std::fs::remove_file(file) {
            Ok(()) => Ok(ModelStatus::Missing),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ModelStatus::Missing),
            Err(e) => Err(ErrorInput::source(e)),
        }
    })
    .await
}

// Both builds fetch the same pinned file. Allow Hugging Face to redirect to its delivery hosts.
fn permits_redirect(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
        && url.host_str().is_some_and(|host| {
            matches!(
                host,
                "huggingface.co" | "cas-bridge.xethub.hf.co" | "cdn-lfs.huggingface.co"
            ) || host.ends_with(".cdn.hf.co")
        })
}

fn verify(path: &Path) -> Result<(), ErrorInput> {
    let mut file = std::fs::File::open(path).map_err(ErrorInput::source)?;
    if file.metadata().map_err(ErrorInput::source)?.len() != SIZE {
        return Err("Incorrect speech model size".into());
    }
    let mut digest = Sha256::new();
    std::io::copy(&mut file, &mut digest).map_err(ErrorInput::source)?;
    if format!("{:x}", digest.finalize()) != HASH {
        return Err("Speech model integrity check failed".into());
    }
    Ok(())
}

pub(super) fn load(path: &Path) -> Result<Recognizer, ErrorInput> {
    verify(path)?;
    Recognizer::load(path).map_err(ErrorInput::source)
}

pub(super) async fn install(
    app: &tauri::AppHandle,
    source: Source,
    file: &Path,
    events: &Channel<Update>,
) -> Result<bool, ErrorInput> {
    let dir = file.parent().ok_or("Missing speech model directory")?;
    tokio::fs::create_dir_all(dir)
        .await
        .map_err(ErrorInput::source)?;
    let temp = tempfile::NamedTempFile::new_in(dir).map_err(ErrorInput::source)?;
    if source == Source::Import {
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.dialog()
            .file()
            .add_filter(NAME, &["gguf"])
            .pick_file(move |path| {
                let _ = tx.send(path);
            });
        let Some(path) = rx.await.map_err(ErrorInput::source)? else {
            return Ok(false);
        };
        let path = path.into_path().map_err(ErrorInput::source)?;
        let meta = tokio::fs::metadata(&path)
            .await
            .map_err(ErrorInput::source)?;
        if !meta.is_file() || meta.len() != SIZE {
            return Err("Incorrect speech model".into());
        }
        tokio::fs::copy(path, temp.path())
            .await
            .map_err(ErrorInput::source)?;
    } else {
        let client =
            application_http::client_with_redirects(reqwest::Client::builder(), permits_redirect)
                .connect_timeout(Duration::from_secs(20))
                .read_timeout(Duration::from_secs(60))
                .timeout(Duration::from_secs(1800))
                .build()
                .map_err(ErrorInput::source)?;
        let mut out = tokio::fs::File::from_std(temp.reopen().map_err(ErrorInput::source)?);
        let mut previous = 0;
        application_http::write_download(client.get(URL), &mut out, SIZE, |bytes| {
            let percent = (bytes * 100 / SIZE) as u8;
            if percent > previous {
                previous = percent;
                let _ = events.send(Update::Downloading { percent });
            }
        })
        .await?;
        out.flush().await.map_err(ErrorInput::source)?;
    }
    // A cancelled verification must never publish the temporary file after the lock is released.
    let temp = blocking::run("verify dictation model", move || {
        verify(temp.path())?;
        Ok(temp)
    })
    .await?;
    temp.persist(file).map_err(ErrorInput::source)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn removing_the_managed_copy_respects_active_dictation_and_preserves_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(NAME);
        let original = dir.path().join("original.gguf");
        std::fs::write(&original, b"original").unwrap();
        let voice = Dictation::default();
        assert_eq!(status(&file).await.unwrap(), ModelStatus::Missing);
        std::fs::write(&file, b"incomplete").unwrap();
        assert_eq!(status(&file).await.unwrap(), ModelStatus::Invalid);
        std::fs::File::create(&file).unwrap().set_len(SIZE).unwrap();
        assert_eq!(status(&file).await.unwrap(), ModelStatus::Installed);
        let active = voice.model.lock().await;
        assert_eq!(remove(&voice, &file).await.unwrap(), ModelStatus::Busy);
        assert!(file.exists());
        drop(active);
        assert_eq!(remove(&voice, &file).await.unwrap(), ModelStatus::Missing);
        assert!(!file.exists());
        assert_eq!(std::fs::read(original).unwrap(), b"original");
        assert_eq!(remove(&voice, &file).await.unwrap(), ModelStatus::Missing);
    }

    #[test]
    fn only_allows_https_model_delivery_hosts() {
        for url in [
            super::URL,
            "https://us.aws.cdn.hf.co/model?signature=abc",
            "https://cas-bridge.xethub.hf.co/model",
        ] {
            assert!(super::permits_redirect(&url.parse().unwrap()), "{url}");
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
            assert!(!super::permits_redirect(&url.parse().unwrap()), "{url}");
        }
    }

    #[test]
    fn rejects_unverified_model_before_inference() {
        let file = tempfile::NamedTempFile::new().unwrap();
        assert!(super::load(file.path()).is_err());
    }
}
