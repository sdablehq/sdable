use super::super::agent_preparation::connection_error;
use super::*;

pub(crate) fn reconcile(state: &RegistryState) -> Result<(), ErrorInput> {
    let configuration = state.agent_configuration.verified()?;
    let mut store = state.agent_availability_confirmations.verified()?;
    let mut schedule = state
        .agent_connection_first_discovery
        .lock()
        .map_err(|_| "Agent first discovery schedule lock poisoned")?;
    let mut metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata lock poisoned")?;
    let mut next = schedule.clone();
    let mut entries = store.clone();
    if let Some(record) = &mut next {
        record.reconcile(&mut entries, &agents::integration_definitions());
    }
    let changed = *schedule != next;
    *schedule = next;
    store.retire(entries);
    let revoked = reconcile_validation(&configuration, &store, &mut metadata)?;
    store.flush_retired()?;
    if revoked {
        metadata.persist(&state.agent_metadata_path)?;
    }
    if let Some(record) = schedule.as_ref()
        && (record.active || !store.entries.is_empty())
        && changed
    {
        record.persist(&state.agent_connection_first_discovery_path)?;
    }
    Ok(())
}

pub(super) fn reconcile_validation(
    configuration: &agents::AgentConfiguration,
    entries: &RuntimeEntries,
    metadata: &mut agents::AgentMetadataCache,
) -> Result<bool, ErrorInput> {
    let mut changed = false;
    for definition in agents::integration_definitions_for(configuration) {
        let adapter = &definition.adapter;
        let Some(selected) = configuration.runtime_selection(adapter) else {
            continue;
        };
        let option = definition
            .runtime_options
            .iter()
            .find(|option| option.id == selected);
        let identity = entries.runtime_identity(configuration, adapter);
        let previous = metadata.entries.get(adapter);
        let reason = if option.is_none() {
            format!(
                "The selected runtime {selected} is no longer supported. Select a current runtime in Settings."
            )
        } else if let Some(entry) = previous {
            let matches = option.is_some_and(|option| {
                entry.adapter == *adapter
                    && entry.probe.id == *adapter
                    && entry.probe.executable_path.as_ref() == Some(&entry.executable_path)
                    && entry.runtime_fingerprint.agent == *adapter
                    && entry.runtime_fingerprint.runtime == option.runtime_contract
                    && entry.probe.runtime_contract == option.runtime_contract
                    && identity
                        .as_ref()
                        .is_ok_and(|runtime| runtime.executable_path == entry.executable_path)
            });
            if matches {
                continue;
            }
            format!(
                "Previous verification for {} does not match {selected}. Connect the current runtime in Settings.",
                entry.runtime_fingerprint.runtime
            )
        } else {
            continue;
        };
        if metadata.configured_entry(adapter).is_ok() {
            metadata.invalidate_configuration(adapter)?;
            changed = true;
        }
        let diagnostic =
            connection_error(adapter, &selected, "runtime", ErrorInput::message(reason));
        metadata
            .connection_warnings
            .insert(adapter.clone(), diagnostic);
    }
    Ok(changed)
}
