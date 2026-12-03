use super::*;

fn decode(row: &rusqlite::Row<'_>) -> rusqlite::Result<DefinitionMaterialGeneration> {
    let phase = match row.get::<_, String>(3)?.as_str() {
        "registered" => DefinitionMaterialPhase::Registered,
        "active" => DefinitionMaterialPhase::Active,
        "closing" => DefinitionMaterialPhase::Closing,
        "cleanup_proven" => DefinitionMaterialPhase::CleanupProven,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    Ok(DefinitionMaterialGeneration {
        owner: row.get(0)?,
        generation: row.get(1)?,
        request_id: row.get(2)?,
        phase,
        basis: DefinitionMaterialBasis {
            source: PathBuf::from(row.get::<_, String>(4)?),
            common: PathBuf::from(row.get::<_, String>(5)?),
            commit: row.get(6)?,
        },
        cleanup_request: row.get(7)?,
        record_published: row.get(8)?,
    })
}
pub(super) fn read(
    db: &Connection,
    owner: &str,
) -> Result<Option<DefinitionMaterialGeneration>, ProjectStorageError> {
    db.query_row("SELECT owner,generation,request_id,phase,source,common,commit_id,cleanup_request,record_published FROM definition_material_generations WHERE owner=?1", [owner], decode).optional().map_err(fail)
}

fn material_lease(
    path: &Path,
    database_identity: crate::project_storage::DatabaseIdentity,
    owner: &str,
) -> Result<crate::managed_storage::WriterLease, ProjectStorageError> {
    use sha2::{Digest, Sha256};
    let path = path.canonicalize().map_err(fail)?;
    let directory = path
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| fail("Material database parent is missing"))?;
    let path_bytes = path.as_os_str().as_encoded_bytes();
    let mut identity = Sha256::new();
    identity.update((path_bytes.len() as u64).to_le_bytes());
    identity.update(path_bytes);
    identity.update(database_identity.0.to_le_bytes());
    identity.update(database_identity.1.to_le_bytes());
    identity.update(owner.as_bytes());
    let identity = format!("{:x}", identity.finalize());
    let target = directory.join(format!(".definition-material-{identity}"));
    let deadline =
        std::time::Instant::now() + crate::project_storage::BeginWritePolicy::ORDINARY.total;
    loop {
        match crate::managed_storage::WriterLease::try_acquire(&target) {
            Ok(lease) => return Ok(lease),
            Err(crate::managed_storage::StorageError::Busy)
                if std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(
                    std::time::Duration::from_millis(10)
                        .min(deadline.saturating_duration_since(std::time::Instant::now())),
                );
            }
            Err(error) => return Err(fail(error)),
        }
    }
}

fn unchanged(
    db: &Connection,
    stored: &DefinitionMaterialGeneration,
) -> Result<(), ProjectStorageError> {
    if read(db, &stored.owner)?.as_ref() != Some(stored) {
        return Err(fail("Material generation changed during external work"));
    }
    Ok(())
}

impl DefinitionPlanRepository {
    pub fn outstanding_material_generations(
        &self,
    ) -> Result<Vec<DefinitionMaterialGeneration>, ProjectStorageError> {
        self.with_read(|db| {
            let mut statement = db.prepare("SELECT owner,generation,request_id,phase,source,common,commit_id,cleanup_request,record_published FROM definition_material_generations ORDER BY owner").map_err(fail)?;
            statement
                .query_map([], decode)
                .map_err(fail)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(fail)
        })
    }
    pub fn material_generation(
        &self,
        owner: &str,
    ) -> Result<Option<DefinitionMaterialGeneration>, ProjectStorageError> {
        self.with_read(|db| read(db, owner))
    }

    pub fn register_material_generation(
        &mut self,
        owner: &str,
        generation: &str,
        request: &str,
        basis: &DefinitionMaterialBasis,
    ) -> Result<(), ProjectStorageError> {
        let source = basis
            .source
            .to_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| fail("Material source path is invalid"))?;
        let common = basis
            .common
            .to_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| fail("Material common path is invalid"))?;
        if !basis.source.is_absolute()
            || !basis.common.is_absolute()
            || [owner, generation, request, &basis.commit]
                .iter()
                .any(|s| s.trim().is_empty())
        {
            return Err(fail(
                "Material generation identity or cleanup basis is invalid",
            ));
        }
        let _operation = material_lease(&self.path, self.database_identity, owner)?;
        let tx = crate::project_storage::begin_write_as_project_expected(
            &self.path,
            &self.project,
            self.database_identity,
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session"),
        )
        .map_err(fail)?;
        tx.execute("INSERT INTO definition_material_generations(owner,generation,request_id,phase,source,common,commit_id,record_published) VALUES (?1,?2,?3,'registered',?4,?5,?6,0) ON CONFLICT(owner) DO NOTHING", (owner,generation,request,source,common,&basis.commit)).map_err(fail)?;
        let stored = read(&tx, owner)?.ok_or_else(|| fail("Material generation disappeared"))?;
        if stored.generation != generation
            || stored.request_id != request
            || stored.basis != *basis
            || !matches!(
                stored.phase,
                DefinitionMaterialPhase::Registered | DefinitionMaterialPhase::Active
            )
        {
            return Err(fail("Another material generation remains unsettled"));
        }
        tx.commit().map_err(fail)
    }

    pub fn close_material_generation(
        &mut self,
        owner: &str,
        generation: &str,
        cleanup_request: &str,
    ) -> Result<(), ProjectStorageError> {
        if cleanup_request.trim().is_empty() {
            return Err(fail("Material cleanup request is missing"));
        }
        let _operation = material_lease(&self.path, self.database_identity, owner)?;
        let tx = crate::project_storage::begin_write_as_project_expected(
            &self.path,
            &self.project,
            self.database_identity,
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session"),
        )
        .map_err(fail)?;
        let stored = read(&tx, owner)?.ok_or_else(|| fail("Material generation is missing"))?;
        if stored.generation != generation {
            return Err(fail("Material generation changed"));
        }
        match stored.phase {
            DefinitionMaterialPhase::Registered | DefinitionMaterialPhase::Active => {
                tx.execute("UPDATE definition_material_generations SET phase='closing',cleanup_request=?1 WHERE owner=?2 AND generation=?3 AND phase IN ('registered','active')", (cleanup_request,owner,generation)).map_err(fail)?;
            }
            DefinitionMaterialPhase::Closing
                if stored.cleanup_request.as_deref() == Some(cleanup_request) => {}
            DefinitionMaterialPhase::CleanupProven
                if stored.cleanup_request.as_deref() == Some(cleanup_request) => {}
            DefinitionMaterialPhase::Closing | DefinitionMaterialPhase::CleanupProven => {
                return Err(fail("Material cleanup belongs to another request"));
            }
        }
        tx.commit().map_err(fail)
    }

    pub fn publish_material_generation<T, E: From<ProjectStorageError>>(
        &mut self,
        owner: &str,
        generation: &str,
        f: impl FnOnce(&DefinitionMaterialGeneration) -> Result<T, E>,
    ) -> Result<T, E> {
        let _operation =
            material_lease(&self.path, self.database_identity, owner).map_err(E::from)?;
        let stored = self
            .with_read(|db| read(db, owner))
            .map_err(E::from)?
            .ok_or_else(|| E::from(fail("Material generation is missing")))?;
        if stored.generation != generation
            || !matches!(
                stored.phase,
                DefinitionMaterialPhase::Registered | DefinitionMaterialPhase::Active
            )
        {
            return Err(E::from(fail("Material generation is closed or changed")));
        }
        let result = f(&stored)?;
        let tx = crate::project_storage::begin_write_as_project_expected(
            &self.path,
            &self.project,
            self.database_identity,
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session"),
        )
        .map_err(|error| E::from(fail(error)))?;
        unchanged(&tx, &stored).map_err(E::from)?;
        if stored.phase == DefinitionMaterialPhase::Registered {
            tx.execute("UPDATE definition_material_generations SET phase='active',record_published=1 WHERE owner=?1 AND generation=?2 AND phase='registered'", (owner,generation)).map_err(|error| E::from(fail(error)))?;
        }
        tx.commit().map_err(|error| E::from(fail(error)))?;
        Ok(result)
    }

    pub fn with_active_material_generation<T, E: From<ProjectStorageError>>(
        &mut self,
        owner: &str,
        generation: &str,
        f: impl FnOnce(&DefinitionMaterialGeneration) -> Result<T, E>,
    ) -> Result<T, E> {
        let _operation =
            material_lease(&self.path, self.database_identity, owner).map_err(E::from)?;
        let stored = self
            .with_read(|db| read(db, owner))
            .map_err(E::from)?
            .ok_or_else(|| E::from(fail("Material generation is missing")))?;
        if stored.generation != generation || stored.phase != DefinitionMaterialPhase::Active {
            return Err(E::from(fail("Material generation is closed or changed")));
        }
        let result = f(&stored)?;
        Ok(result)
    }

    pub fn mark_material_cleanup_proven<T, E: From<ProjectStorageError>>(
        &mut self,
        owner: &str,
        generation: &str,
        cleanup_request: &str,
        f: impl FnOnce(&DefinitionMaterialGeneration) -> Result<T, E>,
    ) -> Result<T, E> {
        let _operation =
            material_lease(&self.path, self.database_identity, owner).map_err(E::from)?;
        let stored = self
            .with_read(|db| read(db, owner))
            .map_err(E::from)?
            .ok_or_else(|| E::from(fail("Material generation is missing")))?;
        if stored.generation != generation
            || !matches!(
                stored.phase,
                DefinitionMaterialPhase::Closing | DefinitionMaterialPhase::CleanupProven
            )
            || stored.cleanup_request.as_deref() != Some(cleanup_request)
        {
            return Err(E::from(fail(
                "Material cleanup request or generation differs",
            )));
        }
        let guard = f(&stored)?;
        let tx = crate::project_storage::begin_write_as_project_expected(
            &self.path,
            &self.project,
            self.database_identity,
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session"),
        )
        .map_err(|error| E::from(fail(error)))?;
        unchanged(&tx, &stored).map_err(E::from)?;
        if stored.phase == DefinitionMaterialPhase::Closing {
            tx.execute("UPDATE definition_material_generations SET phase='cleanup_proven' WHERE owner=?1 AND generation=?2 AND cleanup_request=?3 AND phase='closing'", (owner,generation,cleanup_request)).map_err(|error| E::from(fail(error)))?;
        }
        tx.commit().map_err(|error| E::from(fail(error)))?;
        Ok(guard)
    }

    pub fn settle_material_generation_with<E: From<ProjectStorageError>>(
        &mut self,
        owner: &str,
        generation: &str,
        cleanup_request: &str,
        f: impl FnOnce(&DefinitionMaterialGeneration) -> Result<(), E>,
    ) -> Result<(), E> {
        let _operation =
            material_lease(&self.path, self.database_identity, owner).map_err(E::from)?;
        let stored = self
            .with_read(|db| read(db, owner))
            .map_err(E::from)?
            .ok_or_else(|| E::from(fail("Material generation is missing")))?;
        if stored.generation != generation
            || stored.phase != DefinitionMaterialPhase::CleanupProven
            || stored.cleanup_request.as_deref() != Some(cleanup_request)
        {
            return Err(E::from(fail(
                "Material cleanup request or generation differs",
            )));
        }
        f(&stored)?;
        let tx = crate::project_storage::begin_write_as_project_expected(
            &self.path,
            &self.project,
            self.database_identity,
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session"),
        )
        .map_err(|error| E::from(fail(error)))?;
        unchanged(&tx, &stored).map_err(E::from)?;
        let count = tx.execute("DELETE FROM definition_material_generations WHERE owner=?1 AND generation=?2 AND phase='cleanup_proven' AND cleanup_request=?3", (owner,generation,cleanup_request)).map_err(|error| E::from(fail(error)))?;
        if count != 1 {
            return Err(E::from(fail(
                "Material generation changed during settlement",
            )));
        }
        tx.commit().map_err(|error| E::from(fail(error)))
    }
}

#[cfg(test)]
mod tests;
