//! A Host handshake is independent of permission to enumerate, capture or act.
use super::indicator::WindowTarget;
use sdable_core::error::ErrorInput;
use serde_json::Value;
use std::{
    io::{self, Write},
    time::{Duration, Instant},
};

pub(super) fn confirm_host<T: Write>(
    pipe: &mut T,
    deadline: Instant,
    mut read: impl FnMut(&mut T, &mut [u8]) -> io::Result<usize>,
) -> Result<(), ErrorInput> {
    const MAX: usize = 64 * 1024;
    pipe.write_all(b"{\"method\":\"authorization_status\"}\n")?;
    let mut reply = Vec::new();
    let mut buf = [0u8; 4096];
    while Instant::now() < deadline {
        let n = match read(pipe, &mut buf) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            other => other?,
        };
        if n == 0 || reply.len() + n > MAX {
            return Err("Missing or oversized CUA handshake".into());
        }
        reply.extend_from_slice(&buf[..n]);
        if !buf[..n].contains(&b'\n') {
            continue;
        }
        let value: Value = serde_json::from_slice(&reply)?;
        let status = &value["result"];
        if value["ok"] != true
            || status["session_mode_delegation_ready"] != true
            || status["session_mode_delegation_enabled"] != true
            || status["session_mode_binding"] != "authenticated_embedded_host_connection"
        {
            return Err("CUA did not recognize the embedded Host".into());
        }
        return Ok(());
    }
    Err("CUA Host handshake timed out".into())
}

pub(super) fn observes_window(request: &Value) -> bool {
    matches!(
        request["arguments"]["name"].as_str(),
        Some("get_window_state" | "verify_state")
    )
}

// Observation may bind a new window. Input may only use the last acknowledged
// indicator target, even if another top-level window belongs to the same PID.
pub(super) fn requested_window(
    request: &Value,
    scope: &Value,
    current: Option<WindowTarget>,
) -> Result<Option<WindowTarget>, ErrorInput> {
    if request["action"] != "nativeTool" {
        return Ok(None);
    }
    let tool = &request["arguments"];
    let args = &tool["arguments"];
    if !args.is_object() || args.get("pid").is_some_and(|pid| pid != &scope["pid"]) {
        return Err("CUA target differs from the connected process".into());
    }
    if tool["name"] == "list_windows" {
        return Ok(None);
    }
    let target = WindowTarget::new(&args["window_id"], &scope["pid"])?;
    if !observes_window(request) && current != Some(target) {
        return Err("Observe this window before sending native input".into());
    }
    Ok(Some(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn handshake_requires_trusted_binding_and_bounded_response() {
        fn probe(body: &[u8]) -> bool {
            let mut sent = Vec::new();
            let mut chunks = body.chunks(7);
            let result = confirm_host(
                &mut sent,
                Instant::now() + Duration::from_secs(2),
                |_, buf| {
                    let chunk = chunks.next().unwrap_or_default();
                    buf[..chunk.len()].copy_from_slice(chunk);
                    Ok(chunk.len())
                },
            );
            assert_eq!(sent, b"{\"method\":\"authorization_status\"}\n");
            result.is_ok()
        }
        let mut reply = json!({"ok":true,"result":{"session_mode_delegation_ready":true,
            "session_mode_delegation_enabled":true,"session_mode_binding":"authenticated_embedded_host_connection"}});
        assert!(probe(format!("{reply}\n").as_bytes()));
        assert!(!probe(reply.to_string().as_bytes()));
        reply["result"]["session_mode_binding"] = json!("other");
        assert!(!probe(format!("{reply}\n").as_bytes()));
        assert!(!probe(b"{\"ok\":false}\n"));
        assert!(!probe(&vec![b'a'; 65537]));
        assert!(
            confirm_host(
                &mut Vec::new(),
                Instant::now() + Duration::from_millis(15),
                |_, _| Err(io::ErrorKind::WouldBlock.into())
            )
            .is_err()
        );
    }

    #[test]
    fn input_requires_an_acknowledged_matching_window() {
        let scope = json!({"pid":36});
        let mut request = json!({"action":"nativeTool","arguments":{"name":"get_window_state","arguments":{"pid":36,"window_id":12}}});
        let target = requested_window(&request, &scope, None).unwrap().unwrap();
        request["arguments"]["name"] = json!("click");
        assert!(requested_window(&request, &scope, None).is_err());
        assert_eq!(
            requested_window(&request, &scope, Some(target)).unwrap(),
            Some(target)
        );
        for args in [
            json!({"window_id":13}),
            json!({"pid":37,"window_id":12}),
            json!({"pid":36}),
            json!({"window_id":0}),
        ] {
            request["arguments"]["arguments"] = args;
            assert!(requested_window(&request, &scope, Some(target)).is_err());
        }
    }
}
