use super::AcceptPreparation;
use crate::{
    ProjectId,
    authority::{AuthorityError, ChangeId},
    authority_storage::{AuthorityRepository, error},
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub(crate) const SCHEMA: &str = include_str!("preparation_requests/schema.sql");
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreparationRequest {
    pub command_id: String,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub revision: u64,
    pub acceptance_basis: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase", deny_unknown_fields)]
pub enum PreparationReceipt {
    Running,
    NotAdmitted,
    Finished {
        result: Result<AcceptPreparation, serde_json::Value>,
        resources: serde_json::Value,
    },
}
pub struct PreparationRequests<'a> {
    authority: &'a mut AuthorityRepository,
}
impl AuthorityRepository {
    pub fn accept_preparation_requests(&mut self) -> PreparationRequests<'_> {
        PreparationRequests { authority: self }
    }
}
fn read(
    db: &Connection,
    request: &PreparationRequest,
) -> Result<Option<PreparationReceipt>, AuthorityError> {
    let raw: Option<(String, String)> = db
        .query_row(
            "SELECT request_json,state_json FROM accept_preparation_requests WHERE command_id=?1",
            [&request.command_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    raw.map(|(identity, state)| {
        let identity: PreparationRequest = serde_json::from_str(&identity).map_err(error)?;
        if identity != *request {
            return Err(error(
                "Original Accept preparation request identity changed",
            ));
        }
        serde_json::from_str(&state).map_err(error)
    })
    .transpose()
}
fn insert(
    db: &Connection,
    request: &PreparationRequest,
    state: &PreparationReceipt,
) -> Result<(), AuthorityError> {
    db.execute(
        "INSERT INTO accept_preparation_requests VALUES(?1,?2,?3,?4)",
        (
            &request.command_id,
            request.project_id.as_str(),
            serde_json::to_string(request).map_err(error)?,
            serde_json::to_string(state).map_err(error)?,
        ),
    )
    .map_err(error)?;
    Ok(())
}
impl PreparationRequests<'_> {
    pub fn begin(&mut self, request: &PreparationRequest) -> Result<(), AuthorityError> {
        let tx = self
            .authority
            .begin_project_write(
                &request.project_id,
                crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("authority"),
            )
            .map_err(error)?;
        if read(&tx, request)?.is_some() {
            return Err(error(
                "Original Accept preparation was already admitted or closed",
            ));
        }
        insert(&tx, request, &PreparationReceipt::Running)?;
        tx.commit().map_err(error)
    }
    pub fn finish(
        &mut self,
        request: &PreparationRequest,
        receipt: &PreparationReceipt,
    ) -> Result<(), AuthorityError> {
        if !matches!(receipt, PreparationReceipt::Finished { .. }) {
            return Err(error("Preparation completion requires its actual result"));
        }
        let tx = self
            .authority
            .begin_project_write(
                &request.project_id,
                crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("authority"),
            )
            .map_err(error)?;
        match read(&tx, request)? {
            Some(PreparationReceipt::Running) => {}
            Some(prior)
                if serde_json::to_value(&prior).map_err(error)?
                    == serde_json::to_value(receipt).map_err(error)? =>
            {
                return Ok(());
            }
            _ => {
                return Err(error(
                    "Original Accept preparation completion cannot be replaced",
                ));
            }
        }
        tx.execute(
            "UPDATE accept_preparation_requests SET state_json=?2 WHERE command_id=?1",
            (
                &request.command_id,
                serde_json::to_string(receipt).map_err(error)?,
            ),
        )
        .map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn reconcile(
        &mut self,
        request: &PreparationRequest,
    ) -> Result<PreparationReceipt, AuthorityError> {
        let tx = self
            .authority
            .begin_project_write(
                &request.project_id,
                crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("authority"),
            )
            .map_err(error)?;
        let receipt = match read(&tx, request)? {
            Some(receipt) => receipt,
            None => {
                insert(&tx, request, &PreparationReceipt::NotAdmitted)?;
                PreparationReceipt::NotAdmitted
            }
        };
        tx.commit().map_err(error)?;
        Ok(receipt)
    }
}
#[cfg(test)]
mod tests;
