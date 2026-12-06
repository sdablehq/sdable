#![cfg(test)]
#![cfg(unix)]
use super::tests::{initialize, peer};
use super::*;
use crate::commands::agent_availability::{RuntimeEntries, entry_path_changed};
use crate::config_store::ConfigurationStore;
use std::time::{Duration, Instant};

#[test]
fn same_option_path_replacement_retires_initializing_and_live_hosts_and_can_recover() {
    for initializing in [true, false] {
        let (a, path_a) = peer();
        let (b, path_b) = peer();
        let configuration = agents::AgentConfiguration::default();
        let mut entries = RuntimeEntries::default();
        let mut observation =
            super::super::agent_availability::AgentAvailabilityObservation::default();
        observation.options.insert(
            "opencode".into(),
            vec![agents::AgentRuntimeOptionProbe {
                id: "opencode-cli".into(),
                label: "CLI".into(),
                available: true,
                checked: true,
                version: Some("1.0.0".into()),
                executable_path: Some(path_a.clone()),
                detail: None,
                diagnostic: None,
            }],
        );
        entries.record(&observation, &configuration);
        let database = a.path().join("app.sqlite3");
        let store = ConfigurationStore::fixture(
            &database,
            RuntimeEntries::storage_identity(),
            entries,
            |_| Ok(()),
        )
        .unwrap();
        let controller = Arc::new(crate::agent_runtime::SessionController::default());
        let metadata = Mutex::new(agents::AgentMetadataCache::default());
        let generation_a = controller.preparation_generation("opencode").unwrap();
        let identity_a = store
            .verified()
            .unwrap()
            .runtime_identity(&configuration, "opencode")
            .unwrap();
        if initializing {
            std::fs::write(a.path().join("hold"), "").unwrap();
        }
        let work_controller = Arc::clone(&controller);
        let work_path = path_a.clone();
        let (finished, completion) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let result = initialize(&work_controller, &work_path, generation_a);
            let _ = finished.send(());
            result
        });
        let live_a = if initializing {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !a.path().join("started").exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(a.path().join("started").exists());
            None
        } else {
            let _ = completion.recv_timeout(Duration::from_secs(5));
            assert!(controller.is_connected("opencode"));
            Some(())
        };
        {
            let mut owner = store.lock().unwrap();
            let mut next = owner.clone();
            observation.options.get_mut("opencode").unwrap()[0].executable_path =
                Some(path_b.clone());
            next.record(&observation, &configuration);
            controller
                .publish_preparation_input("opencode", |changed| {
                    let replacement = entry_path_changed(&owner, &next, &configuration, "opencode");
                    owner.commit(next)?;
                    *changed = replacement;
                    metadata
                        .lock()
                        .unwrap()
                        .invalidate_configuration("opencode")?;
                    Ok(())
                })
                .unwrap();
        }
        if initializing {
            std::fs::remove_file(a.path().join("hold")).unwrap();
        }
        let result_a = worker.join().unwrap();
        if live_a.is_some() {
            let prepared = result_a.ok().expect("A was already live");
            assert!(!controller.preparation_is_live("opencode", &prepared));
        } else {
            assert!(result_a.is_err());
        }
        assert!(!controller.is_connected("opencode"));
        let current = store
            .verified()
            .unwrap()
            .runtime_identity(&configuration, "opencode")
            .unwrap();
        assert_eq!(current.executable_path, path_b);
        assert_ne!(current.executable_path, identity_a.executable_path);
        let published = controller.with_preparation_generation("opencode", generation_a, || {
            metadata.lock().unwrap().record_initialized_runtime(
                "opencode",
                &configuration,
                current.clone(),
            )
        });
        assert!(published.is_err(), "A cannot qualify B");
        assert!(
            metadata
                .lock()
                .unwrap()
                .configured_entry("opencode")
                .is_err()
        );
        let generation_b = controller.preparation_generation("opencode").unwrap();
        assert_ne!(generation_a, generation_b);
        std::fs::write(b.path().join("fail"), "").unwrap();
        assert!(initialize(&controller, &path_b, generation_b).is_err());
        assert!(!controller.is_connected("opencode"));
        std::fs::remove_file(b.path().join("fail")).unwrap();
        let prepared_b = initialize(&controller, &path_b, generation_b).unwrap();
        controller
            .with_preparation_generation("opencode", generation_b, || {
                metadata.lock().unwrap().record_initialized_runtime(
                    "opencode",
                    &configuration,
                    current,
                )
            })
            .unwrap();
        assert_eq!(
            metadata
                .lock()
                .unwrap()
                .configured_entry("opencode")
                .unwrap()
                .executable_path,
            path_b
        );
        assert!(controller.preparation_is_live("opencode", &prepared_b));
        {
            let mut owner = store.lock().unwrap();
            let mut next = owner.clone();
            observation.options.get_mut("opencode").unwrap()[0].version = Some("2.0.0".into());
            next.record(&observation, &configuration);
            controller
                .publish_preparation_input("opencode", |changed| {
                    let replacement = entry_path_changed(&owner, &next, &configuration, "opencode");
                    owner.commit(next)?;
                    *changed = replacement;
                    Ok(())
                })
                .unwrap();
        }
        assert_eq!(
            controller.preparation_generation("opencode").unwrap(),
            generation_b
        );
        assert!(controller.preparation_is_live("opencode", &prepared_b));
        controller.invalidate("opencode");
        controller
            .request_close_agent_connections(Duration::from_secs(2))
            .unwrap();
    }
}
