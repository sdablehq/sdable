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

// The Windows worker accepts a strict subset of the upstream catalog.
pub(super) fn window_tools() -> Vec<super::capabilities::NativeTool> {
    use super::capabilities::NativeTool;
    use serde_json::json;
    vec![
        NativeTool {
            name: "get_window_state".into(),
            description: "Observe the approved window's accessibility tree without a screenshot. Use the returned snapshot and element token for one input.".into(),
            input_schema: json!({
                "type":"object", "additionalProperties":false,
                "required":["pid","window_id","include_screenshot"],
                "properties":{
                    "pid":{"type":"integer"}, "window_id":{"type":"integer"},
                    "max_depth":{"type":"integer"}, "max_elements":{"type":"integer"},
                    "include_accessibility_tree":{"type":"boolean","enum":[true]},
                    "include_screenshot":{"type":"boolean","enum":[false]}
                }
            }),
        },
        NativeTool {
            name: "set_value".into(),
            description: "Set a value on an enabled element offering set_value in the latest observation. Observe again after every attempt.".into(),
            input_schema: json!({
                "type":"object", "additionalProperties":false,
                "required":["pid","window_id","snapshot_id","element_token","value"],
                "properties":{
                    "pid":{"type":"integer"}, "window_id":{"type":"integer"},
                    "snapshot_id":{"type":"string"}, "element_token":{"type":"string"},
                    "value":{"type":"string"}
                }
            }),
        },
    ]
}

// A grant never follows focus. A new modal or a new generation needs a new
// driver. A snapshot is consumed before dispatch, including failed input.
#[derive(Default)]
pub(super) struct WindowGrant {
    observation: Option<(WindowTarget, String, Vec<String>)>,
}

impl WindowGrant {
    pub(super) fn admit(
        &mut self,
        request: &Value,
        scope: &Value,
        indicator: Option<WindowTarget>,
    ) -> Result<WindowTarget, ErrorInput> {
        let previous = self.observation.take();
        let tool = &request["arguments"];
        let args = &tool["arguments"];
        let target = WindowTarget::new(&scope["windowId"], &scope["pid"])?;
        if request["action"] != "nativeTool"
            || args["window_id"] != scope["windowId"]
            || args.get("pid").is_some_and(|pid| pid != &scope["pid"])
        {
            return Err("CUA target differs from the approved window".into());
        }
        let fields = args.as_object().ok_or("Invalid window arguments")?;
        match tool["name"].as_str() {
            Some("get_window_state")
                if fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "pid"
                            | "window_id"
                            | "max_depth"
                            | "max_elements"
                            | "include_accessibility_tree"
                            | "include_screenshot"
                    )
                }) && args["include_screenshot"] == false
                    && args
                        .get("include_accessibility_tree")
                        .is_none_or(|v| v == true) =>
            {
                Ok(target)
            }
            Some("set_value")
                if indicator == Some(target)
                    && fields.keys().all(|key| {
                        matches!(
                            key.as_str(),
                            "pid" | "window_id" | "snapshot_id" | "element_token" | "value"
                        )
                    })
                    && args["value"].is_string()
                    && previous.is_some_and(|(window, snapshot, tokens)| {
                        window == target
                            && args["snapshot_id"] == snapshot
                            && tokens
                                .iter()
                                .any(|t| args["element_token"].as_str() == Some(t))
                    }) =>
            {
                Ok(target)
            }
            _ => Err("Windows input requires a fresh observed element and a live indicator".into()),
        }
    }

    pub(super) fn remember(
        &mut self,
        target: WindowTarget,
        result: &Value,
    ) -> Result<(), ErrorInput> {
        self.observation = None;
        let state = &result["structuredContent"];
        if result["isError"] == true
            || state["pid"] != target.pid
            || state["window_id"] != target.window_id
        {
            return Err("Windows observation identity changed".into());
        }
        let snapshot = state["snapshot_id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or("Missing window snapshot")?;
        let tokens = state["elements"]
            .as_array()
            .ok_or("Missing window elements")?
            .iter()
            .filter(|e| {
                e["enabled"] == true
                    && e["actions"]
                        .as_array()
                        .is_some_and(|actions| actions.iter().any(|a| a == "set_value"))
            })
            .filter_map(|e| {
                e["element_token"]
                    .as_str()
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned)
            })
            .collect();
        self.observation = Some((target, snapshot.into(), tokens));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn advertised_window_tools_match_the_private_worker() {
        let tools = window_tools();
        assert_eq!(
            tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["get_window_state", "set_value"]
        );
        let observe = tools[0].agent_schema();
        assert_eq!(
            observe["required"],
            json!(["window_id", "include_screenshot"])
        );
        assert_eq!(
            observe["properties"]["include_screenshot"]["enum"],
            json!([false])
        );
        let input = tools[1].agent_schema();
        assert_eq!(
            input["required"],
            json!(["window_id", "snapshot_id", "element_token", "value"])
        );
        assert!(input["properties"].get("element_index").is_none());
        assert_eq!(input["additionalProperties"], false);
    }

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
        let scope = json!({"pid":36,"windowId":12});
        let mut grant = WindowGrant::default();
        let mut request = json!({"action":"nativeTool","arguments":{"name":"get_window_state","arguments":{"pid":36,"window_id":12,"include_screenshot":false}}});
        let target = grant.admit(&request, &scope, None).unwrap();
        for args in [
            json!({"window_id":12}),
            json!({"window_id":12,"include_screenshot":true}),
            json!({"window_id":12,"include_screenshot":false,"include_accessibility_tree":false}),
        ] {
            let mut bad = request.clone();
            bad["arguments"]["arguments"] = args;
            assert!(grant.admit(&bad, &scope, None).is_err());
        }
        let result = json!({"structuredContent":{"pid":36,"window_id":12,"snapshot_id":"snap","elements":[
            {"element_token":"token","actions":["set_value"],"enabled":true},
            {"element_token":"disabled","actions":["set_value"],"enabled":false}]}});
        request["arguments"] = json!({"name":"set_value","arguments":{"pid":36,"window_id":12,"snapshot_id":"snap","element_token":"token","value":"new"}});
        grant.remember(target, &result).unwrap();
        assert!(grant.admit(&request, &scope, None).is_err());
        grant.remember(target, &result).unwrap();
        assert_eq!(grant.admit(&request, &scope, Some(target)).unwrap(), target);
        assert!(grant.admit(&request, &scope, Some(target)).is_err());
        for (key, val) in [
            ("pid", json!(37)),
            ("window_id", json!(13)),
            ("snapshot_id", json!("old")),
            ("element_token", json!("disabled")),
            ("element_index", json!(1)),
            ("session", json!("other")),
        ] {
            grant.remember(target, &result).unwrap();
            let mut bad = request.clone();
            bad["arguments"]["arguments"][key] = val;
            assert!(grant.admit(&bad, &scope, Some(target)).is_err());
            assert!(grant.admit(&request, &scope, Some(target)).is_err());
        }
        for action in ["capture", "computer", "nativeTool"] {
            let bad = json!({"action":action,"arguments":{"name":"get_window_state","arguments":{"window_id":12,"screenshot_out_file":"untrusted"}}});
            assert!(grant.admit(&bad, &scope, None).is_err());
        }
    }
}
