use super::*;

pub(super) fn finish(
    context: &MaterialContext<'_>,
    git: &GitSession,
    execution: Arc<Execution>,
    generation: &str,
) -> Result<(), ErrorInput> {
    let mut repo = sdable_core::session::DefinitionPlanRepository::open(
        context.database_path,
        context.project_id,
    )
    .map_err(ErrorInput::source)?;
    let registered = repo
        .material_generation(context.owner)
        .map_err(ErrorInput::source)?
        .ok_or_else(|| failure("Definition material generation is missing"))?;
    if registered.generation != generation {
        return Err(failure("Definition material generation changed"));
    }
    let cleanup_request = registered
        .cleanup_request
        .unwrap_or_else(|| format!("definition-material-cleanup:{generation}"));
    repo.close_material_generation(context.owner, generation, &cleanup_request)
        .map_err(ErrorInput::source)?;
    let cleanup_source = registered.basis.source.clone();
    let proof: use_lease::UseLease = git.with_workspace_cleanup(&cleanup_source, |operation| {
        repo.mark_material_cleanup_proven(
        context.owner,
        generation,
        &cleanup_request,
        |registered| {
            if registered.phase == sdable_core::session::DefinitionMaterialPhase::CleanupProven
                && !present(&execution.scope.record.with_extension("use.lock"))?
            {
                return Err(failure(
                    "Proven Definition generation lost its original use lock; retaining material",
                ));
            }
            let record = execution.snapshot()?;
            if record.generation != registered.generation
                || record.owner != registered.owner
                || record.source != registered.basis.source
                || record.common != registered.basis.common
                || record.commit != registered.basis.commit
            {
                return Err(failure(
                    "Definition cleanup basis differs from its registered generation",
                ));
            }
            if Arc::strong_count(&execution) != 1 {
                return Err(failure(
                    "Definition generation still has execution users; retain its resources",
                ));
            }
            operation.with_executor(process::cleanup_executor(Arc::clone(&execution)), |scoped| {
                cleanup::recover_scoped(&execution, scoped)
            })?;
            if let Some(error) = execution.take_command_failure() {
                return Err(error);
            }
            let proof = use_lease::UseLease::acquire(&execution.scope, true).map_err(|error| {
                execution.resource_failure(error, "finalRelease", "materialCleanup")
            })?;
            cleanup::settle_released(&execution)?;
            Ok::<_, ErrorInput>(proof)
        },
        )
    })?;
    let mut proof = Some(proof);
    let result: Result<(), ErrorInput> =
        repo.settle_material_generation_with(context.owner, generation, &cleanup_request, |_| {
            let root = execution
                .scope
                .record
                .parent()
                .ok_or_else(|| failure("Definition generation root is missing"))?;
            for entry in fs::read_dir(root).map_err(ErrorInput::from)? {
                let entry = entry.map_err(ErrorInput::from)?;
                if !entry.file_type().map_err(ErrorInput::from)?.is_file()
                    || !matches!(
                        entry.file_name().to_str(),
                        Some("owner.json" | "owner.json.lock" | "owner.use.lock")
                    )
                {
                    return Err(failure(
                        "Definition generation contains unknown material; retaining it",
                    ));
                }
            }
            for path in [
                &execution.scope.record,
                &execution.scope.record.with_extension("use.lock"),
                &execution.scope.record.with_file_name("owner.json.lock"),
            ] {
                fs::remove_file(path).map_err(ErrorInput::from)?;
            }
            fs::remove_dir(root).map_err(ErrorInput::from)?;
            sync_parent(root)?;
            if present(root)? {
                return Err(failure("Definition generation remains after cleanup"));
            }
            proof.take().expect("cleanup use proof is held").release()?;
            Ok(())
        });
    let release = proof.map_or(Ok(()), use_lease::UseLease::release);
    match (result, release) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
        (Err(primary), Err(error)) => Err(with_cleanup(primary, error)),
    }
}

pub(super) fn finish_missing(
    context: &MaterialContext<'_>,
    git: &GitSession,
    source: &Path,
    generation: &sdable_core::session::DefinitionMaterialGeneration,
) -> Result<(), ErrorInput> {
    use sdable_core::session::DefinitionMaterialPhase;
    let cleanup_request = generation
        .cleanup_request
        .clone()
        .unwrap_or_else(|| format!("definition-material-cleanup:{}", generation.generation));
    let source = source.canonicalize().map_err(ErrorInput::from)?;
    if source != generation.basis.source {
        return Err(failure("Definition source differs from registered cleanup"));
    }
    let workspace_id =
        crate::git::definition_workspace_id(&generation.generation).map_err(ErrorInput::source)?;
    let basis = sdable_core::git_material::WorkspaceCleanupBasis {
        workspace_id,
        common_directory: generation.basis.common.clone(),
        commit: generation.basis.commit.clone(),
    };
    let root = source
        .join(".sdable/runtime/definition")
        .join(&generation.generation);
    let mut repo = sdable_core::session::DefinitionPlanRepository::open(
        context.database_path,
        context.project_id,
    )
    .map_err(ErrorInput::source)?;
    if generation.phase != DefinitionMaterialPhase::CleanupProven {
        if generation.record_published {
            return Err(failure(
                "Published Definition runtime record is missing; retaining original reference",
            ));
        }
        repo.close_material_generation(context.owner, &generation.generation, &cleanup_request)
            .map_err(ErrorInput::source)?;
        let guard: Option<sdable_core::managed_storage::WriterLease> = repo
            .mark_material_cleanup_proven(
                context.owner,
                &generation.generation,
                &cleanup_request,
                |registered| {
                    if registered.record_published {
                        return Err(failure("Definition record publication changed"));
                    }
                    git.verify_workspace_removed_with_basis(&source, &basis)
                        .map_err(ErrorInput::source)?;
                    if !present(&root)? {
                        return Ok::<_, ErrorInput>(None);
                    }
                    let metadata = fs::symlink_metadata(&root).map_err(ErrorInput::from)?;
                    if !metadata.is_dir() || metadata.file_type().is_symlink() {
                        return Err(failure(
                            "Unpublished Definition generation root is redirected",
                        ));
                    }
                    for entry in fs::read_dir(&root).map_err(ErrorInput::from)? {
                        let entry = entry.map_err(ErrorInput::from)?;
                        if !entry.file_type().map_err(ErrorInput::from)?.is_file()
                            || entry.file_name() != "owner.json.lock"
                        {
                            return Err(failure(
                                "Unpublished Definition generation contains unknown material",
                            ));
                        }
                    }
                    let writer = root.join("owner.json.lock");
                    if present(&writer)? {
                        Ok(Some(
                            sdable_core::managed_storage::WriterLease::try_acquire(
                                &root.join("owner.json"),
                            )
                            .map_err(ErrorInput::from)?,
                        ))
                    } else {
                        Ok(None)
                    }
                },
            )?;
        let result: Result<(), ErrorInput> = repo.settle_material_generation_with(
            context.owner,
            &generation.generation,
            &cleanup_request,
            |_| {
                git.verify_workspace_removed_with_basis(&source, &basis)
                    .map_err(ErrorInput::source)?;
                if present(&root)? {
                    let writer = root.join("owner.json.lock");
                    if present(&writer)? {
                        if guard.is_none() {
                            return Err(failure(
                                "Unpublished Definition writer appeared after proof",
                            ));
                        }
                        fs::remove_file(&writer).map_err(ErrorInput::from)?;
                    }
                    fs::remove_dir(&root).map_err(ErrorInput::from)?;
                    sync_parent(&root)?;
                }
                Ok(())
            },
        );
        drop(guard);
        return result;
    }
    repo.settle_material_generation_with(
        context.owner,
        &generation.generation,
        &cleanup_request,
        |_| {
            git.verify_workspace_removed_with_basis(&source, &basis)
                .map_err(ErrorInput::source)?;
            if !present(&root)? {
                return Ok::<_, ErrorInput>(());
            }
            let metadata = fs::symlink_metadata(&root).map_err(ErrorInput::from)?;
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(failure("Definition generation root is redirected"));
            }
            let record = root.join("owner.json");
            let writer = root.join("owner.json.lock");
            let use_lock = root.join("owner.use.lock");
            if present(&record)? || present(&root.join("io"))? {
                return Err(failure(
                    "Definition generation contains unverified material",
                ));
            }
            for entry in fs::read_dir(&root).map_err(ErrorInput::from)? {
                let entry = entry.map_err(ErrorInput::from)?;
                if !entry.file_type().map_err(ErrorInput::from)?.is_file()
                    || !matches!(
                        entry.file_name().to_str(),
                        Some("owner.json.lock" | "owner.use.lock")
                    )
                {
                    return Err(failure("Definition generation contains unknown material"));
                }
            }
            if present(&writer)? {
                let writer_lease = sdable_core::managed_storage::WriterLease::try_acquire(&record)
                    .map_err(ErrorInput::from)?;
                if present(&use_lock)? {
                    let scope = record::Scope {
                        source: source.clone(),
                        common: generation.basis.common.clone(),
                        key: generation.generation.clone(),
                        record: record.clone(),
                        io: root.join("io"),
                    };
                    let proof = use_lease::UseLease::acquire(&scope, true)?;
                    fs::remove_file(&use_lock).map_err(ErrorInput::from)?;
                    proof.release()?;
                }
                fs::remove_file(&writer).map_err(ErrorInput::from)?;
                drop(writer_lease);
            } else if present(&use_lock)? {
                return Err(failure("Definition use lock remains without its writer"));
            }
            fs::remove_dir(&root).map_err(ErrorInput::from)?;
            sync_parent(&root)?;
            Ok(())
        },
    )?;
    Ok(())
}

fn present(path: &Path) -> Result<bool, ErrorInput> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn sync_parent(path: &Path) -> Result<(), ErrorInput> {
    let parent = path
        .parent()
        .ok_or_else(|| failure("Definition generation parent is missing"))?;
    fs::File::open(parent)
        .and_then(|dir| dir.sync_all())
        .map_err(ErrorInput::from)
}
