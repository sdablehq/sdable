#![cfg(test)]
use super::*;

fn host(reject_config: bool) -> (tempfile::TempDir, AcpHost, Arc<AcpProcessOwners>) {
    host_with_close(reject_config, true)
}
fn host_with_close(
    reject_config: bool,
    supports_close: bool,
) -> (tempfile::TempDir, AcpHost, Arc<AcpProcessOwners>) {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("acquisition.mjs");
    std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
let opened=0;
const options=model=>[
{id:'model',category:'model',type:'select',currentValue:model,options:[{value:'default',name:'Default'},{value:'chosen',name:'Chosen'}]},
{id:'mode',category:'mode',type:'select',currentValue:'plan',options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}];
const send=(id,result,error)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result,error})+'\n');
const lines=createInterface({input:process.stdin});
lines.on('line',line=>{
 const r=JSON.parse(line);
 if(r.method==='initialize')send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},agentCapabilities:process.env.SUPPORT_CLOSE==='yes'?{loadSession:true,sessionCapabilities:{close:{}}}:{loadSession:true}});
 else if(r.method==='session/load')send(r.id,{configOptions:options('chosen')});
 else if(r.method==='session/new')send(r.id,{sessionId:`provider-${++opened}`,configOptions:options('default')});
 else if(r.method==='session/set_config_option') {
  if(process.env.REJECT_CONFIG==='yes')send(r.id,undefined,{code:-32000,message:'configuration rejected'});
  else send(r.id,{configOptions:options(r.params.value)});
 } else if(r.method==='session/close'){appendFileSync(process.env.CLOSE_LOG,r.params.sessionId+'\n');send(r.id,{});}
});
lines.on('close',()=>process.exit(0));
"#).unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "acquisition fixture",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &script,
        &root.path().join("unused.mjs"),
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.into_os_string()];
    config.environment.insert(
        "REJECT_CONFIG".into(),
        if reject_config { "yes" } else { "no" }.into(),
    );
    config.environment.insert(
        "SUPPORT_CLOSE".into(),
        if supports_close { "yes" } else { "no" }.into(),
    );
    config.environment.insert(
        "CLOSE_LOG".into(),
        root.path().join("closed.log").into_os_string(),
    );
    let owners = Arc::new(AcpProcessOwners::default());
    let host = AcpHost::start_owned(config, Arc::clone(&owners)).unwrap();
    (root, host, owners)
}
fn request(root: &Path) -> AgentTurnRequest<'_> {
    let (_, cancel) = mpsc::channel();
    AgentTurnRequest {
        image_offsets: &[],
        elicitation_handler: None,
        cwd: root,
        prompt: "prepare",
        provider_title: None,
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: agents::AgentPermissionMode::RequestApproval,
        permission_handler: None,

        writable_roots: &[],
        model: Some("chosen"),
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        cancel,
        dynamic_tools: &[],
    }
}

#[test]
fn first_configuration_failure_compensates_its_acquired_instance() {
    let (root, host, owners) = host(true);
    let error = host
        .open_turn_session("session", &request(root.path()), &mut |_, _| Ok(()))
        .err()
        .unwrap();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("configuration rejected")
    );
    assert!(host.servers.lock().unwrap().is_empty());
    assert!(host.sessions.lock().unwrap().is_empty());
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}

#[test]
fn failed_first_binding_cannot_compensate_a_later_replacement_instance() {
    let (root, host, owners) = host(false);
    let mut original = None;
    let mut replacement = None;
    let failure =
        sdable_core::error::ErrorScope::named("agentTurnFailed").message("binding write failed");
    let error = host
        .open_turn_session("session", &request(root.path()), &mut |_, _| {
            original = host.servers.lock().unwrap().remove("session");
            original
                .as_ref()
                .unwrap()
                .process
                .request_normal_close()
                .unwrap();
            replacement = Some(
                host.ensure_session_server(
                    "session",
                    "chosen",
                    agents::AgentPermissionMode::RequestApproval,
                )
                .unwrap(),
            );
            Err(failure.clone().into())
        })
        .err()
        .unwrap();
    let observed = sdable_core::error::ErrorScope::named("agentTurnFailed").capture(error);
    assert_eq!(observed.error_id(), failure.error_id());
    assert!(!original.as_ref().unwrap().process.accepts_work());
    let replacement = replacement.unwrap();
    assert!(replacement.is_alive());
    assert!(replacement.process.accepts_work());
    assert!(
        host.servers
            .lock()
            .unwrap()
            .values()
            .any(|current| Arc::ptr_eq(current, &replacement))
    );
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn rejected_binding_of_an_existing_successful_session_keeps_its_resources() {
    let (root, host, owners) = host(false);
    let opened = host
        .open_turn_session("session", &request(root.path()), &mut |_, _| Ok(()))
        .unwrap();
    let error = host
        .open_turn_session("session", &request(root.path()), &mut |_, _| {
            Err("reused binding write failed".into())
        })
        .err()
        .unwrap();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("reused binding write failed")
    );
    assert!(opened.1.is_alive());
    assert!(opened.1.process.accepts_work());
    assert_eq!(
        host.sessions.lock().unwrap()["session"].provider_session_id,
        opened.0.provider_session_id
    );
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn concurrent_ensure_reports_one_actual_acquisition_and_one_borrow() {
    let (_root, host, owners) = host(false);
    let barrier = std::sync::Barrier::new(2);
    thread::scope(|scope| {
        let one = scope.spawn(|| {
            barrier.wait();
            host.acquire_session_server(
                "session",
                "chosen",
                agents::AgentPermissionMode::RequestApproval,
            )
            .unwrap()
        });
        let two = scope.spawn(|| {
            barrier.wait();
            host.acquire_session_server(
                "session",
                "chosen",
                agents::AgentPermissionMode::RequestApproval,
            )
            .unwrap()
        });
        let one = one.join().unwrap();
        let two = two.join().unwrap();
        assert!(Arc::ptr_eq(&one.0, &two.0));
        assert_ne!(one.1, two.1, "creation is decided once by the index owner");
    });
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn revocation_checks_generation_after_acquiring_both_indexes_in_the_same_order() {
    let (root, host, owners) = host(false);
    let (record, original, _) = host
        .open_turn_session("session", &request(root.path()), &mut |_, _| Ok(()))
        .unwrap();
    let key = "session".to_owned();
    thread::scope(|scope| {
        let mut sessions = host.sessions.lock().unwrap();
        let (ready, began) = mpsc::channel();
        let host_ref = &host;
        let original_ref = &original;
        let record_ref = &record;
        let revoke = scope.spawn(move || {
            ready.send(()).unwrap();
            host_ref
                .revoke_acquisition_indexes("session", original_ref, true, Some(record_ref))
                .unwrap();
        });
        began.recv_timeout(Duration::from_secs(1)).unwrap();
        let until = Instant::now() + Duration::from_millis(50);
        while Instant::now() < until {
            assert!(
                host.servers
                    .lock()
                    .unwrap()
                    .get(&key)
                    .is_some_and(|server| Arc::ptr_eq(server, &original))
            );
            thread::yield_now();
        }
        original.process.request_normal_close().unwrap();
        host.servers.lock().unwrap().remove(&key);
        let (replacement, created) = host
            .acquire_session_server(
                "session",
                "chosen",
                agents::AgentPermissionMode::RequestApproval,
            )
            .unwrap();
        assert!(created);
        sessions.insert("session".into(), record.clone());
        drop(sessions);
        revoke.join().unwrap();
        assert!(
            host.servers
                .lock()
                .unwrap()
                .get(&key)
                .is_some_and(|server| Arc::ptr_eq(server, &replacement))
        );
        assert_eq!(
            host.sessions.lock().unwrap()["session"].provider_session_id,
            record.provider_session_id
        );
    });
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn first_session_failure_on_a_borrowed_transport_releases_only_its_own_session() {
    let (root, host, owners) = host(false);
    let borrowed = host
        .ensure_session_server(
            "session",
            "chosen",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    let previous = borrowed
        .open_session(
            None,
            root.path(),
            "chosen",
            None,
            None,
            None,
            &[],
            None,
            None,
            &mut |_, _| Ok(()),
        )
        .unwrap();
    let error = host
        .open_turn_session("session", &request(root.path()), &mut |_, _| {
            Err("first binding rejected".into())
        })
        .err()
        .unwrap();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("first binding rejected")
    );
    assert!(borrowed.is_alive());
    assert!(borrowed.process.accepts_work());
    let closed = std::fs::read_to_string(root.path().join("closed.log")).unwrap();
    assert_eq!(closed.lines().collect::<Vec<_>>(), vec!["provider-2"]);
    assert!(!closed.lines().any(|id| id == previous));
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn unsupported_individual_compensation_preserves_borrowed_owner_and_original_failure() {
    let (root, host, owners) = host_with_close(false, false);
    let borrowed = host
        .ensure_session_server(
            "session",
            "chosen",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    let primary =
        sdable_core::error::ErrorScope::named("agentTurnFailed").message("first binding rejected");
    let error = host
        .open_turn_session("session", &request(root.path()), &mut |_, _| {
            Err(primary.clone().into())
        })
        .err()
        .unwrap();
    let observed = sdable_core::error::ErrorScope::named("agentTurnFailed").capture(error);
    assert_eq!(observed.error_id(), primary.error_id());
    assert!(
        !observed.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(borrowed.is_alive());
    assert!(borrowed.process.accepts_work());
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    assert!(!root.path().join("closed.log").exists());
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn restored_session_binding_failure_releases_only_newly_activated_handle() {
    let (root, host, owners) = host(false);
    let borrowed = host
        .ensure_session_server(
            "session",
            "chosen",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    let mut input = request(root.path());
    input.provider_session_id = Some("restored-provider");
    let error = host
        .open_turn_session("session", &input, &mut |_, _| {
            Err("restore binding rejected".into())
        })
        .err()
        .unwrap();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("restore binding rejected")
    );
    assert!(borrowed.is_alive());
    assert_eq!(
        std::fs::read_to_string(root.path().join("closed.log")).unwrap(),
        "restored-provider\n"
    );
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn restore_of_an_already_active_handle_does_not_compensate_borrowed_resource() {
    let (root, host, owners) = host(false);
    let borrowed = host
        .ensure_session_server(
            "session",
            "chosen",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    borrowed
        .open_session(
            Some("restored-provider"),
            root.path(),
            "chosen",
            None,
            None,
            None,
            &[],
            None,
            None,
            &mut |_, acquired| {
                assert!(acquired);
                Ok(())
            },
        )
        .unwrap();
    let mut input = request(root.path());
    input.provider_session_id = Some("restored-provider");
    assert!(
        host.open_turn_session("session", &input, &mut |_, _| Err(
            "restore binding rejected".into()
        ))
        .is_err()
    );
    assert!(borrowed.is_alive());
    assert!(!root.path().join("closed.log").exists());
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn failed_borrow_compensation_must_be_settled_before_another_open() {
    let (root, host, owners) = host_with_close(false, false);
    let borrowed = host
        .ensure_session_server(
            "session",
            "chosen",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    let failure = host
        .open_turn_session("session", &request(root.path()), &mut |_, _| {
            Err("disk rejected identity".into())
        })
        .err()
        .unwrap();
    let observed = sdable_core::error::ErrorScope::named("agentTurnFailed").capture(failure);
    assert!(observed.technical_detail.contains("disk rejected identity"));
    assert!(
        !observed.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let mut opened = None;
    let second = host.open_turn_session("session", &request(root.path()), &mut |identity, _| {
        opened = Some(identity.to_owned());
        Ok(())
    });
    eprintln!(
        "P06 borrowed owner={} next opened={opened:?} accepted={}",
        borrowed.process.instance_id,
        second.is_ok()
    );
    assert!(borrowed.is_alive());
    owners.shutdown(Duration::from_secs(2)).unwrap();
    assert!(second.is_err() && opened.is_none());
}
