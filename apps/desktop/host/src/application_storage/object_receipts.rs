use super::*;
use sdable_core::managed_storage::OwnerScope;

#[derive(Deserialize)]
struct ObjectReceipt {
    plan: ObjectPlan,
    phase: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ObjectPlan {
    request_id: String,
    path: PathBuf,
    owner: OwnerScope,
    kind: String,
}

fn identify(root: &Path, path: &Path, source: &str, request: &str) -> Result<OriginalRequest> {
    persistence::regular(path)?;
    let receipt: ObjectReceipt =
        serde_json::from_slice(&fs::read(path).map_err(error)?).map_err(error)?;
    let plan = receipt.plan;
    let target = path.with_file_name(source);
    let known_store = ApplicationStore::ALL
        .into_iter()
        .any(|store| target == store.path(root) && plan.kind == store.current_identity().kind);
    if !known_store
        || plan.owner != OwnerScope::Application
        || plan.request_id != request
        || !plan
            .path
            .ends_with(target.strip_prefix(root).map_err(error)?)
    {
        return Err(ApplicationStorageFailure::message(format!(
            "Application maintenance receipt identity mismatch at {}",
            path.display()
        )));
    }
    let phase = match receipt.phase.as_str() {
        "prepared" => "prepared",
        "published" => "published",
        "completed" => "completed",
        _ => {
            return Err(ApplicationStorageFailure::message(format!(
                "Unknown maintenance phase at {}",
                path.display()
            )));
        }
    };
    Ok(OriginalRequest {
        request_id: plan.request_id,
        phase,
    })
}

pub(super) fn inspect(root: &Path) -> Result<Option<OriginalRequest>> {
    let mut completed = None;
    let mut removal_receipt = false;
    for directory in [
        root.to_owned(),
        root.join("preview-runtime"),
        root.join("preview-runtime/bundles"),
    ] {
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(error(e)),
        };
        for entry in entries {
            let entry = entry.map_err(error)?;
            let name = entry.file_name();
            let Some(name) = name
                .to_str()
                .and_then(|s| s.strip_suffix(".json"))
                .and_then(|s| s.strip_prefix('.'))
            else {
                continue;
            };
            if name.starts_with("project-removals.sqlite3.maintenance-removal-upgrade-") {
                removal_receipt = true;
            }
            let Some((source, request)) = name.split_once(".receipt-") else {
                continue;
            };
            if !request.starts_with("json-upgrade-") && !request.starts_with("json-restore-") {
                continue;
            }
            let original = identify(root, &entry.path(), source, request)?;
            if original.phase != "completed" {
                return Ok(Some(original));
            }
            completed = Some(original);
        }
    }
    if removal_receipt {
        return Err("Existing development Removal maintenance receipt requires its original environment; original data was preserved".into());
    }
    Ok(completed)
}
