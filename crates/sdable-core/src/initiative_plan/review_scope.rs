use super::*;
use rusqlite::OptionalExtension;

pub(super) const CURRENT_CANDIDATES: &str = "established AS (
    SELECT i.identity,a.status,a.title,original.creation_sequence AS position,
           av.version_id,p.sequence AS draft_sequence,source.creation_sequence AS draft_position
    FROM identities i
    JOIN initiatives a ON a.initiative_id=i.identity
    JOIN initiative_plan_drafts original ON original.initiative_id=i.identity
    JOIN initiative_versions av ON av.version_id=(
        SELECT version_id FROM initiative_versions WHERE initiative_id=i.identity
        ORDER BY sequence DESC LIMIT 1
    )
    JOIN initiative_plan_versions p ON p.version_id=av.draft_version_id
    JOIN initiative_plan_drafts source ON source.initiative_id=p.initiative_id
), current_candidates AS (
    SELECT i.identity,d.initiative_id AS plan_id,v.version_id,v.title,original.creation_sequence AS position
    FROM identities i
    JOIN initiative_plan_drafts original ON original.initiative_id=i.identity
    LEFT JOIN established a ON a.identity=i.identity
    JOIN initiative_plan_drafts d ON d.initiative_id=(
        SELECT candidate.initiative_id FROM initiative_plan_drafts candidate
        WHERE candidate.abandoned=0 AND (
            (a.identity IS NULL AND candidate.target_kind='create' AND candidate.initiative_id=i.identity)
            OR (a.status='Active' AND candidate.target_kind='revise' AND candidate.target_initiative_id=i.identity)
        )
        ORDER BY candidate.creation_sequence DESC LIMIT 1
    )
    JOIN initiative_plan_versions v ON v.version_id=(
        SELECT version_id FROM initiative_plan_versions
        WHERE initiative_id=d.initiative_id ORDER BY sequence DESC LIMIT 1
    )
    WHERE a.identity IS NULL OR (d.creation_sequence,v.sequence)>(a.draft_position,a.draft_sequence)
)";

pub(super) fn require_revision_target(
    db: &Connection,
    initiative_id: &str,
) -> Result<(), ProjectStorageError> {
    match initiative_status(db, initiative_id)? {
        Some(InitiativeStatus::Active) => Ok(()),
        Some(_) => Err(fail(reject(
            "The initiative targeted for revision is no longer active",
            "initiative-terminal",
            "target.initiativeId",
        ))),
        None => Err(fail(reject(
            "The initiative targeted for revision is unavailable in this Project",
            "initiative-target-missing",
            "target.initiativeId",
        ))),
    }
}

fn initiative_status(
    db: &Connection,
    id: &str,
) -> Result<Option<InitiativeStatus>, ProjectStorageError> {
    db.query_row(
        "SELECT status FROM initiatives WHERE initiative_id=?1",
        [id],
        |row| {
            let value: String = row.get(0)?;
            serde_json::from_value(serde_json::Value::String(value)).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })
        },
    )
    .optional()
    .map_err(fail)
}

pub(super) fn require_editable_target(
    db: &Connection,
    draft: &drafts::DraftRow,
) -> Result<(), ProjectStorageError> {
    if draft.abandoned {
        return Err(drafts::reject_terminal());
    }
    match &draft.target {
        InitiativePlanTarget::Revise { initiative_id } => {
            require_revision_target(db, initiative_id)
        }
        InitiativePlanTarget::Create if initiative_status(db, &draft.initiative_id)?.is_some() => {
            Err(fail(reject(
                "This initiative draft was already confirmed",
                "initiative-already-confirmed",
                "initiativePlanId",
            )))
        }
        InitiativePlanTarget::Create => Ok(()),
    }
}

pub(super) fn current_version(
    db: &Connection,
    identity: &str,
) -> Result<Option<(String, String)>, ProjectStorageError> {
    db.query_row(
        &format!(
            "WITH identities(identity) AS (VALUES (?1)), {CURRENT_CANDIDATES}
                  SELECT plan_id,version_id FROM current_candidates"
        ),
        [identity],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .map_err(fail)
}

impl InitiativePlanRepository {
    pub fn review_sessions(&self, draft: &str) -> Result<Vec<String>, ProjectStorageError> {
        self.with_read(|db| {
            db.prepare(
                "WITH related(initiative_id) AS (
                    SELECT d.initiative_id FROM initiative_plan_drafts d
                    JOIN initiative_plan_drafts source ON source.initiative_id=?1
                    WHERE coalesce(d.target_initiative_id,d.initiative_id)
                        =coalesce(source.target_initiative_id,source.initiative_id)
                )
                SELECT session_id FROM initiative_plan_session_links JOIN related USING(initiative_id)
                UNION
                SELECT l.session_id FROM definition_plan_session_links l
                JOIN initiative_plan_members m ON m.plan_id=l.plan_id
                JOIN initiative_plan_versions v ON v.version_id=m.version_id
                JOIN related r ON r.initiative_id=v.initiative_id",
            )
            .map_err(fail)?
            .query_map([draft], |row| row.get(0))
            .map_err(fail)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(fail)
        })
    }
}
