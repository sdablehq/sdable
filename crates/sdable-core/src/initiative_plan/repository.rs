use super::*;
use crate::authority_storage::{READ_DEADLINE, read_owned_expected};
use rusqlite::OptionalExtension;

pub struct InitiativePlanRepository {
    pub(super) path: PathBuf,
    pub(super) project: ProjectId,
    pub(super) database_identity: crate::project_storage::DatabaseIdentity,
}

impl InitiativePlanRepository {
    pub fn open(path: &Path, project: &ProjectId) -> Result<Self, ProjectStorageError> {
        let identity = crate::project_storage::database_identity(path).map_err(fail)?;
        read_owned_expected(path, project, identity, READ_DEADLINE, |_| Ok(())).map_err(fail)?;
        if crate::project_storage::database_identity(path).map_err(fail)? != identity {
            return Err(fail(
                "Project database identity changed while opening initiative plans",
            ));
        }
        Ok(Self {
            path: path.to_owned(),
            project: project.clone(),
            database_identity: identity,
        })
    }

    pub(super) fn with_read<T>(
        &self,
        read: impl FnOnce(&Connection) -> Result<T, ProjectStorageError>,
    ) -> Result<T, ProjectStorageError> {
        read_owned_expected(
            &self.path,
            &self.project,
            self.database_identity,
            READ_DEADLINE,
            |repository| read(&repository.db).map_err(crate::error::ErrorInput::source),
        )
        .map_err(fail)
    }

    pub(super) fn with_write<T>(
        &self,
        write: impl FnOnce(&Connection) -> Result<T, ProjectStorageError>,
    ) -> Result<T, ProjectStorageError> {
        let transaction = crate::project_storage::begin_write_as_project_expected(
            &self.path,
            &self.project,
            self.database_identity,
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session"),
        )
        .map_err(fail)?;
        let result = write(&transaction)?;
        transaction.commit().map_err(fail)?;
        Ok(result)
    }

    pub fn create_draft(
        &self,
        input: InitiativePlanCreate<'_>,
    ) -> Result<InitiativePlanDraft, ProjectStorageError> {
        self.create_draft_with_source(input, None)
    }

    pub fn create_draft_with_source(
        &self,
        input: InitiativePlanCreate<'_>,
        turn_id: Option<&str>,
    ) -> Result<InitiativePlanDraft, ProjectStorageError> {
        let title = validate_title(input.title)?;
        input.target.validate()?;
        if input.destination_ref.trim().is_empty() {
            return Err(fail(reject(
                "An initiative draft requires its destination reference",
                "initiative-invalid-input",
                "destinationRef",
            )));
        }
        if input.base_commit.trim().is_empty() {
            return Err(fail(reject(
                "An initiative draft requires its fixed base commit",
                "initiative-invalid-input",
                "baseCommit",
            )));
        }
        let digest = drafts::canonical_payload(&serde_json::json!({
            "kind": "create",
            "title": input.title,
            "description": input.description,
            "target": input.target,
            "destinationRef": input.destination_ref,
            "baseCommit": input.base_commit,
            "members": drafts::canonical_members(input.members),
        }))?;
        self.with_write(|db| {
            if let Some((draft, version)) = replay(db, input.request_id, &digest)? {
                if let Some(turn_id) = turn_id {
                    super::views::record_view_source(
                        db, input.request_id, &draft.initiative_id, &version.version_id, turn_id,
                    )?;
                }
                return Ok(draft);
            }
            if let InitiativePlanTarget::Revise { initiative_id } = input.target {
                review_scope::require_revision_target(db, initiative_id)?;
            }
            if let Some(session) = input.source_session
                && let Some(active) = active_draft_for_session(db, session)?
            {
                return Err(fail(reject(
                    &format!(
                        "This Session already holds active initiative draft {active}; abandon it before creating another"
                    ),
                    "initiative-draft-occupied",
                    "sessionId",
                )));
            }
            let members = members::resolve_members(db, &self.project, input.members)?;
            let creation_sequence: i64 = db
                .query_row(
                    "SELECT coalesce(max(creation_sequence),0)+1 FROM initiative_plan_drafts",
                    [],
                    |row| row.get(0),
                )
                .map_err(fail)?;
            let initiative = format!(
                "{INITIATIVE_ID_PREFIX}{}",
                uuid::Uuid::new_v4()
            );
            let (target_kind, target_initiative) = match input.target {
                InitiativePlanTarget::Create => ("create", None),
                InitiativePlanTarget::Revise { initiative_id } => {
                    ("revise", Some(initiative_id.as_str()))
                }
            };
            db.execute(
                "INSERT INTO initiative_plan_drafts
                    (initiative_id,creation_sequence,abandoned,target_kind,target_initiative_id,
                     destination_ref,base_commit)
                 VALUES(?1,?2,0,?3,?4,?5,?6)",
                (
                    &initiative,
                    creation_sequence,
                    target_kind,
                    target_initiative,
                    input.destination_ref,
                    input.base_commit,
                ),
            )
            .map_err(fail)?;
            let version = drafts::insert_version(db, &initiative, title, input.description, &members)?;
            db.execute(
                "INSERT INTO initiative_plan_receipts(request_id,payload_digest,version_id)
                 VALUES(?1,?2,?3)",
                (input.request_id, &digest, &version.version_id),
            )
            .map_err(fail)?;
            if let Some(session) = input.source_session {
                db.execute(
                    "INSERT INTO initiative_plan_session_links(session_id,initiative_id)
                     SELECT id,?1 FROM sessions WHERE id=?2
                     ON CONFLICT(session_id,initiative_id) DO NOTHING",
                    (&initiative, session),
                )
                .map_err(fail)?;
            }
            if let Some(turn_id) = turn_id {
                super::views::record_view_source(
                    db, input.request_id, &initiative, &version.version_id, turn_id,
                )?;
            }
            let versions = drafts::version_summaries(db, &initiative)?;
            Ok(InitiativePlanDraft {
                initiative_id: initiative,
                creation_sequence,
                abandoned: false,
                target: input.target.clone(),
                destination_ref: input.destination_ref.to_owned(),
                base_commit: input.base_commit.to_owned(),
                versions,
                current: Some(version),
            })
        })
    }

    pub fn update_draft(
        &self,
        input: InitiativePlanUpdate<'_>,
    ) -> Result<InitiativePlanVersion, ProjectStorageError> {
        let title = validate_title(input.title)?;
        let digest = drafts::canonical_payload(&serde_json::json!({
            "kind": "update",
            "initiativeId": input.initiative_id,
            "title": input.title,
            "description": input.description,
            "members": drafts::canonical_members(input.members),
        }))?;
        self.with_write(|db| {
            if let Some((_, version)) = replay(db, input.request_id, &digest)? {
                return Ok(version);
            }
            let draft = drafts::draft_row(db, input.initiative_id)?
                .ok_or_else(drafts::reject_missing_draft)?;
            review_scope::require_editable_target(db, &draft)?;
            let members = members::resolve_members(db, &self.project, input.members)?;
            let version = drafts::insert_version(
                db,
                input.initiative_id,
                title,
                input.description,
                &members,
            )?;
            db.execute(
                "INSERT INTO initiative_plan_receipts(request_id,payload_digest,version_id)
                 VALUES(?1,?2,?3)",
                (input.request_id, &digest, &version.version_id),
            )
            .map_err(fail)?;
            Ok(version)
        })
    }

    pub fn read_draft(
        &self,
        initiative: &str,
        version_id: Option<&str>,
    ) -> Result<InitiativePlanDraft, ProjectStorageError> {
        self.with_read(|db| {
            let draft =
                drafts::draft_row(db, initiative)?.ok_or_else(drafts::reject_missing_draft)?;
            let versions = drafts::version_summaries(db, initiative)?;
            let current = drafts::read_version(db, initiative, version_id)?;
            if version_id.is_some() && current.is_none() {
                return Err(fail(reject(
                    "The requested initiative candidate version is unavailable",
                    "initiative-version-missing",
                    "versionId",
                )));
            }
            Ok(InitiativePlanDraft {
                initiative_id: draft.initiative_id,
                creation_sequence: draft.creation_sequence,
                abandoned: draft.abandoned,
                target: draft.target,
                destination_ref: draft.destination_ref,
                base_commit: draft.base_commit,
                versions,
                current,
            })
        })
    }

    pub fn list_drafts(&self) -> Result<Vec<InitiativePlanDraftSummary>, ProjectStorageError> {
        self.with_read(|db| {
            let drafts = db
                .prepare(
                    "SELECT initiative_id,creation_sequence,target_kind,target_initiative_id,
                            destination_ref,base_commit
                     FROM initiative_plan_drafts WHERE abandoned=0
                     ORDER BY creation_sequence",
                )
                .map_err(fail)?
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                })
                .map_err(fail)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(fail)?;
            let mut summaries = Vec::with_capacity(drafts.len());
            for (initiative, creation_sequence, kind, target_id, destination_ref, base_commit) in
                drafts
            {
                let target = match kind.as_str() {
                    "create" => InitiativePlanTarget::Create,
                    "revise" => InitiativePlanTarget::Revise {
                        initiative_id: target_id.ok_or_else(|| {
                            fail("A revision draft is missing its initiative identity")
                        })?,
                    },
                    _ => return Err(fail("Unknown initiative target kind")),
                };
                let latest = drafts::version_summaries(db, &initiative)?.pop();
                let source_sessions = db
                    .prepare(
                        "SELECT session_id FROM initiative_plan_session_links
                         WHERE initiative_id=?1 ORDER BY session_id",
                    )
                    .map_err(fail)?
                    .query_map([&initiative], |row| row.get(0))
                    .map_err(fail)?
                    .collect::<rusqlite::Result<Vec<_>>>()
                    .map_err(fail)?;
                summaries.push(InitiativePlanDraftSummary {
                    initiative_id: initiative,
                    creation_sequence,
                    target,
                    destination_ref,
                    base_commit,
                    latest,
                    source_sessions,
                });
            }
            Ok(summaries)
        })
    }

    pub fn read_predecessors(
        &self,
        initiative: &str,
        direct_predecessors: &[String],
    ) -> Result<InitiativePlanAncestors, ProjectStorageError> {
        self.read_predecessors_version(initiative, None, direct_predecessors)
    }

    /// Reads the exact candidate version, so a check of an older version never composes the
    /// latest graph by accident.
    pub fn read_predecessors_at(
        &self,
        initiative: &str,
        version_id: &str,
        direct_predecessors: &[String],
    ) -> Result<InitiativePlanAncestors, ProjectStorageError> {
        self.read_predecessors_version(initiative, Some(version_id), direct_predecessors)
    }

    fn read_predecessors_version(
        &self,
        initiative: &str,
        version_id: Option<&str>,
        direct_predecessors: &[String],
    ) -> Result<InitiativePlanAncestors, ProjectStorageError> {
        self.with_read(|db| {
            let draft =
                drafts::draft_row(db, initiative)?.ok_or_else(drafts::reject_missing_draft)?;
            let version = drafts::read_version(db, initiative, version_id)?.ok_or_else(|| {
                fail(reject(
                    "The requested initiative candidate version is unavailable",
                    "initiative-version-missing",
                    "versionId",
                ))
            })?;
            ancestors::resolve_ancestors(
                &draft.initiative_id,
                &version,
                &draft.destination_ref,
                &draft.base_commit,
                direct_predecessors,
            )
        })
    }

    pub fn abandon_draft(&self, initiative: &str) -> Result<(), ProjectStorageError> {
        self.with_write(|db| {
            let draft =
                drafts::draft_row(db, initiative)?.ok_or_else(drafts::reject_missing_draft)?;
            if draft.abandoned {
                return Ok(());
            }
            db.execute(
                "UPDATE initiative_plan_drafts SET abandoned=1 WHERE initiative_id=?1",
                [initiative],
            )
            .map_err(fail)?;
            Ok(())
        })
    }

    pub fn active_draft_for_session(
        &self,
        session: &str,
    ) -> Result<Option<String>, ProjectStorageError> {
        self.with_read(|db| active_draft_for_session(db, session))
    }
}

fn replay(
    db: &Connection,
    request: &str,
    expected_digest: &str,
) -> Result<Option<(InitiativePlanDraft, InitiativePlanVersion)>, ProjectStorageError> {
    let stored = db
        .query_row(
            "SELECT r.payload_digest,r.version_id,v.initiative_id
             FROM initiative_plan_receipts r
             JOIN initiative_plan_versions v USING(version_id)
             WHERE r.request_id=?1",
            [request],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(fail)?;
    let Some((digest, version_id, initiative)) = stored else {
        return Ok(None);
    };
    if digest != expected_digest {
        return Err(fail(reject(
            "The operation identity already binds a different initiative draft payload",
            "initiative-request-mismatch",
            "requestId",
        )));
    }
    let draft = drafts::draft_row(db, &initiative)?.ok_or_else(drafts::reject_missing_draft)?;
    let version = drafts::read_version(db, &initiative, Some(&version_id))?.ok_or_else(|| {
        fail(reject(
            "The original initiative candidate version is unavailable",
            "initiative-version-missing",
            "requestId",
        ))
    })?;
    let versions = drafts::version_summaries(db, &initiative)?;
    Ok(Some((
        InitiativePlanDraft {
            initiative_id: draft.initiative_id,
            creation_sequence: draft.creation_sequence,
            abandoned: draft.abandoned,
            target: draft.target,
            destination_ref: draft.destination_ref,
            base_commit: draft.base_commit,
            versions,
            current: Some(version.clone()),
        },
        version,
    )))
}

fn active_draft_for_session(
    db: &Connection,
    session: &str,
) -> Result<Option<String>, ProjectStorageError> {
    db.query_row(
        "SELECT d.initiative_id FROM initiative_plan_session_links l
         JOIN initiative_plan_drafts d USING(initiative_id)
         WHERE l.session_id=?1 AND d.abandoned=0
         ORDER BY d.creation_sequence DESC LIMIT 1",
        [session],
        |row| row.get(0),
    )
    .optional()
    .map_err(fail)
}
