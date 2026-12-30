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

    #[cfg(test)]
    pub(super) fn pending_references(&self) -> Vec<String> {
        self.timed_out
            .lock()
            .unwrap()
            .values()
            .map(|send| send.reference.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_original_connection_can_audit_the_late_receipt_once() {
        let routes = Routes {
            pending: &Mutex::new(BTreeMap::new()),
            sessions: &Mutex::new(BTreeMap::new()),
            alive: &AtomicBool::new(true),
        };
        let receipts = Receipts::default();
        let receiver = routes.register(7).unwrap();
        let reference = receipts.timeout(&routes, 7, Some("original".into()), &receiver);
        let reply = json!({"id":7,"result":{"accepted":true,"runId":"old","text":"private"}});
        assert!(
            Receipts::default()
                .route(&routes, 7, reply.clone())
                .is_none()
        );
        assert!(receipts.route(&routes, 8, json!({"id":8})).is_none());
        let observed = receipts.route(&routes, 7, reply.clone()).unwrap();
        assert_eq!(observed["reference"], reference);
        assert_eq!(observed["sessionId"], "original");
        assert_eq!(observed["requestId"], 7);
        assert_eq!(observed["late"], true);
        assert_eq!(observed["outcome"], "accepted");
        assert_eq!(observed["runId"], "old");
        assert!(!observed.to_string().contains("private"));
        assert!(receipts.route(&routes, 7, reply).is_none());
    }

    #[test]
    fn timeout_racing_a_queued_reply_still_checks_the_original_without_waiting() {
        let routes = Routes {
            pending: &Mutex::new(BTreeMap::new()),
            sessions: &Mutex::new(BTreeMap::new()),
            alive: &AtomicBool::new(true),
        };
        let receipts = Receipts::default();
        for (reply, expected) in [
            (
                json!({"id":2,"error":{"message":"rejected","notSent":true}}),
                "notSent",
            ),
            (
                json!({"id":2,"error":null,"result":{"accepted":true,"runId":"old"}}),
                "unknown",
            ),
            (
                json!({"id":2,"result":{"accepted":true,"runId":" "}}),
                "unknown",
            ),
        ] {
            let receiver = routes.register(2).unwrap();
            assert!(receipts.route(&routes, 2, reply).is_none());
            let original = TimedOutSend {
                at: Instant::now(),
                session_id: Some("s".into()),
                reference: "first".into(),
            };
            let observed = receipts.retire(&routes, 2, &receiver, original).unwrap();
            assert_eq!(observed["reference"], "first");
            assert_eq!(observed["outcome"], expected);
            assert!(observed["runId"].is_null());
            assert!(receipts.pending_references().is_empty());
        }
    }

    #[test]
    fn unacknowledged_sends_have_bounded_diagnostic_retention() {
        let routes = Routes {
            pending: &Mutex::new(BTreeMap::new()),
            sessions: &Mutex::new(BTreeMap::new()),
            alive: &AtomicBool::new(true),
        };
        let receipts = Receipts::default();
        for id in 0..=MAX_TIMED_OUT as u64 {
            let receiver = routes.register(id).unwrap();
            let original = TimedOutSend {
                at: Instant::now(),
                session_id: None,
                reference: id.to_string(),
            };
            assert!(receipts.retire(&routes, id, &receiver, original).is_none());
        }
        assert_eq!(receipts.pending_references().len(), MAX_TIMED_OUT);
        assert!(receipts.route(&routes, 0, json!({"id":0})).is_none());
        receipts.timed_out.lock().unwrap().get_mut(&1).unwrap().at -= RECEIPT_WINDOW;
        assert!(receipts.route(&routes, 1, json!({"id":1})).is_none());
        assert!(routes.pending.lock().unwrap().is_empty());
    }
}
