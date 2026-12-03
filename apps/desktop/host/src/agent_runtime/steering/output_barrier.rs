use super::*;
const KEY: &str = "$sdableOutputBarrier";

impl AcpServer {
    pub(super) fn await_output_barrier(&self, session: &str) -> Result<(), ErrorInput> {
        let id = self.command_id();
        let (sender, receiver) = mpsc::channel();
        self.pending
            .lock()
            .map_err(|_| "ACP request lock poisoned")?
            .insert(id, sender);
        let result = (|| {
            let active = self
                .by_session
                .lock()
                .map_err(|_| "ACP Session route lock poisoned")?;
            let route = active
                .get(session)
                .ok_or("Steering output route already ended")?;
            route.send(json!({ KEY: id })).map_err(ErrorInput::source)?;
            drop(active);
            let response = receiver
                .recv_timeout(Duration::from_secs(10))
                .map_err(ErrorInput::source)?;
            if response.get(KEY).and_then(Value::as_i64) != Some(id) {
                return Err(
                    super::super::acp_transport::readers::closed_error(&response)
                        .map(ErrorInput::from)
                        .unwrap_or_else(|| "Steering output route closed".into()),
                );
            }
            Ok(())
        })();
        self.pending
            .lock()
            .map_err(|_| "ACP request lock poisoned")?
            .remove(&id);
        result.map_err(|error: ErrorInput| {
            self.request_failure(
                error,
                "_session/steering",
                Some(id),
                "output",
                Some(session),
            )
        })
    }

    pub(in crate::agent_runtime) fn complete_output_barrier(
        &self,
        value: &Value,
    ) -> Result<bool, ErrorInput> {
        let Some(id) = value.get(KEY).and_then(Value::as_i64) else {
            return Ok(false);
        };
        if let Some(waiter) = self
            .pending
            .lock()
            .map_err(|_| "ACP request lock poisoned")?
            .remove(&id)
        {
            let _ = waiter.send(value.clone());
        }
        Ok(true)
    }
}
