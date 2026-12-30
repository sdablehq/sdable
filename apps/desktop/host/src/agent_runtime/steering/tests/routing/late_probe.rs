#![cfg(test)]

use super::*;
use crate::agent_runtime::connection_capabilities::{CapabilityStatus, ConnectionCapability};

#[test]
fn delayed_discovery_cannot_enable_or_mask_the_active_connections_steering() {
    for supported in [false, true] {
        let (directory, controller, guard, id) =
            crate::agent_runtime::steering::delivery_tests::fixture_for("opencode");
        let cwd = directory.path();
        fs::create_dir(cwd.join("gate")).unwrap();
        let mut config = config(cwd);
        let owners = &controller.runtime.owners;
        let host = Arc::new(AcpHost::start_owned(config.clone(), owners.clone()).unwrap());
        controller
            .runtime
            .acp
            .lock()
            .unwrap()
            .insert("opencode".into(), host.clone());
        let mode = agents::AgentPermissionMode::RequestApproval;
        // Freeze the catalog before starting parallel initializations. The old
        // discovery captures this declaration but must withhold its reply.
        if supported {
            fs::write(cwd.join("disabled"), "").unwrap();
        }
        host.ensure_session_server("catalog", "", mode).unwrap();
        assert_eq!(
            controller.runtime.steering_supported("opencode").unwrap(),
            !supported
        );
        config
            .environment
            .insert("SDABLE_TEST_DELAY_PROBE".into(), "1".into());
        let (stop, worker, discovery, before) = thread::scope(|scope| {
            let probe = scope.spawn(|| {
                AcpServer::start_discovery(
                    &config,
                    "",
                    mode,
                    agents::ModelDiscoveryBudget::default(),
                    owners,
                )
                .unwrap()
            });
            let deadline = Instant::now() + Duration::from_secs(5);
            while !cwd.join("waiting").exists() {
                assert!(
                    Instant::now() < deadline,
                    "discovery did not enter initialize"
                );
                thread::yield_now();
            }
            if supported {
                fs::remove_file(cwd.join("disabled")).unwrap();
            } else {
                fs::write(cwd.join("disabled"), "").unwrap();
            }
            let (stop, worker) = start(&controller, &id, cwd, "original");
            guard.mark_running().unwrap();
            let before = controller.steering_projection(&id).unwrap();
            assert_eq!(before.available, supported);
            assert_eq!(
                controller.steering_candidate(&id).unwrap().is_some(),
                supported
            );
            assert!(!probe.is_finished());
            fs::write(cwd.join("gate/release"), "").unwrap();
            (stop, worker, probe.join().unwrap(), before)
        });
        let current = host.servers.lock().unwrap()[id.as_str()].clone();
        let snapshots = controller.connection_capabilities("opencode").unwrap();
        let status = |instance: &str| {
            snapshots
                .iter()
                .find(|entry| entry.instance_id == instance)
                .unwrap()
                .capabilities
                .facts[&ConnectionCapability::Steering]
                .status
        };
        let live = status(&current.process.instance_id);
        let old = status(&discovery.process.instance_id);
        let expected = if supported {
            (CapabilityStatus::Supported, CapabilityStatus::Unsupported)
        } else {
            (CapabilityStatus::Unsupported, CapabilityStatus::Supported)
        };
        assert_eq!((live, old), expected);
        let after = controller.steering_projection(&id).unwrap();
        assert!(after.observation > before.observation);
        assert_eq!(after.available, supported);
        assert_eq!(after.supported, before.supported);
        assert_eq!(
            controller.runtime.steering_supported("opencode").unwrap(),
            !supported
        );
        let candidate = controller.steering_candidate(&id).unwrap();
        assert_eq!(candidate.is_some(), supported);
        if let Some((target, route)) = candidate {
            assert_eq!(guard.turn_id(), &target);
            let delivery = route.inject("live", &[], &[]).unwrap();
            assert_eq!(delivery.result, SteeringResult::Injected);
            delivery.release(true).unwrap();
        } else {
            let route = controller
                .steering_connection("opencode", &id, true)
                .unwrap()
                .unwrap();
            assert!(route.require_compatible().is_err());
            assert!(route.inject("live", &[], &[]).is_err());
        }
        stop.send(()).unwrap();
        assert!(worker.join().unwrap().interrupted);
        let probe_pid = fs::read_to_string(cwd.join("waiting"))
            .unwrap()
            .parse::<u64>()
            .unwrap();
        let wire = fs::read_to_string(cwd.join("wire")).unwrap();
        let calls = wire
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        let prompts = calls
            .iter()
            .filter(|c| c["method"] == "session/prompt")
            .collect::<Vec<_>>();
        let steering = calls
            .iter()
            .filter(|c| c["method"] == "_session/steering")
            .collect::<Vec<_>>();
        eprintln!(
            "P06 late discovery={} {old:?} active={} {live:?} before={before:?} after={after:?} wire={wire:?}",
            discovery.process.instance_id, current.process.instance_id
        );
        assert_eq!(prompts.len(), 1);
        assert_eq!(prompts[0]["input"], "original");
        assert_ne!(prompts[0]["pid"], probe_pid);
        assert_eq!(steering.len(), usize::from(supported));
        for extra in steering {
            assert_eq!(extra["pid"], prompts[0]["pid"]);
            assert_eq!(extra["sessionId"], "native");
            assert_eq!(extra["input"], "live");
        }
    }
}
