use super::connection_capabilities::ConnectionCapability;
use super::*;
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};

pub(super) const HISTORY_READ_KEY: &str = "sdable.com/history-read";
const HISTORY_READ_VERSION: u64 = 1;
pub(super) const HISTORY_READ_METHOD: &str = "_sdable/read-history";

pub(super) fn failure(
    input: ErrorInput,
    request: &AgentNativeHistoryRequest,
    phase: &str,
) -> ErrorInput {
    let mut error = sdable_core::error::ErrorScope::named("list_agent_events").capture(input);
    error.context["nativeHistory"] = json!({
        "providerSessionId": request.session_id, "scope": request.scope,
        "turnId": request.turn_id, "cursor": request.cursor, "phase": phase,
    });
    error.into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentNativeHistoryScope {
    Messages,
    ExactTurn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentNativeHistoryRequest {
    pub version: u64,
    pub session_id: String,
    pub scope: AgentNativeHistoryScope,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    pub cursor: Option<String>,
    pub limit: usize,
    #[serde(skip)]
    pub window_generation: Option<u64>,
    #[serde(skip)]
    pub message_revisions: Option<BTreeMap<String, u64>>,
}

impl AgentNativeHistoryRequest {
    pub fn latest(session_id: &str, limit: usize) -> Self {
        Self {
            version: HISTORY_READ_VERSION,
            session_id: session_id.to_owned(),
            scope: AgentNativeHistoryScope::Messages,
            turn_id: None,
            cursor: None,
            limit,
            window_generation: None,
            message_revisions: None,
        }
    }

    fn validate(&self) -> Result<(), ErrorInput> {
        if self.version != HISTORY_READ_VERSION
            || self.session_id.is_empty()
            || !(1..=50).contains(&self.limit)
            || self.cursor.as_ref().is_some_and(String::is_empty)
            || match self.scope {
                AgentNativeHistoryScope::Messages => self.turn_id.is_some(),
                AgentNativeHistoryScope::ExactTurn => {
                    self.turn_id.as_ref().is_none_or(String::is_empty)
                }
            }
        {
            return Err("Invalid native history page scope".into());
        }
        Ok(())
    }

    pub fn exact_turn(session_id: &str, turn_id: &str, limit: usize) -> Self {
        let mut request = Self::latest(session_id, limit);
        request.scope = AgentNativeHistoryScope::ExactTurn;
        request.turn_id = Some(turn_id.to_owned());
        request
    }
}

#[derive(Debug, Clone)]
pub struct AgentNativeHistoryPage {
    pub request: AgentNativeHistoryRequest,
    pub messages: Vec<ReplayedMessage>,
    pub native_tool_bindings: Vec<crate::agents::AgentNativeToolBinding>,
    pub next_cursor: Option<String>,
    pub backwards_cursor: Option<String>,
    pub has_earlier: bool,
    pub range_complete: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageResponse {
    version: u64,
    session_id: String,
    scope: AgentNativeHistoryScope,
    turn_id: Option<String>,
    next_cursor: Option<String>,
    backwards_cursor: Option<String>,
    has_earlier: bool,
    range_complete: bool,
    updates: Vec<Value>,
}

impl PageResponse {
    fn project(
        self,
        request: AgentNativeHistoryRequest,
        provider: AcpProviderId,
        connection_capabilities: Arc<Mutex<connection_capabilities::ConnectionCapabilities>>,
    ) -> Result<AgentNativeHistoryPage, ErrorInput> {
        let route = request.clone();
        self.project_inner(request, provider, connection_capabilities)
            .map_err(|error| failure(error, &route, "projection"))
    }

    fn project_inner(
        self,
        request: AgentNativeHistoryRequest,
        provider: AcpProviderId,
        connection_capabilities: Arc<Mutex<connection_capabilities::ConnectionCapabilities>>,
    ) -> Result<AgentNativeHistoryPage, ErrorInput> {
        if self.version != request.version
            || self.session_id != request.session_id
            || self.scope != request.scope
            || self.turn_id != request.turn_id
            || self.next_cursor.as_ref().is_some_and(String::is_empty)
            || self.backwards_cursor.as_ref().is_some_and(String::is_empty)
            || self.has_earlier != self.next_cursor.is_some()
            || self.range_complete
                != (request.scope == AgentNativeHistoryScope::Messages
                    || self.next_cursor.is_none())
        {
            return Err("Native history page returned another identity or scope".into());
        }
        let mut replay =
            super::acp_history_replay::ReplayMessages::new(Arc::clone(&connection_capabilities));
        for update in self.updates {
            let facts = super::native_facts::NativeFacts::from_update(&update, provider)?;
            if request.scope == AgentNativeHistoryScope::ExactTurn && facts.is_none() {
                return Err("Exact Turn history update omitted its native identity".into());
            }
            if let Some(facts) = facts {
                if facts.session_id != request.session_id
                    || request
                        .turn_id
                        .as_ref()
                        .is_some_and(|id| id != &facts.turn.id)
                {
                    return Err("Native history update escaped its requested scope".into());
                }
            }
            replay.update(
                &json!({"method":"session/update", "params":{
                    "sessionId":request.session_id, "update":update,
                }}),
                provider,
            )?;
        }
        if request.scope == AgentNativeHistoryScope::ExactTurn
            && !connection_capabilities
                .lock()
                .map_err(|_| "Connection capability lock poisoned")?
                .supports(ConnectionCapability::NativeTurnFacts)
        {
            return Err("Exact Turn history native identity capability is unavailable".into());
        }
        let native_tool_bindings = replay.native_tool_bindings();
        Ok(AgentNativeHistoryPage {
            request,
            messages: replay.finish()?,
            native_tool_bindings,
            next_cursor: self.next_cursor,
            backwards_cursor: self.backwards_cursor,
            has_earlier: self.has_earlier,
            range_complete: self.range_complete,
        })
    }
}

#[derive(Default)]
pub(super) struct NativeReads {
    requests: Mutex<BTreeMap<String, Arc<NativeRead>>>,
}
#[derive(Default)]
struct NativeRead {
    result: Mutex<Option<Result<AgentHistoryReadResult, ErrorInput>>>,
    changed: std::sync::Condvar,
}
impl NativeReads {
    fn run(
        &self,
        key: String,
        read: impl FnOnce() -> Result<AgentHistoryReadResult, ErrorInput>,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        let (shared, owner) = {
            let mut requests = self
                .requests
                .lock()
                .map_err(|_| "Native history request lock poisoned")?;
            match requests.get(&key) {
                Some(shared) => (Arc::clone(shared), false),
                None => {
                    let shared = Arc::new(NativeRead::default());
                    requests.insert(key.clone(), Arc::clone(&shared));
                    (shared, true)
                }
            }
        };
        if owner {
            let result = read();
            *shared
                .result
                .lock()
                .map_err(|_| "Native history result lock poisoned")? = Some(result.clone());
            shared.changed.notify_all();
            self.requests
                .lock()
                .map_err(|_| "Native history request lock poisoned")?
                .remove(&key);
            result
        } else {
            let result = shared
                .result
                .lock()
                .map_err(|_| "Native history result lock poisoned")?;
            let (result, _) = shared
                .changed
                .wait_timeout_while(result, ACP_STARTUP_TIMEOUT, |result| result.is_none())
                .map_err(|_| "Native history wait lock poisoned")?;
            result
                .clone()
                .unwrap_or_else(|| Err("Native history request has not settled".into()))
        }
    }
}

impl AcpHost {
    pub(super) fn history_read_mode(
        &self,
        session_id: &str,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadMode, ErrorInput> {
        let retained = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get(session_id)
            .cloned()
            .filter(|server| server.is_alive() && server.process.accepts_work());
        let server = match retained {
            Some(server) => server,
            None => {
                self.acquire_session_server(session_id, model, permission_mode)?
                    .0
            }
        };
        if server.supports_capability(ConnectionCapability::PaginatedHistory)? {
            return Ok(AgentHistoryReadMode::Paginated);
        }
        if server.supports_capability(ConnectionCapability::FullHistoryReplay)? {
            return Ok(AgentHistoryReadMode::FullReplay);
        }
        if server.initialized_capabilities.protocol.restore
            == Some(acp_contract::AcpSessionRestoreMethod::Resume)
        {
            return Ok(AgentHistoryReadMode::ResumeOnly);
        }
        Ok(AgentHistoryReadMode::Unsupported)
    }

    pub(super) fn read_native_history_page(
        &self,
        session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        request: AgentNativeHistoryRequest,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        request
            .validate()
            .map_err(|error| failure(error, &request, "request"))?;
        let route = request.clone();
        let key = json!([session_id, cwd, request.window_generation, request]).to_string();
        self.native_reads
            .run(key, || {
                self.read_native_history_page_inner(
                    session_id,
                    cwd,
                    model,
                    permission_mode,
                    request,
                )
            })
            .map_err(|error| failure(error, &route, "read"))
    }

    fn read_native_history_page_inner(
        &self,
        session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        request: AgentNativeHistoryRequest,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        let existing = self
            .sessions
            .lock()
            .map_err(|_| "ACP Session lock poisoned")?
            .get(session_id)
            .cloned();
        if existing.as_ref().is_some_and(|record| {
            record.provider_session_id != request.session_id || record.cwd != cwd
        }) {
            return Err(
                "Bound Provider Session identity changed before native history read".into(),
            );
        }
        let retained = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get(session_id)
            .cloned()
            .filter(|server| server.is_alive() && server.process.accepts_work());
        let server = match retained {
            Some(server) => server,
            None => {
                self.acquire_session_server(session_id, model, permission_mode)?
                    .0
            }
        };
        if !server.supports_capability(ConnectionCapability::PaginatedHistory)?
            || request.scope == AgentNativeHistoryScope::ExactTurn
                && !server.supports_capability(ConnectionCapability::ExactTurnHistory)?
        {
            return Ok(AgentHistoryReadResult::Unsupported);
        }
        server
            .read_native_page(request)
            .map(AgentHistoryReadResult::Page)
    }
}

impl AcpServer {
    fn read_native_page(
        &self,
        request: AgentNativeHistoryRequest,
    ) -> Result<AgentNativeHistoryPage, ErrorInput> {
        request
            .validate()
            .map_err(|error| failure(error, &request, "request"))?;
        let value = self
            .read_only_request(HISTORY_READ_METHOD, json!(request))
            .map_err(|error| failure(error, &request, "response"))?;
        let page: PageResponse = serde_json::from_value(value)
            .map_err(|error| failure(ErrorInput::source(error), &request, "decode"))?;
        page.project(
            request,
            self.provider,
            Arc::clone(&self.connection_capabilities),
        )
    }
}

pub(super) fn paginated_supported(capabilities: &Value) -> bool {
    capabilities
        .pointer("/_meta")
        .and_then(|meta| meta.get(HISTORY_READ_KEY))
        .is_some_and(|capability| {
            capability.get("version").and_then(Value::as_u64) == Some(HISTORY_READ_VERSION)
                && capability
                    .pointer("/pagination/version")
                    .and_then(Value::as_u64)
                    == Some(HISTORY_READ_VERSION)
                && capability
                    .pointer("/pagination/method")
                    .and_then(Value::as_str)
                    == Some(HISTORY_READ_METHOD)
        })
}

pub(super) fn exact_turn_supported(capabilities: &Value) -> bool {
    capabilities
        .pointer("/_meta")
        .and_then(|meta| meta.get(HISTORY_READ_KEY))
        .is_some_and(|capability| {
            capability.get("version").and_then(Value::as_u64) == Some(HISTORY_READ_VERSION)
                && capability
                    .pointer("/exactTurn/version")
                    .and_then(Value::as_u64)
                    == Some(1)
        })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod observation_tests;
