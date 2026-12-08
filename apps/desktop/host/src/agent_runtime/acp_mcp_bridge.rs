use super::*;
use sdable_core::error::ErrorInput;
use std::net::{TcpListener, TcpStream};
mod connection;
mod listener;
mod request;
mod threads;
use connection::Connection;
pub(super) use listener::ProviderMcpListener;
#[cfg(any(test, feature = "definition-command-test-support"))]
pub(crate) use request::bridge_response;
use threads::BridgeThreads;

#[derive(Debug)]
pub(super) struct AcpMcpBridge {
    pub(super) endpoint: String,
    pub(super) token: String,
    threads: Arc<BridgeThreads>,
    provider: Arc<ProviderMcpListener>,
    _route: Arc<listener::BridgeRoute>,
    #[cfg(test)]
    owns_listener: bool,
}

impl AcpMcpBridge {
    #[cfg(test)]
    pub(super) fn start(session_id: String) -> Result<Self, ErrorInput> {
        let provider = ProviderMcpListener::start("test")?;
        let mut bridge = Self::attach(provider, session_id)?;
        bridge.owns_listener = true;
        Ok(bridge)
    }

    pub(super) fn attach(provider: Arc<ProviderMcpListener>, session_id: String) -> Result<Self, ErrorInput> {
        let token = uuid::Uuid::new_v4().simple().to_string();
        let threads = Arc::new(BridgeThreads::new(session_id.clone()));
        let route = Arc::new(listener::BridgeRoute { session: session_id.clone(), owner: Arc::clone(&threads) });
        let notify_owner = Arc::clone(&threads);
        if let Err(error) = threads.start("mcpNotifications", true, move || {
            let mut seen = mcp_registry::revision(&session_id);
            while let Some(revision) =
                mcp_registry::wait_for_change(&session_id, seen, notify_owner.running())
            {
                seen = revision;
                notify_owner.broadcast_tools_changed();
            }
            Ok(())
        }) {
            return Err(close_after_start_failure(&threads, error));
        }
        if let Err(error) = provider.register(token.clone(), &route) {
            return Err(close_after_start_failure(&threads, error));
        }
        Ok(Self {
            endpoint: provider.endpoint.clone(), token, threads, provider, _route: route,
            #[cfg(test)] owns_listener: false,
        })
    }

    pub(super) fn is_running(&self) -> bool {
        self.provider.is_running() && self.threads.is_running()
    }

    pub(super) fn close(&self) -> Result<(), ErrorInput> {
        self.provider.unregister(&self.token);
        let result = self.threads.close();
        #[cfg(test)]
        if self.owns_listener {
            return result.and(self.provider.close());
        }
        result
    }

    pub(super) fn retry_close(&self) -> Result<(), ErrorInput> {
        self.provider.unregister(&self.token);
        self.threads.retry_close()
    }

    pub(super) fn try_begin_idle_close(&self, selected_at: Instant) -> Result<bool, ErrorInput> {
        self.threads.try_begin_idle_close(selected_at)
    }

    pub(super) fn request_activity(&self) -> (usize, Option<Instant>) {
        self.threads.request_activity()
    }

    #[cfg(test)]
    pub(super) fn has_received_close(&self) -> bool {
        !self.threads.is_running() && self.threads.handles_empty()
    }

    #[cfg(test)]
    pub(crate) fn is_running_for_test(&self) -> bool {
        self.is_running()
    }

    #[cfg(test)]
    pub(super) fn fail_listener_for_test(&self, error: std::io::Error) {
        self.provider.fail_for_test(error);
    }
}

fn close_after_start_failure(threads: &BridgeThreads, error: ErrorInput) -> ErrorInput {
    let rejected = error.is_rejection();
    let mut primary = sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error);
    if let Err(error) = threads.close() {
        let mut closing =
            sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error);
        if rejected {
            closing.handling_failed(primary);
            return closing.into();
        }
        primary.handling_failed(closing);
    }
    primary.into()
}

impl Drop for AcpMcpBridge {
    fn drop(&mut self) {
        if let Err(error) = self.close() {
            let mut error =
                sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error);
            crate::runtime_log::host_diagnostics::record(&mut error);
        }
    }
}

fn serve_bridge_client(
    reader: impl BufRead,
    session_id: &str,
    token: &str,
    connection: Arc<Connection>,
    threads: Arc<BridgeThreads>,
) -> Result<(), ErrorInput> {
    for line in reader.lines() {
        let line = line.map_err(ErrorInput::from)?;
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if request.get("token").and_then(Value::as_str) != Some(token) {
            continue;
        }
        if request.get("authenticate").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if let Some(cancel) = request.get("cancel") {
            connection.cancel(&cancel.to_string());
            continue;
        }
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let usage = threads.admit_request()?;
        let pending = connection.register(id.to_string())?;
        let (surface, observer, report) = mcp_registry::delivery_surface(session_id);
        let session_id = session_id.to_owned();
        let connection = Arc::clone(&connection);
        threads.start(
            "mcpRequest",
            false,
            std::panic::AssertUnwindSafe(move || {
                let _usage = usage;
                let result = agents::with_tool_request(pending.cancellation.clone(), || {
                    request::bridge_response_for_surface(
                        &session_id,
                        &request,
                        surface,
                        report.clone(),
                    )
                });
                if pending.cancellation.is_cancelled() && !connection.is_closed() {
                    return Ok(());
                }
                deliver_response(&connection, id, result, observer, report)
            }),
        )?;
    }
    Ok(())
}

fn deliver_response(
    connection: &Connection,
    id: Value,
    response: request::BridgeResponse,
    observer: Option<mcp_registry::DeliveryObserver>,
    report: Option<mcp_registry::FailureReporter>,
) -> Result<(), ErrorInput> {
    let primary = response.primary;
    let reply = response.reply;
    let response = reply.frame(id);
    let delivered = connection.send(&response).map_err(|error| {
        let mut primary =
            sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error);
        if let Err(error) = connection.close() {
            primary.handling_failed(
                sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error),
            );
        }
        ErrorInput::from(primary)
    });
    let delivered = delivered.and_then(|()| {
        if let (Some(observer), request::BridgeReply::Result(result)) = (observer, &reply) {
            observer(result)?;
        }
        Ok(())
    });
    if let Err(error) = delivered {
        let transport =
            sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error);
        let failure = if let Some(mut primary) = primary {
            primary.handling_failed(transport);
            primary
        } else {
            transport
        };
        let failure = report
            .as_ref()
            .map_or(failure.clone(), |report| report(failure));
        return Err(failure.into());
    }
    Ok(())
}

#[cfg(test)]
mod authentication_tests;
#[cfg(test)]
mod close_tests;
#[cfg(test)]
mod concurrency_tests;
#[cfg(test)]
mod replay_tests;
