use super::*;
use crate::runtime_log::host_diagnostics::record_observation;

const MAX_TIMED_OUT: usize = 128;
const RECEIPT_WINDOW: Duration = Duration::from_secs(300);

pub(super) fn not_sent(reply: &Value) -> bool {
    reply.get("result").is_none()
        && reply["error"]["notSent"].as_bool() == Some(true)
        && reply["error"]["message"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
}

struct TimedOutSend {
    at: Instant,
    session_id: Option<String>,
    reference: String,
}

impl TimedOutSend {
    fn observation(&self, id: u64, reply: Option<&Value>) -> Value {
        let run = reply
            .filter(|v| v.get("error").is_none() && v["result"]["accepted"] == true)
            .and_then(|v| v["result"]["runId"].as_str())
            .filter(|s| !s.trim().is_empty());
        let outcome = match reply {
            None => "timeout",
            Some(_) if run.is_some() => "accepted",
            Some(value) if not_sent(value) => "notSent",
            Some(_) => "unknown",
        };
        json!({
            "operation": "cursorSdkSendReceipt",
            "sessionId": self.session_id,
            "requestId": id,
            "reference": self.reference,
            "late": reply.is_some(),
            "outcome": outcome,
            "runId": run,
        })
    }
}

// One table per connection. Keep only correlation data, never the prompt,
// a live waiter or a reference to whichever turn owns the Session now.
#[derive(Default)]
pub(super) struct Receipts {
    timed_out: Mutex<BTreeMap<u64, TimedOutSend>>,
}

impl Receipts {
    pub(super) fn route(&self, routes: &Routes<'_, u64>, id: u64, value: Value) -> Option<Value> {
        let mut table = self
            .timed_out
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(sender) = routes.take_response(&id) {
            let _ = sender.send(value);
            return None;
        }
        let original = table.remove(&id)?;
        drop(table);
        (original.at.elapsed() <= RECEIPT_WINDOW).then(|| original.observation(id, Some(&value)))
    }

    pub(super) fn timeout(
        &self,
        routes: &Routes<'_, u64>,
        id: u64,
        session_id: Option<String>,
        receiver: &mpsc::Receiver<Value>,
    ) -> String {
        let original = TimedOutSend {
            at: Instant::now(),
            session_id,
            reference: uuid::Uuid::new_v4().to_string(),
        };
        let reference = original.reference.clone();
        let timeout = original.observation(id, None);
        let queued = self.retire(routes, id, receiver, original);
        record_observation("cursorSdkBridge", timeout);
        if let Some(observation) = queued {
            record_observation("cursorSdkBridge", observation);
        }
        reference
    }

    fn retire(
        &self,
        routes: &Routes<'_, u64>,
        id: u64,
        receiver: &mpsc::Receiver<Value>,
        original: TimedOutSend,
    ) -> Option<Value> {
        // Serialise take + send with retirement. If the reader already won
        // between recv_timeout and here, the reply is available without waiting.
        let mut table = self
            .timed_out
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if routes.take_response(&id).is_some() {
            table.retain(|_, send| send.at.elapsed() <= RECEIPT_WINDOW);
            if table.len() >= MAX_TIMED_OUT {
                table.pop_first();
            }
            table.insert(id, original);
            None
        } else {
            receiver
                .try_recv()
                .ok()
                .filter(|v| v["id"].as_u64() == Some(id))
                .map(|v| original.observation(id, Some(&v)))
        }
    }
}
