use super::*;
use crate::control_plane::preview::PreviewController;
use crate::response::{AppError, CommandError};
use sdable_core::runtime_instance::ServiceRuntimeRef;
use std::sync::Weak;
use tauri::ipc::{Channel, InvokeResponseBody};

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum BrowserDisplayMessage<'a> {
    View {
        delivery: u64,
        view: &'a serde_json::Value,
    },
    Failed {
        error: CommandError,
    },
}

struct Display {
    channel: Channel<InvokeResponseBody>,
    runtime: Weak<PreviewController>,
    instance: ServiceRuntimeRef,
    delivered: Option<u64>,
    awaiting_receipt: bool,
}

#[derive(Default)]
pub(super) struct Displays {
    subscribers: BTreeMap<String, Display>,
    revision: u64,
}

impl Display {
    fn send(
        &mut self,
        lease: &str,
        revision: u64,
        latest: Option<&Result<serde_json::Value, AppError>>,
    ) -> bool {
        if !self.runtime.upgrade().is_some_and(|runtime| {
            runtime
                .viewer_observable(&self.instance, lease)
                .unwrap_or(false)
        }) {
            return false;
        }
        let message = match latest {
            Some(Err(error)) => BrowserDisplayMessage::Failed {
                error: CommandError::Failure(error.clone()),
            },
            Some(Ok(view)) if !self.awaiting_receipt && self.delivered != Some(revision) => {
                self.delivered = Some(revision);
                self.awaiting_receipt = true;
                BrowserDisplayMessage::View {
                    delivery: revision,
                    view,
                }
            }
            _ => return true,
        };
        let result = serde_json::to_string(&message)
            .map(|body| self.channel.send(InvokeResponseBody::Json(body)));
        result.is_ok_and(|sent| sent.is_ok())
            && !matches!(message, BrowserDisplayMessage::Failed { .. })
    }
}

impl BrowserViewState {
    pub(super) fn publish(&mut self, latest: Result<serde_json::Value, AppError>) {
        self.latest = Some(latest);
        self.displays.revision += 1;
        self.displays.subscribers.retain(|lease, display| {
            display.send(lease, self.displays.revision, self.latest.as_ref())
        });
    }
}

impl BrowserWorkers {
    pub(crate) fn subscribe(
        &self,
        binding: &AttemptServiceBinding,
        instance: ServiceRuntimeRef,
        lease: String,
        runtime: Weak<PreviewController>,
        channel: Channel<InvokeResponseBody>,
    ) -> Result<(), ErrorInput> {
        let view = self
            .display_state(&instance)?
            .ok_or("Preview browser is not connected; open the view explicitly")?;
        let mut view = view
            .lock()
            .map_err(|_| "Preview browser view lock poisoned")?;
        if view.basis != browser_basis(binding) {
            return Err("Preview browser runtime changed; reconnect and observe".into());
        }
        if let Some(Err(error)) = &view.latest {
            return Err(error.clone().into());
        }
        let mut display = Display {
            channel,
            runtime,
            instance,
            delivered: None,
            awaiting_receipt: false,
        };
        if !display.send(&lease, view.displays.revision, view.latest.as_ref()) {
            return Err("Preview display subscription is no longer available".into());
        }
        view.displays.subscribers.insert(lease, display);
        Ok(())
    }

    pub(crate) fn settle_display(
        &self,
        instance: &ServiceRuntimeRef,
        lease: &str,
        subscription: u32,
        delivery: Option<u64>,
    ) -> Result<(), ErrorInput> {
        let Some(view) = self.display_state(instance)? else {
            return Ok(());
        };
        let mut view = view
            .lock()
            .map_err(|_| "Preview browser view lock poisoned")?;
        let BrowserViewState {
            latest, displays, ..
        } = &mut *view;
        let Some(display) = displays.subscribers.get_mut(lease) else {
            return Ok(());
        };
        if display.channel.id() != subscription {
            return Ok(());
        }
        let Some(delivery) = delivery else {
            displays.subscribers.remove(lease);
            return Ok(());
        };
        if display.awaiting_receipt && display.delivered == Some(delivery) {
            display.awaiting_receipt = false;
            if !display.send(lease, displays.revision, latest.as_ref()) {
                displays.subscribers.remove(lease);
            }
        }
        Ok(())
    }

    fn display_state(
        &self,
        instance: &ServiceRuntimeRef,
    ) -> Result<Option<Arc<Mutex<BrowserViewState>>>, ErrorInput> {
        let key = format!("{}::{}", instance.attempt_id.as_str(), instance.service_id);
        let views = self
            .2
            .lock()
            .map_err(|_| "Preview browser view map poisoned")?;
        Ok(views.get(&key).cloned())
    }
}
