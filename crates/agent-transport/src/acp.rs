use serde_json::{Value, json};

pub const PROTOCOL_VERSION: i64 = 1;

pub fn initialize(id: i64, client_info: Value, capabilities: Value) -> Value {
    json!({
        "jsonrpc": "2.0", "id": id, "method": "initialize",
        "params": {
            "protocolVersion": PROTOCOL_VERSION,
            "clientInfo": client_info,
            "clientCapabilities": capabilities
        }
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum VersionError {
    Missing,
    Unsupported(i64),
}

pub fn verify_version(result: &Value) -> Result<(), VersionError> {
    match result.get("protocolVersion").and_then(Value::as_i64) {
        Some(PROTOCOL_VERSION) => Ok(()),
        Some(other) => Err(VersionError::Unsupported(other)),
        None => Err(VersionError::Missing),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcpSessionRestoreMethod {
    Load,
    Resume,
}

impl AcpSessionRestoreMethod {
    pub fn wire_method(self) -> &'static str {
        match self {
            Self::Load => "session/load",
            Self::Resume => "session/resume",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AcpNegotiatedCapabilities {
    pub restore: Option<AcpSessionRestoreMethod>,
    pub resume_session: bool,
    pub close_session: bool,
    pub prompt_image: bool,
}

impl AcpNegotiatedCapabilities {
    pub fn from_initialize(result: &Value) -> Self {
        let enabled = |value: Option<&Value>| {
            value.is_some_and(|value| !value.is_null() && value.as_bool() != Some(false))
        };
        let resume_session =
            enabled(result.pointer("/agentCapabilities/sessionCapabilities/resume"));
        let restore = if enabled(result.pointer("/agentCapabilities/loadSession"))
            || enabled(result.get("loadSession"))
        {
            Some(AcpSessionRestoreMethod::Load)
        } else if resume_session {
            Some(AcpSessionRestoreMethod::Resume)
        } else {
            None
        };
        Self {
            restore,
            resume_session,
            close_session: enabled(result.pointer("/agentCapabilities/sessionCapabilities/close")),
            prompt_image: enabled(result.pointer("/agentCapabilities/promptCapabilities/image")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcpAuthMethod {
    pub id: String,
    pub name: String,
    pub kind: Option<String>,
}

impl AcpAuthMethod {
    pub fn from_initialize(result: &Value) -> Vec<Self> {
        result
            .get("authMethods")
            .and_then(Value::as_array)
            .map(|methods| {
                methods
                    .iter()
                    .filter_map(|method| {
                        let id = method
                            .get("id")
                            .or_else(|| method.get("methodId"))
                            .and_then(Value::as_str)?
                            .to_string();
                        let name = method
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or(id.as_str())
                            .to_string();
                        Some(Self {
                            id,
                            name,
                            kind: method
                                .get("type")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn requires_terminal(&self) -> bool {
        self.kind.as_deref() == Some("terminal")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ToolCallKey {
    session: String,
    call: String,
}

impl ToolCallKey {
    pub fn new(session: &str, call: &str) -> Self {
        Self {
            session: session.to_owned(),
            call: call.to_owned(),
        }
    }

    pub fn from_permission(request: &Value) -> Option<Self> {
        Some(Self::new(
            request.pointer("/params/sessionId")?.as_str()?,
            request.pointer("/params/toolCall/toolCallId")?.as_str()?,
        ))
    }
}

pub fn cancel_prompt(request: i64, session: &str) -> [Value; 2] {
    [
        json!({"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":request}}),
        json!({"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":session}}),
    ]
}
