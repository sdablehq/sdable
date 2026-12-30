#![cfg(test)]
use agent_transport::rpc::{JsonRpcEnvelope, json_rpc_envelope, write_rpc};
use serde_json::{Value, json};
use std::io::{self, Write};

#[test]
fn only_responses_can_match_an_outstanding_request() {
    let request = json!({"id":7, "method":"ask", "result":true});
    assert!(matches!(
        json_rpc_envelope(&request),
        JsonRpcEnvelope::Request { .. }
    ));
    for method in [Value::Null, json!(false), json!(3), json!({})] {
        let invalid = json!({"id":7, "method":method, "error":{}});
        assert_eq!(json_rpc_envelope(&invalid), JsonRpcEnvelope::Invalid);
    }
    let response = json!({"id":7,"result":null});
    assert!(matches!(
        json_rpc_envelope(&response),
        JsonRpcEnvelope::Response {
            result: Some(Value::Null),
            error: None,
            ..
        }
    ));
}

#[test]
fn writes_a_single_line_and_propagates_flush_failure() {
    #[derive(Default)]
    struct Sink(Vec<u8>);
    impl Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.write(bytes)
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    let mut sink = Sink::default();
    let value = json!({"method":"one\ntwo"});
    let err = write_rpc(&mut sink, &value).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(sink.0, b"{\"method\":\"one\\ntwo\"}\n");
}
