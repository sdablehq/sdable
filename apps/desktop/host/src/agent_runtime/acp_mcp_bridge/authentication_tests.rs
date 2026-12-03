#![cfg(test)]
use super::*;
use std::io::Write;

#[test]
fn shared_listener_fixes_each_connection_to_its_first_authenticated_session() {
    let provider = ProviderMcpListener::start("shared-bridge-test").unwrap();
    let first = AcpMcpBridge::attach(
        Arc::clone(&provider),
        format!("bridge-test-{}", uuid::Uuid::new_v4()),
    )
    .unwrap();
    let second =
        AcpMcpBridge::attach(provider, format!("bridge-test-{}", uuid::Uuid::new_v4())).unwrap();
    assert_eq!(first.endpoint, second.endpoint);
    assert_ne!(first.token, second.token);
    let connect = || {
        let socket = TcpStream::connect(&first.endpoint).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        BufReader::new(socket)
    };
    let send = |socket: &mut BufReader<TcpStream>, id: &str, token: &str| {
        writeln!(
            socket.get_mut(),
            "{}",
            json!({"id":id,"token":token,"list":true})
        )
        .unwrap();
    };
    let response = |socket: &mut BufReader<TcpStream>| {
        let mut line = String::new();
        socket.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).ok()
    };

    let mut unauthenticated = connect();
    let port = first.endpoint.rsplit(':').next().unwrap();
    send(
        &mut unauthenticated,
        "predictable",
        &format!("{}-{port}", std::process::id()),
    );
    assert!(response(&mut unauthenticated).is_none());

    let mut first_client = connect();
    send(&mut first_client, "first", &first.token);
    assert_eq!(response(&mut first_client).unwrap()["id"], "first");
    send(&mut first_client, "foreign", &second.token);
    send(&mut first_client, "own", &first.token);
    assert_eq!(response(&mut first_client).unwrap()["id"], "own");

    let mut second_client = connect();
    send(&mut second_client, "second", &second.token);
    assert_eq!(response(&mut second_client).unwrap()["id"], "second");
    first.close().unwrap();
    send(&mut second_client, "after-first-close", &second.token);
    assert_eq!(
        response(&mut second_client).unwrap()["id"],
        "after-first-close"
    );
}
