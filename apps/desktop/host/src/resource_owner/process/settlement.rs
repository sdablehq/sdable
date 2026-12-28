use super::*;
use sdable_core::managed_storage::Snapshot;

struct RunSnapshot {
    main: Snapshot<ResourceRecord>,
    helpers: Vec<Snapshot<ResourceRecord>>,
    stable: bool,
}

fn read_main(run_directory: &Path) -> Result<Snapshot<ResourceRecord>, ErrorInput> {
    let path = run_directory.join("resource-owner.json");
    let key = run_directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid Preview run directory")?;
    let main = read_current(&path, &Identity::runtime(KIND, key, SCHEMA_VERSION), valid)
        .map_err(ErrorInput::from)?;
    if main.value.scope.record_path != path || main.value.scope.run_directory != run_directory {
        return Err("Preview main record scope mismatch".into());
    }
    Ok(main)
}

fn read_run(run_directory: &Path) -> Result<RunSnapshot, ErrorInput> {
    let main = read_main(run_directory)?;
    let helpers: Vec<_> = protocol::helper_snapshot_outcomes(run_directory)?
        .into_iter()
        .collect::<Result<_, _>>()?;
    for helper in &helpers {
        protocol::validate_helper_scope(&main.value, &helper.value)?;
    }
    let after = read_main(run_directory)?;
    let stable = main.revision == after.revision && main.value.generation == after.value.generation;
    Ok(RunSnapshot {
        main,
        helpers,
        stable,
    })
}

fn snapshots_settled(first: &RunSnapshot, second: &RunSnapshot) -> bool {
    if !first.stable
        || !second.stable
        || first.main.revision != second.main.revision
        || first.main.value.generation != second.main.value.generation
        || first.helpers.len() != second.helpers.len()
        || first
            .helpers
            .iter()
            .zip(&second.helpers)
            .any(|(left, right)| {
                left.revision != right.revision
                    || left.value.scope.record_path != right.value.scope.record_path
            })
    {
        return false;
    }
    protocol::records_settled(
        &second.main.value,
        second.helpers.iter().map(|snapshot| &snapshot.value),
    )
}

pub(crate) fn observe_run_settled(run_directory: &Path) -> Result<bool, ErrorInput> {
    api::owned((|| {
        let first = read_run(run_directory)?;
        let second = read_run(run_directory)?;
        Ok(snapshots_settled(&first, &second) && isolation_settled(run_directory)?)
    })())
}

#[cfg(test)]
#[path = "settlement_tests.rs"]
mod tests;
