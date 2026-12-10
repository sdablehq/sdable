#![cfg(test)]
use super::*;

fn basis(generation: u64) -> WarmupBasis {
    let file = FileIdentity::read(&std::env::current_exe().unwrap()).unwrap();
    WarmupBasis {
        generation,
        executable: file.clone(),
        connector: file,
    }
}

#[test]
fn serial_generation_admission_and_targeted_cancel() {
    let owner = WarmupOwner::default();
    let first = owner.begin("codex", &basis(0)).unwrap();
    assert!(owner.begin("other", &basis(0)).is_none());
    owner.cancel("other");
    assert!(!first.cancelled.load(Ordering::Acquire));
    owner.cancel("codex");
    assert!(first.cancelled.load(Ordering::Acquire));
    owner.finish(first, RunFacts::default(), None);
    assert!(owner.begin("codex", &basis(0)).is_none());
    let second = owner.begin("codex", &basis(1)).unwrap();
    owner.stop();
    assert!(second.cancelled.load(Ordering::Acquire));
    owner.finish(second, RunFacts::default(), None);
    assert!(owner.begin("other", &basis(0)).is_none());
    owner.resume();
    assert!(owner.begin("other", &basis(0)).is_some());
}

#[test]
fn busy_adapter_remains_eligible_for_a_later_window() {
    let owner = WarmupOwner::default();
    let first = owner.begin("codex", &basis(0)).unwrap();
    assert!(owner.begin("claude", &basis(0)).is_none());
    owner.finish(first, RunFacts::default(), None);
    let second = owner.begin("claude", &basis(0)).unwrap();
    owner.finish(second, RunFacts::default(), None);
    assert!(owner.begin("claude", &basis(0)).is_none());
    assert!(owner.begin("claude", &basis(1)).is_some());
}

#[test]
fn executable_or_connector_identity_change_reopens_same_generation() {
    let owner = WarmupOwner::default();
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("provider");
    let connector = root.path().join("connector");
    std::fs::write(&executable, "one").unwrap();
    std::fs::write(&connector, "one").unwrap();
    let original = WarmupBasis {
        generation: 0,
        executable: FileIdentity::read(&executable).unwrap(),
        connector: FileIdentity::read(&connector).unwrap(),
    };
    let first = owner.begin("codex", &original).unwrap();
    owner.finish(first, RunFacts::default(), None);
    assert!(owner.begin("codex", &original).is_none());
    let mut changed_executable = original.clone();
    std::fs::write(&executable, "new provider").unwrap();
    changed_executable.executable = FileIdentity::read(&executable).unwrap();
    let second = owner.begin("codex", &changed_executable).unwrap();
    owner.finish(second, RunFacts::default(), None);
    let mut changed_connector = changed_executable.clone();
    std::fs::write(&connector, "new connector").unwrap();
    changed_connector.connector = FileIdentity::read(&connector).unwrap();
    assert!(owner.begin("codex", &changed_connector).is_some());
}

#[test]
fn cleanup_failure_is_retained_for_exit() {
    let owner = WarmupOwner::default();
    let permit = owner.begin("codex", &basis(9)).unwrap();
    owner.stop();
    assert_eq!(owner.close_report().pending.len(), 1);
    owner.finish(
        permit,
        RunFacts {
            session_attempted: true,
            ..RunFacts::default()
        },
        Some(ErrorInput::message("close result unknown")),
    );
    let report = owner.close_report();
    assert!(report.pending.is_empty());
    assert_eq!(report.failures.len(), 1);
    assert!(report.failures[0].summary.contains("close result unknown"));
    owner.resume();
    assert!(owner.begin("codex", &basis(10)).is_none());
}

#[test]
fn codex_residue_checks_rollouts_indexes_and_database() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path();
    let id = "warmup-test-id";
    std::fs::create_dir_all(home.join("sessions/2026/01/01")).unwrap();
    let db = rusqlite::Connection::open(home.join("state_5.sqlite")).unwrap();
    db.execute("CREATE TABLE threads (id TEXT, rollout_path TEXT)", [])
        .unwrap();
    assert!(
        provider_definition(AcpProviderId::Codex)
            .local
            .verify_warmup_residue(home, None, id)
            .is_ok()
    );
    std::fs::write(
        home.join("sessions/2026/01/01")
            .join(format!("rollout-{id}.jsonl")),
        "",
    )
    .unwrap();
    assert!(
        provider_definition(AcpProviderId::Codex)
            .local
            .verify_warmup_residue(home, None, id)
            .is_err()
    );
    std::fs::remove_file(
        home.join("sessions/2026/01/01")
            .join(format!("rollout-{id}.jsonl")),
    )
    .unwrap();
    std::fs::write(home.join("session_index.jsonl"), id).unwrap();
    assert!(
        provider_definition(AcpProviderId::Codex)
            .local
            .verify_warmup_residue(home, None, id)
            .is_err()
    );
    std::fs::remove_file(home.join("session_index.jsonl")).unwrap();
    db.execute("INSERT INTO threads VALUES (?1, '')", [id])
        .unwrap();
    assert!(
        provider_definition(AcpProviderId::Codex)
            .local
            .verify_warmup_residue(home, None, id)
            .is_err()
    );
}

#[test]
fn disposable_session_uses_negotiated_close_without_prompt() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("peer.mjs");
    let log = root.path().join("requests.log");
    std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
const lines=createInterface({input:process.stdin});
lines.on('line',line=>{
 const r=JSON.parse(line); appendFileSync(process.env.WARMUP_LOG, r.method+'\n');
 const result=r.method==='initialize'
  ? {protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'test'},agentCapabilities:{sessionCapabilities:{close:{}}}}
  : r.method==='session/new' ? {sessionId:'disposable'} : {};
 process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result})+'\n');
});
"#).unwrap();
    let mut config = direct_acp_launch_config(
        "codex",
        "fixture",
        AcpProviderId::Codex,
        Some(Path::new("node")),
        Path::new("node"),
        &root.path().join("unused.mjs"),
    );
    config.args = vec![script.into_os_string()];
    config.current_dir = root.path().into();
    config
        .environment
        .insert("CODEX_HOME".into(), root.path().as_os_str().into());
    config
        .environment
        .insert("WARMUP_LOG".into(), log.as_os_str().into());
    let owners = AcpProcessOwners::default();
    let mut facts = RunFacts::default();
    let warmup = WarmupOwner::default();
    let permit = warmup.begin("codex", &basis(3)).unwrap();
    config.adapter_id = "codex".into();
    run_provider(
        &config,
        &owners,
        &AtomicBool::new(false),
        &mut facts,
        &|process| warmup.attach(&permit, process),
    )
    .unwrap();
    assert!(facts.session_attempted);
    assert_eq!(
        std::fs::read_to_string(log)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        vec!["initialize", "session/new", "session/close"]
    );
    assert_eq!(owners.unsettled_count().unwrap(), 0);
    warmup.finish(
        permit,
        facts,
        Some(ErrorInput::message("prior close observation pending")),
    );
    assert!(warmup.close_report().failures.is_empty());
}

#[test]
fn cancellation_during_initialize_retires_the_owned_process() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("slow-peer.mjs");
    std::fs::write(
        &script,
        r#"
import {createInterface} from 'node:readline';
const lines=createInterface({input:process.stdin});
lines.on('line',()=>{}); lines.on('close',()=>process.exit(0));
setInterval(()=>{},1000);
"#,
    )
    .unwrap();
    let mut config = direct_acp_launch_config(
        "codex",
        "fixture",
        AcpProviderId::Codex,
        Some(Path::new("node")),
        Path::new("node"),
        &root.path().join("unused.mjs"),
    );
    config.args = vec![script.into_os_string()];
    config.current_dir = root.path().into();
    let owners = Arc::new(AcpProcessOwners::default());
    let worker_owners = Arc::clone(&owners);
    let cancelled = Arc::new(AtomicBool::new(false));
    let worker_cancelled = Arc::clone(&cancelled);
    let (send, receive) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let mut facts = RunFacts::default();
        let result = run_provider(
            &config,
            &worker_owners,
            &worker_cancelled,
            &mut facts,
            &|process| {
                send.send(Arc::clone(process)).unwrap();
            },
        );
        (result, facts)
    });
    let process = receive.recv_timeout(Duration::from_secs(3)).unwrap();
    cancelled.store(true, Ordering::Release);
    process.retire();
    let (result, facts) = worker.join().unwrap();
    assert!(result.is_err());
    assert!(!facts.session_attempted);
    owners.shutdown(Duration::from_secs(3)).unwrap();
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}

#[test]
#[ignore = "requires an explicitly selected real Codex connector, executable, and Provider home"]
fn real_codex_warmup_uses_the_selected_provider_home() {
    let node = PathBuf::from(std::env::var_os("SDABLE_WARMUP_NODE").expect("SDABLE_WARMUP_NODE"));
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_WARMUP_CONNECTOR").expect("SDABLE_WARMUP_CONNECTOR"),
    );
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_WARMUP_EXECUTABLE").expect("SDABLE_WARMUP_EXECUTABLE"),
    );
    let home = PathBuf::from(
        std::env::var_os("SDABLE_WARMUP_PROVIDER_HOME").expect("SDABLE_WARMUP_PROVIDER_HOME"),
    );
    let mut config =
        codex_acp_launch_config(&node, &connector, &executable, Path::new("unused"), None);
    config
        .environment
        .insert("CODEX_HOME".into(), home.into_os_string());
    let owners = AcpProcessOwners::default();
    let mut facts = RunFacts::default();
    let pid = AtomicU64::new(0);
    let instance = Mutex::new(None);
    let result = run_provider(
        &config,
        &owners,
        &AtomicBool::new(false),
        &mut facts,
        &|process| {
            pid.store(process.pid() as u64, Ordering::Release);
            *instance.lock().unwrap() = Some(Arc::clone(process));
        },
    );
    println!(
        "pid={} provider_session={:?} process_close_ms={:?}",
        pid.load(Ordering::Acquire),
        facts.provider_id,
        facts.process_close_ms
    );
    if result.is_err() {
        if let Some(process) = instance.lock().unwrap().as_ref() {
            match process.remaining_snapshot() {
                Ok(Some((item, _, failed))) => println!(
                    "connection={} phase={:?} reason={} failed={}",
                    item.instance_id, item.phase, item.reason, failed
                ),
                Ok(None) => println!("connection already settled"),
                Err(error) => println!("connection observation failed: {}", error.as_error()),
            }
        }
        match owners.shutdown(Duration::from_secs(10)) {
            Ok(_) => println!("connection owner settled after additional observation"),
            Err(error) => println!("connection owner still unconfirmed: {}", error.as_error()),
        }
        if let (Some(home), Some(id)) = (&facts.home, &facts.provider_id) {
            println!(
                "residue verification: {}",
                match provider_definition(AcpProviderId::Codex)
                    .local
                    .verify_warmup_residue(home, None, id)
                {
                    Ok(()) => "clean".to_owned(),
                    Err(error) => format!("unconfirmed: {}", error.as_error()),
                }
            );
        }
    }
    result.unwrap();
    assert!(
        facts.session_attempted,
        "adapter did not negotiate session/close"
    );
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}
