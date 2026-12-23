#![cfg(test)]
use super::*;

fn collect_probes(
    definitions: &[AgentIntegrationDefinition],
    configuration: &AgentConfiguration,
    node: Option<&Path>,
    resource_dir: &Path,
    resolve: impl FnOnce(&[String]) -> Result<BTreeMap<String, Option<PathBuf>>, ErrorInput>,
) -> BTreeMap<String, Vec<AgentRuntimeOptionProbe>> {
    // Definitions without runtime options produce an empty inventory and no callbacks.
    let probes = std::sync::Mutex::new(
        definitions
            .iter()
            .map(|definition| (definition.adapter.clone(), Vec::new()))
            .collect::<BTreeMap<_, _>>(),
    );
    runtime_option_probes_with(
        definitions,
        configuration,
        node,
        resource_dir,
        resolve,
        |adapter, probe| {
            probes
                .lock()
                .unwrap()
                .entry(adapter.to_owned())
                .or_default()
                .push(probe.clone());
        },
    );
    probes.into_inner().unwrap()
}

#[cfg(unix)]
#[test]
fn one_inventory_resolves_once_and_preserves_failures_for_retry() {
    let configuration = AgentConfiguration::default();
    let mut definitions = integration_definitions_for(&configuration);
    for definition in &mut definitions {
        definition
            .runtime_options
            .retain(|option| option.id != CODEX_APP_RUNTIME);
    }
    let mut calls = 0;
    let resources = tempfile::tempdir().unwrap();
    let failed = collect_probes(
        &definitions,
        &configuration,
        None,
        resources.path(),
        |commands| {
            calls += 1;
            assert_eq!(
                commands.len(),
                commands.iter().collect::<BTreeSet<_>>().len()
            );
            assert!(commands.iter().any(|command| command == "codex"));
            Err("fixture shell failed".into())
        },
    );
    assert_eq!(calls, 1);
    assert_eq!(failed.len(), definitions.len());
    assert!(
        failed["codex"]
            .iter()
            .any(|probe| probe.detail.as_deref() == Some("fixture shell failed"))
    );
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("codex");
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(&executable, "#!/bin/sh\necho 'codex-cli 0.158.0'\n").unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
    let retried = collect_probes(&definitions, &configuration, None, resources.path(), |_| {
        calls += 1;
        Ok(BTreeMap::from([("codex".into(), Some(executable))]))
    });
    assert_eq!(calls, 2);
    assert!(retried["codex"].iter().any(|probe| probe.available));
}

#[cfg(unix)]
#[test]
fn version_probes_start_together_and_each_runs_once() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let configuration = AgentConfiguration::default();
    let definitions = integration_definitions_for(&configuration)
        .into_iter()
        .filter(|definition| matches!(definition.adapter.as_str(), "claude" | "opencode"))
        .collect::<Vec<_>>();
    assert_eq!(definitions.len(), 2);
    let mut resolved = BTreeMap::new();
    for (adapter, peer) in [("claude", "opencode"), ("opencode", "claude")] {
        let program = root.path().join(adapter);
        let started = root.path().join(format!("{adapter}.started"));
        let peer_started = root.path().join(format!("{peer}.started"));
        std::fs::write(&program, format!(
            "#!/bin/sh\necho \"$1\" >> '{}'\ni=0\nwhile [ ! -f '{}' ]; do\n  i=$((i+1))\n  [ $i -lt 100 ] || exit 1\n  sleep 0.02\ndone\necho fixture-1.0\n",
            started.display(), peer_started.display(),
        )).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        resolved.insert(
            agent_definition(adapter).unwrap().command.to_string(),
            Some(program),
        );
    }
    let result = collect_probes(
        &definitions,
        &configuration,
        Some(Path::new("/bin/sh")),
        root.path(),
        |_| Ok(resolved),
    );
    for adapter in ["claude", "opencode"] {
        assert_eq!(result[adapter].len(), 1);
        assert!(result[adapter][0].available, "{:?}", result[adapter]);
        assert_eq!(result[adapter][0].version.as_deref(), Some("fixture-1.0"));
        assert_eq!(
            std::fs::read_to_string(root.path().join(format!("{adapter}.started"))).unwrap(),
            "--version\n"
        );
    }
}

#[cfg(unix)]
#[test]
fn an_empty_version_is_unavailable_until_the_program_is_repaired() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("agent");
    std::fs::write(&executable, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
    let option = integration_definition("codex")
        .unwrap()
        .runtime_options
        .remove(0);
    let probe = || {
        runtime_option_probe(
            "codex",
            &option,
            None,
            Ok(Some(executable.clone())),
            Some(Path::new("/bin/sh")),
        )
    };
    let failed = probe();
    assert!(
        failed.available,
        "version diagnostics must not revoke a located executable"
    );
    assert!(failed.detail.unwrap().contains("did not report a version"));
    std::fs::write(&executable, "#!/bin/sh\necho codex-cli 0.158.0\n").unwrap();
    let repaired = probe();
    assert!(repaired.available);
    assert_eq!(repaired.version.as_deref(), Some("codex-cli 0.158.0"));
    assert!(repaired.detail.is_none());
}

#[cfg(unix)]
#[test]
fn native_without_node_observes_once_and_saved_catalog_reads_never_reprobe() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("opencode");
    let calls = root.path().join("calls");
    std::fs::write(&executable, format!(r#"#!/bin/sh
printf '%s\n' "$*" >> '{}'
case "$*" in
--version) echo '2.2.5';;
'--standalone api GET /api/model') echo '{{"data":[{{"providerID":"fixture","id":"native","modelID":"underlying-native"}}]}}';;
*) exit 71;;
esac
"#, calls.display())).unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
    let option = integration_definition("opencode")
        .unwrap()
        .runtime_options
        .remove(0);
    let observed = runtime_option_probe(
        "opencode",
        &option,
        None,
        Ok(Some(executable.clone())),
        None,
    );
    assert!(observed.available, "{:?}", observed);
    assert_eq!(observed.version.as_deref(), Some("2.2.5"));
    let mut cache = AgentMetadataCache::default();
    let version = observed.version.unwrap();
    cache
        .record_initialized_runtime(
            "opencode",
            &AgentConfiguration::default(),
            AgentRuntimeIdentity {
                executable_path: executable.clone(),
                version_major: agent_version_major("opencode", &version),
                version,
            },
        )
        .unwrap();
    for _ in 0..2 {
        let models = discover_models_with_metadata(
            "opencode",
            &executable,
            None,
            cache.entries.get("opencode"),
            Some(root.path()),
            ModelDiscoveryBudget::default(),
        )
        .unwrap();
        assert_eq!(models[0].id, "fixture/native");
    }
    assert_eq!(
        std::fs::read_to_string(calls)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "--version",
            "--standalone api GET /api/model",
            "--standalone api GET /api/model"
        ]
    );
}
