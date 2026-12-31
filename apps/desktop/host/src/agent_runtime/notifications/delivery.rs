use super::{Notification, Probe, Source, Timing};
use crate::agent_runtime::acp_process::AcpProcess;
use serde_json::{Value, json};
use std::{
    sync::{Arc, atomic::Ordering, mpsc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub(in crate::agent_runtime) const METHOD: &str = "_sdable/notifications";
const META: &str = "sdable.com/notifications";
const MAX_WAIT: Duration = Duration::from_millis(1250);

struct Pending {
    id: Value,
    probe: Probe,
    reply: mpsc::Receiver<Option<Notification<String>>>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.probe.cancelled.store(true, Ordering::Release);
    }
}

/// Only the current dispatch writes to the transport. Workers own no session route.
pub(in crate::agent_runtime) struct Window<'a> {
    token: String,
    source: &'a Source,
    offered: Option<(&'static str, String)>,
    pending: Option<Pending>,
}

impl<'a> Window<'a> {
    pub(in crate::agent_runtime) fn open(source: &'a Source, params: &mut Value) -> Self {
        let token = uuid::Uuid::new_v4().to_string();
        params["_meta"][META] = json!({"version":1,"token":token});
        Self {
            token,
            source,
            offered: None,
            pending: None,
        }
    }

    pub(in crate::agent_runtime) fn request(&mut self, process: &AcpProcess, rpc: &Value) -> bool {
        self.dispatch(rpc, |work| process.start_notification(work).is_ok())
    }

    pub(super) fn dispatch(
        &mut self,
        rpc: &Value,
        start: impl FnOnce(Box<dyn FnOnce() + Send>) -> bool,
    ) -> bool {
        let params = &rpc["params"];
        if self.pending.is_some() || params["token"].as_str() != Some(&self.token) {
            return false;
        }
        let wait = params["expiresAt"].as_u64().map_or(MAX_WAIT, |ms| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            Duration::from_millis(ms)
                .saturating_sub(now + Duration::from_millis(100))
                .min(MAX_WAIT)
        });
        if wait.is_zero() {
            return false;
        }
        let probe = Probe::new(wait);
        let (tx, reply) = mpsc::sync_channel(1);
        let source = Arc::clone(self.source);
        let check = probe.clone();
        if !start(Box::new(move || {
            let result = check.active().then(|| source(check)).flatten();
            let _ = tx.send(result);
        })) {
            return false;
        }
        self.pending = Some(Pending {
            id: rpc["id"].clone(),
            probe,
            reply,
        });
        true
    }

    pub(in crate::agent_runtime) fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    pub(in crate::agent_runtime) fn completed(&mut self) -> Option<Value> {
        let pending = self.pending.as_ref()?;
        let notice = match pending.reply.try_recv() {
            Ok(value) if pending.probe.active() => value,
            Err(mpsc::TryRecvError::Empty) if pending.probe.active() => return None,
            _ => None,
        };
        let id = pending.id.clone();
        self.pending = None;
        let result = notice.and_then(|notice| self.offer(notice));
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }

    fn offer(&mut self, notice: Notification<String>) -> Option<Value> {
        let key = (notice.field, notice.revision.clone());
        if self.offered.as_ref() == Some(&key) || notice.timing != Timing::Earliest {
            return None;
        }
        let result =
            json!({"instructions":notice.guidance, "context":{(notice.field):notice.data}});
        if result.to_string().len() > 8192 {
            return None;
        }
        self.offered = Some(key);
        Some(result)
    }
}
