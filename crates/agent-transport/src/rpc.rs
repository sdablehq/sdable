use serde_json::Value;
use std::io::{self, Write};

pub fn write_rpc(writer: &mut impl Write, value: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    writer.write_all(&bytes)?;
    writer.write_all(b"\n")?;
    writer.flush()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonRpcEnvelope<'a> {
    Request {
        id: &'a Value,
        method: &'a str,
        params: Option<&'a Value>,
    },
    Notification {
        method: &'a str,
        params: Option<&'a Value>,
    },
    Response {
        id: &'a Value,
        result: Option<&'a Value>,
        error: Option<&'a Value>,
    },
    Invalid,
}

pub fn json_rpc_envelope(value: &Value) -> JsonRpcEnvelope<'_> {
    let Some(object) = value.as_object() else {
        return JsonRpcEnvelope::Invalid;
    };
    let method = match object.get("method") {
        Some(Value::String(name)) => Some(name.as_str()),
        Some(_) => return JsonRpcEnvelope::Invalid,
        None => None,
    };
    let id = object.get("id");
    let params = object.get("params");
    match (method, id) {
        (Some(method), Some(id)) => JsonRpcEnvelope::Request { id, method, params },
        (Some(method), None) => JsonRpcEnvelope::Notification { method, params },
        (None, Some(id)) if object.contains_key("result") || object.contains_key("error") => {
            JsonRpcEnvelope::Response {
                id,
                result: object.get("result"),
                error: object.get("error"),
            }
        }
        _ => JsonRpcEnvelope::Invalid,
    }
}
