pub(crate) struct DomainProgressReceiver<T> {
    receiver: tokio::sync::mpsc::UnboundedReceiver<T>,
}
impl<T> DomainProgressReceiver<T> {
    pub(in crate::control_plane) fn new(receiver: tokio::sync::mpsc::UnboundedReceiver<T>) -> Self {
        Self { receiver }
    }
    pub(crate) async fn recv(&mut self) -> Option<T> {
        self.receiver.recv().await
    }
}

use sdable_core::{
    action::{ActionStep, ActionStepStatus},
    error::ScopedError,
};

pub(crate) enum DomainProgress {
    AdmitChildren {
        parent_key: String,
        steps: Vec<ActionStep>,
        accepted: tokio::sync::oneshot::Sender<Result<(), sdable_core::error::ErrorInput>>,
    },
    Step {
        key: String,
        status: ActionStepStatus,
        detail: Option<String>,
        diagnostic: Option<ScopedError>,
        started_at_ms: Option<u64>,
        finished_at_ms: Option<u64>,
    },
}
impl From<crate::workspace_tilt::Progress> for DomainProgress {
    fn from((key, status, detail, diagnostic): crate::workspace_tilt::Progress) -> Self {
        Self::Step {
            key,
            status,
            detail,
            diagnostic,
            started_at_ms: None,
            finished_at_ms: None,
        }
    }
}
pub(crate) struct DomainProgressProducer {
    sender: tokio::sync::mpsc::UnboundedSender<DomainProgress>,
}
impl DomainProgressProducer {
    pub(crate) async fn admit_children(
        &self,
        parent: &str,
        steps: Vec<ActionStep>,
    ) -> Result<(), sdable_core::error::ErrorInput> {
        let (accepted, result) = tokio::sync::oneshot::channel();
        self.sender
            .send(DomainProgress::AdmitChildren {
                parent_key: parent.into(),
                steps,
                accepted,
            })
            .map_err(|_| {
                sdable_core::error::ErrorInput::from(
                    "Managed progress receiver ended before admission",
                )
            })?;
        result.await.map_err(|_| {
            sdable_core::error::ErrorInput::from("Managed progress admission was not confirmed")
        })?
    }
    pub(crate) fn admit_children_blocking(
        &self,
        parent: &str,
        steps: Vec<ActionStep>,
    ) -> Result<(), sdable_core::error::ErrorInput> {
        let (accepted, result) = tokio::sync::oneshot::channel();
        self.sender
            .send(DomainProgress::AdmitChildren {
                parent_key: parent.into(),
                steps,
                accepted,
            })
            .map_err(|_| {
                sdable_core::error::ErrorInput::from(
                    "Managed progress receiver ended before admission",
                )
            })?;
        result.blocking_recv().map_err(|_| {
            sdable_core::error::ErrorInput::from("Managed progress admission was not confirmed")
        })?
    }
    pub(crate) fn observe(
        &self,
        key: &str,
        status: ActionStepStatus,
        detail: Option<String>,
        diagnostic: Option<ScopedError>,
    ) {
        self.observe_fact(key, status, detail, diagnostic, None, None);
    }
    pub(crate) fn observe_fact(
        &self,
        key: &str,
        status: ActionStepStatus,
        detail: Option<String>,
        diagnostic: Option<ScopedError>,
        started_at_ms: Option<u64>,
        finished_at_ms: Option<u64>,
    ) {
        let _ = self.sender.send(DomainProgress::Step {
            key: key.into(),
            status,
            detail,
            diagnostic,
            started_at_ms,
            finished_at_ms,
        });
    }
}
pub(in crate::control_plane) fn channel() -> (
    DomainProgressProducer,
    DomainProgressReceiver<DomainProgress>,
) {
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    (
        DomainProgressProducer { sender },
        DomainProgressReceiver::new(receiver),
    )
}
