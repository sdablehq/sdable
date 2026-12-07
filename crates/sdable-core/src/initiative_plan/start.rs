use crate::{
    acceptance::{AcceptProgress, AcceptStep, AcceptStepState},
    authority::{ChangeId, Stage},
    authority_storage::read,
    error::ErrorInput,
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeStartBasis {
    pub initiative_id: String,
    pub predecessors: Vec<(ChangeId, String)>,
}

pub(crate) struct ReadyInitiative {
    id: String,
    members: Vec<super::readiness::MemberReadiness>,
}

impl ReadyInitiative {
    pub(crate) fn read(db: &Connection, id: String) -> Result<Option<Self>, ErrorInput> {
        let members = super::readiness::members(db, &id)?;
        Ok(super::readiness::ready(&members).then_some(Self { id, members }))
    }

    pub(crate) fn start_basis(
        &self,
        db: &Connection,
        change: &ChangeId,
    ) -> Result<Option<InitiativeStartBasis>, ErrorInput> {
        if !self
            .members
            .iter()
            .any(|member| &member.change_id == change && member.editable)
        {
            return Ok(None);
        }
        let depends_on: String = db.query_row(
            "SELECT depends_json FROM initiative_members WHERE initiative_id=?1 AND change_id=?2",
            (self.id.as_str(), change.as_str()),
            |row| row.get(0),
        )?;
        start_from_ready_graph(db, &self.id, &depends_on, &self.members)
    }
}

pub(crate) fn active_start_basis(
    db: &Connection,
    change: &ChangeId,
) -> Result<Option<InitiativeStartBasis>, ErrorInput> {
    let initiative: Option<String> = db
        .query_row(
            "SELECT initiative_id FROM initiative_membership WHERE change_id=?1",
            [change.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(id) = initiative else {
        return Ok(None);
    };
    let Some(ready) = ReadyInitiative::read(db, id)? else {
        return Ok(None);
    };
    ready.start_basis(db, change)
}

fn start_from_ready_graph(
    db: &Connection,
    initiative_id: &str,
    depends_on: &str,
    members: &[super::readiness::MemberReadiness],
) -> Result<Option<InitiativeStartBasis>, ErrorInput> {
    let depends_on: Vec<ChangeId> = serde_json::from_str(&depends_on)?;
    let mut predecessors = Vec::with_capacity(depends_on.len());
    for id in depends_on {
        if !members
            .iter()
            .any(|member| member.change_id == id && member.stage == Some(Stage::Done))
        {
            return Ok(None);
        }
        let progress: AcceptProgress = serde_json::from_value(read::imported_record_from(
            db,
            "accept_progress",
            id.as_str(),
            "authority_command_receipts",
        )?)?;
        let integrated = progress
            .step(AcceptStep::FastForwardDestination)
            .filter(|step| step.state == AcceptStepState::Completed)
            .and_then(|step| step.result.clone())
            .ok_or_else(|| {
                ErrorInput::message(format!(
                    "Done predecessor {} has no completed target commit",
                    id.as_str()
                ))
            })?;
        predecessors.push((id, integrated));
    }
    Ok(Some(InitiativeStartBasis {
        initiative_id: initiative_id.to_owned(),
        predecessors,
    }))
}
