use crate::{control_plane::blocking, response::CommandError};
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use speech_to_text::{Capture, Recognizer};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
use tauri::{Manager, State, ipc::Channel};
use tokio::sync::mpsc;

pub(crate) mod model;

#[derive(Default)]
pub(crate) struct Dictation {
    model: tokio::sync::Mutex<Option<Recognizer>>,
    idle: parking_lot::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    active: parking_lot::Mutex<Option<(String, mpsc::Sender<Action>)>>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Action {
    Finish,
    Cancel,
    Retry,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Source {
    Cached,
    Download,
    Import,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Update {
    Ready,
    Downloading { percent: u8 },
    Loading,
    Recording { level: f32 },
    Transcribing,
    Retry,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Outcome {
    Setup,
    Prepared,
    Cancelled,
    Microphone,
    Empty,
    Busy,
    Text { text: String },
}

impl Dictation {
    // Reuse the model across consecutive clips. A new recording drops the
    // previous timer's sender, so it cannot evict a newer recording's model.
    fn release_when_idle(&self, app: tauri::AppHandle) {
        use crate::control_plane::task_supervisor::{TaskLifetime, supervisor};
        let Ok(owner) = supervisor(&app) else { return };
        let stopping = owner.clone();
        let (reset, mut changed) = tokio::sync::oneshot::channel();
        *self.idle.lock() = Some(reset);
        let result =
            owner.submit_reported("dictationIdle", TaskLifetime::Maintenance, async move {
                tokio::select! {
                    _ = &mut changed => return Ok(()),
                    _ = stopping.wait_for_maintenance_stop() => return Ok(()),
                    _ = tokio::time::sleep(Duration::from_secs(300)) => {}
                }
                let voice = app.state::<Dictation>();
                if let Ok(mut model) = voice.model.try_lock()
                    && matches!(
                        changed.try_recv(),
                        Err(tokio::sync::oneshot::error::TryRecvError::Empty)
                    )
                {
                    model.take();
                }
                Ok(())
            });
        if result.is_err() {
            self.idle.lock().take();
        }
    }

    pub(crate) fn cancel(&self) {
        if let Some((_, tx)) = self.active.lock().take() {
            let _ = tx.try_send(Action::Cancel);
        }
    }
}

#[tauri::command(root = "crate")]
pub async fn control_dictation(
    voice: State<'_, Dictation>,
    id: String,
    action: Action,
) -> Result<bool, CommandError> {
    crate::command_error_scope!("control_dictation", async {
        let active = voice.active.lock();
        Ok(active
            .as_ref()
            .is_some_and(|(current, tx)| current == &id && tx.try_send(action).is_ok()))
    })
}

#[tauri::command(root = "crate")]
pub async fn start_dictation(
    app: tauri::AppHandle,
    voice: State<'_, Dictation>,
    id: String,
    source: Source,
    events: Channel<Update>,
) -> Result<Outcome, CommandError> {
    crate::command_error_scope!("start_dictation", async {
        let Ok(mut cached) = voice.model.try_lock() else {
            return Ok(Outcome::Busy);
        };
        voice.idle.lock().take();
        let (sender, mut actions) = mpsc::channel(4);
        *voice.active.lock() = Some((id, sender));
        let result = run(&app, &mut cached, source, &events, &mut actions).await;
        voice.active.lock().take();
        if cached.is_some() {
            voice.release_when_idle(app);
        }
        result
    })
}

async fn run(
    app: &tauri::AppHandle,
    cached: &mut Option<Recognizer>,
    source: Source,
    events: &Channel<Update>,
    actions: &mut mpsc::Receiver<Action>,
) -> Result<Outcome, ErrorInput> {
    events.send(Update::Ready).map_err(ErrorInput::source)?;
    // Installation never starts capture, even if another Composer already loaded the model.
    if source != Source::Cached {
        let file = model::path(app)?;
        if cached.is_some() && file.is_file() {
            return Ok(Outcome::Prepared);
        }
        return tokio::select! {
            _ = actions.recv() => Ok(Outcome::Cancelled),
            installed = model::install(app, source, &file, events) => {
                Ok(if installed? { Outcome::Prepared } else { Outcome::Setup })
            }
        };
    }
    if cached.is_none() {
        let file = model::path(app)?;
        if !file.is_file() {
            return Ok(Outcome::Setup);
        }
        events.send(Update::Loading).map_err(ErrorInput::source)?;
        *cached = Some(blocking::run("dictation model", move || model::load(&file)).await?);
    }
    if !matches!(actions.try_recv(), Err(mpsc::error::TryRecvError::Empty)) {
        return Ok(Outcome::Cancelled);
    }

    let audio = match record(events, actions).await? {
        Ok(samples) => Arc::new(samples),
        Err(outcome) => return Ok(outcome),
    };
    if !audio.iter().any(|s| s.abs() > 0.0001) {
        return Ok(Outcome::Empty);
    }
    loop {
        events
            .send(Update::Transcribing)
            .map_err(ErrorInput::source)?;
        let samples = audio.clone();
        let mut recognizer = cached.take().ok_or("missing speech model")?;
        let (recognizer, result) = blocking::run("dictation inference", move || {
            let text = recognizer.transcribe(&samples, &[]);
            Ok((recognizer, text))
        })
        .await?;
        *cached = Some(recognizer);
        if !matches!(actions.try_recv(), Err(mpsc::error::TryRecvError::Empty)) {
            return Ok(Outcome::Cancelled);
        }
        if let Ok(text) = result {
            return Ok(if text.trim().is_empty() {
                Outcome::Empty
            } else {
                Outcome::Text { text }
            });
        }
        events.send(Update::Retry).map_err(ErrorInput::source)?;
        if !matches!(
            tokio::time::timeout(Duration::from_secs(300), actions.recv()).await,
            Ok(Some(Action::Retry))
        ) {
            return Ok(Outcome::Cancelled);
        }
    }
}

async fn record(
    events: &Channel<Update>,
    actions: &mut mpsc::Receiver<Action>,
) -> Result<Result<Vec<f32>, Outcome>, ErrorInput> {
    let level = Arc::new(AtomicU32::default());
    let meter = level.clone();
    let (failure, mut failed) = tokio::sync::oneshot::channel();
    let capture = blocking::run("open microphone", move || {
        Ok(Capture::start_metered(
            move |_| {
                let _ = failure.send(());
            },
            move |rms| {
                meter.fetch_max(rms.to_bits(), Ordering::Relaxed);
            },
        ))
    })
    .await?;
    let Ok(capture) = capture else {
        return Ok(Err(Outcome::Microphone));
    };
    let mut tick = tokio::time::interval(Duration::from_millis(75));
    let deadline = tokio::time::sleep(Duration::from_secs(180));
    tokio::pin!(deadline);
    let outcome = loop {
        tokio::select! {
            action = actions.recv() => break if action == Some(Action::Finish) { None } else { Some(Outcome::Cancelled) },
            _ = &mut failed => break Some(Outcome::Microphone),
            _ = &mut deadline => break None,
            _ = tick.tick() => {
                let level = f32::from_bits(level.swap(0, Ordering::Relaxed));
                if events.send(Update::Recording { level }).is_err() { break Some(Outcome::Cancelled) }
            }
        }
    };
    blocking::run("close microphone", move || {
        if let Some(outcome) = outcome {
            drop(capture);
            return Ok(Err(outcome));
        }
        Ok(capture.finish().map_err(|_| Outcome::Microphone))
    })
    .await
}
