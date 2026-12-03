#![cfg(test)]
use super::*;

#[test]
#[ignore = "opens a temporary real Provider Session with the selected user configuration"]
fn real_adapter_session_close_probe() {
    let adapter = std::env::var("SDABLE_WARMUP_ADAPTER").expect("adapter");
    let node = PathBuf::from(std::env::var_os("SDABLE_WARMUP_NODE").expect("node"));
    let connector = std::env::var_os("SDABLE_WARMUP_CONNECTOR").map(PathBuf::from);
    let executable =
        PathBuf::from(std::env::var_os("SDABLE_WARMUP_EXECUTABLE").expect("executable"));
    let cwd = std::env::current_dir().unwrap();
    let config = match adapter.as_str() {
        "claude" => claude_acp_launch_config(
            &node,
            connector.as_deref().expect("connector"),
            &executable,
            &cwd,
            Path::new("unused"),
            None,
        ),
        "opencode" => direct_acp_launch_config(
            "opencode",
            "OpenCode",
            AcpProviderId::OpenCode,
            Some(&node),
            &executable,
            Path::new("unused"),
        ),
        _ => panic!("unsupported adapter probe"),
    };
    let owners = AcpProcessOwners::default();
    if adapter == "claude" {
        let mut facts = RunFacts::default();
        let result = run_provider(
            &config,
            &owners,
            &AtomicBool::new(false),
            &mut facts,
            &|process| println!("pid={}", process.pid()),
        );
        println!(
            "provider_session={:?} process_close_ms={:?}",
            facts.provider_id, facts.process_close_ms
        );
        if result.is_err() {
            println!(
                "additional owner observation: {:?}",
                owners.shutdown(Duration::from_secs(10))
            );
        }
        assert!(
            result.unwrap(),
            "Claude close capability was not negotiated"
        );
        return;
    }
    let server = AcpServer::start_warmup(&config, &owners, &|process| {
        println!("pid={}", process.pid())
    })
    .unwrap();
    assert!(server.initialized_capabilities.protocol.close_session);
    let result = server.request("session/new", json!({"cwd":cwd,"additionalDirectories":[],"mcpServers":[],"_meta":server.new_session_meta(None).unwrap()}));
    let result = match result {
        Ok(result) => result,
        Err(error) => {
            drop(server);
            let cleanup = owners.shutdown(Duration::from_secs(10));
            panic!("new failed: {}; cleanup={cleanup:?}", error.as_error());
        }
    };
    let id = result.get("sessionId").and_then(Value::as_str).unwrap();
    println!("provider_session={id}");
    server.process.activate_provider_session(id).unwrap();
    let close = server.close_session(id);
    if close.is_err() {
        println!("session close failed; original owner retains cleanup");
    }
    let process_close = server
        .process
        .request_normal_close_with_timeout(Duration::from_secs(10));
    if process_close.is_err() {
        println!(
            "additional owner observation: {:?}",
            owners.shutdown(Duration::from_secs(10))
        );
    }
    close.unwrap();
    process_close.unwrap();
    assert!(server.process.is_settled());
}
