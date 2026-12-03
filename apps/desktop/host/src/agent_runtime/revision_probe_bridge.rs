use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

pub(crate) struct ProbeBridge {
    session: String,
    bridge: AcpMcpBridge,
    stream: BufReader<TcpStream>,
}

impl ProbeBridge {
    pub(crate) fn new(session: &str, tools: Vec<agents::DynamicTool>) -> Self {
        let provider = ProviderMcpListener::start("definition-revision-probe").unwrap();
        let bridge = AcpMcpBridge::attach(provider, session.into()).unwrap();
        let stream = TcpStream::connect(&bridge.endpoint).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(120)))
            .unwrap();
        mcp_registry::publish(session, Arc::new(tools));
        Self {
            session: session.into(),
            bridge,
            stream: BufReader::new(stream),
        }
    }

    pub(crate) fn call(&mut self, tool: agents::SdableTool, id: &str, payload: Value) -> Value {
        writeln!(
            self.stream.get_mut(),
            "{}",
            json!({
                "id": id, "token": self.bridge.token, "name": tool.as_str(),
                "invocationId": id, "arguments": payload,
            })
        )
        .unwrap();
        let mut line = String::new();
        self.stream.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], id);
        response["result"].clone()
    }
}

impl Drop for ProbeBridge {
    fn drop(&mut self) {
        mcp_registry::clear(&self.session);
        let _ = self.bridge.close();
    }
}
