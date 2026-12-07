use super::*;
use crate::authority::{ChangeRecord, DefinitionDocuments};
use crate::openspec::SchemaBinding;
use crate::session::DefinitionReviewBundle;
use rusqlite::OptionalExtension;

#[derive(Debug, Clone)]
pub struct InitiativeMemberMaterial {
    pub member: InitiativeMemberRef,
    pub title: String,
    pub description: String,
    pub documents: DefinitionDocuments,
    pub schema_binding: Option<SchemaBinding>,
}

impl InitiativePlanRepository {
    pub fn read_member_material(
        &self,
        member: &InitiativeMemberRef,
    ) -> Result<Option<InitiativeMemberMaterial>, ProjectStorageError> {
        self.with_read(|db| read_member_material(db, &self.project, member))
    }
}

fn read_member_material(
    db: &Connection,
    project: &ProjectId,
    member: &InitiativeMemberRef,
) -> Result<Option<InitiativeMemberMaterial>, ProjectStorageError> {
    match member {
        InitiativeMemberRef::Plan {
            plan_id,
            version_id,
        } => {
            let review_json: Option<String> = db
                .query_row(
                    "SELECT review_json FROM definition_plan_project_versions
                     WHERE version_id=?1 AND plan_id=?2 AND intent='create'",
                    (version_id, plan_id),
                    |row| row.get(0),
                )
                .optional()
                .map_err(fail)?;
            let review_json = review_json.ok_or_else(|| {
                fail(reject(
                    "The referenced Plan version is unavailable in this Project",
                    "initiative-member-material-missing",
                    "member",
                ))
            })?;
            let review: DefinitionReviewBundle =
                serde_json::from_str(&review_json).map_err(fail)?;
            let title = review
                .title
                .clone()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| "Predecessor Plan".to_owned());
            let description = if review.description.trim().is_empty() {
                title.clone()
            } else {
                review.description.clone()
            };
            Ok(Some(InitiativeMemberMaterial {
                member: member.clone(),
                title,
                description,
                documents: review.documents,
                schema_binding: review.schema_binding,
            }))
        }
        InitiativeMemberRef::Change {
            change_id,
            revision,
            definition_fingerprint,
            frozen_revision,
            frozen_fingerprint,
            definition_edit_revision,
        } => {
            let record = crate::authority_storage::read::project_change(db, change_id)
                .map_err(fail)?
                .ok_or_else(|| {
                    fail(reject(
                        "The referenced Change is unavailable in this Project",
                        "initiative-member-material-missing",
                        "member",
                    ))
                })?;
            let change: ChangeRecord = serde_json::from_value(record).map_err(fail)?;
            if &change.project_id != project {
                return Err(fail(reject(
                    "The referenced Change belongs to another Project",
                    "initiative-member-cross-project",
                    "member",
                )));
            }
            let frozen_rev = change
                .frozen_definition
                .as_ref()
                .map(|definition| definition.revision);
            let frozen_fp = change
                .frozen_definition
                .as_ref()
                .map(|definition| definition.semantic_fingerprint.clone());
            let matches = change.revision == *revision
                && change.definition_fingerprint == *definition_fingerprint
                && frozen_rev == *frozen_revision
                && frozen_fp == *frozen_fingerprint
                && change.definition_edit_revision == *definition_edit_revision;
            if !matches {
                return Err(fail(reject(
                    "The referenced Change material changed after the draft bound it",
                    "initiative-member-material-changed",
                    "member",
                )));
            }
            let Some(documents) = change.definition_documents else {
                return Ok(None);
            };
            let title = change.title.clone();
            let description = if change.description.trim().is_empty() {
                title.clone()
            } else {
                change.description.clone()
            };
            Ok(Some(InitiativeMemberMaterial {
                member: member.clone(),
                title,
                description,
                documents,
                schema_binding: None,
            }))
        }
    }
}
