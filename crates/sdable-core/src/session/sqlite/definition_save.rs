use super::read_scope::Records;
use super::*;

pub(super) fn load(
    db: &Connection,
    scope: &SessionReadScope,
    store: &mut SessionStore,
    owner_scoped: bool,
) -> Result<(), SessionError> {
    if !owner_scoped
        && !db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='definition_save_commands')",
                [],
                |r| r.get::<_, bool>(0),
            )
            .map_err(persistence)?
    {
        return Ok(());
    }
    let mut query = db
        .prepare(&scope.query(
            "SELECT turn_id,material_commit FROM definition_preparations",
            Records::DefinitionPreparations,
        ))
        .map_err(persistence)?;
    for row in query
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(persistence)?
    {
        let (turn, commit) = row.map_err(persistence)?;
        let turn = TurnId::from(turn);
        store.definition_preparations.insert(
            turn.clone(),
            DefinitionPreparation {
                turn_id: turn,
                request_id: None,
                source_ref: None,
                material_commit: commit,
                revision_basis: None,
            },
        );
    }
    let mut query = db
        .prepare(&scope.query(
            "SELECT event_id,material_commit FROM definition_proposal_materials",
            Records::Definitions,
        ))
        .map_err(persistence)?;
    for row in query
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(persistence)?
    {
        let (event, commit) = row.map_err(persistence)?;
        if let Some(proposal) = store.definition_proposals.get_mut(&event) {
            proposal.material_commit = Some(commit);
        }
    }
    let mut query = db
        .prepare(&scope.query(
            "SELECT command_json FROM definition_save_commands",
            Records::Definitions,
        ))
        .map_err(persistence)?;
    for row in query
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(persistence)?
    {
        let command: DefinitionSaveCommand = decode(row.map_err(persistence)?)?;
        store
            .definition_save_commands
            .insert(command.command_id.clone(), command);
    }
    let present = owner_scoped
        || db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='definition_review_facts')",
                [],
                |r| r.get::<_, bool>(0),
            )
            .map_err(persistence)?;
    if present {
        let mut query = db
            .prepare(&scope.query(
                "SELECT id,definition_draft_basis FROM turns",
                Records::Turns,
            ))
            .map_err(persistence)?;
        for row in query
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
            })
            .map_err(persistence)?
        {
            let (id, basis) = row.map_err(persistence)?;
            if let Some(turn) = store.turns.get_mut(&TurnId::from(id)) {
                turn.definition_draft_basis = basis.map(decode).transpose()?;
            }
        }
        let mut query = db
            .prepare(&scope.query(
                "SELECT fact_json FROM definition_review_facts",
                Records::Definitions,
            ))
            .map_err(persistence)?;
        for row in query
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(persistence)?
        {
            let raw = row.map_err(persistence)?;
            let fact: DefinitionReviewFact = decode(raw)?;
            store
                .definition_review_facts
                .insert(fact.event_id.clone(), fact);
        }
    }
    Ok(())
}

pub(super) fn persist(
    tx: &rusqlite::Connection,
    previous: &SessionStore,
    next: &SessionStore,
) -> Result<(), SessionError> {
    for (id, turn) in &next.turns {
        if previous
            .turns
            .get(id)
            .and_then(|turn| turn.definition_draft_basis.as_ref())
            == turn.definition_draft_basis.as_ref()
        {
            continue;
        }
        if previous
            .turns
            .get(id)
            .is_some_and(|turn| turn.definition_draft_basis.is_some())
        {
            return Err(persistence("Turn draft basis is immutable"));
        }
        if let Some(basis) = &turn.definition_draft_basis {
            tx.execute(
                "UPDATE turns SET definition_draft_basis=?1 WHERE id=?2",
                params![encode(basis)?, id.as_str()],
            )
            .map_err(persistence)?;
        }
    }
    persist_material_preparations(tx, previous, next)?;
    for (event, proposal) in &next.definition_proposals {
        let Some(commit) = &proposal.material_commit else {
            continue;
        };
        if previous
            .definition_proposals
            .get(event)
            .and_then(|p| p.material_commit.as_ref())
            == Some(commit)
        {
            continue;
        }
        tx.execute(
            "INSERT INTO definition_proposal_materials VALUES (?1,?2,?3)",
            params![event, proposal.session_id.as_str(), commit],
        )
        .map_err(persistence)?;
    }
    for (id, command) in &next.definition_save_commands {
        if previous.definition_save_commands.get(id) == Some(command) {
            continue;
        }
        if previous.definition_save_commands.contains_key(id) {
            tx.execute("UPDATE definition_save_commands SET command_json=?1 WHERE command_id=?2 AND session_id=?3",params![encode(command)?,id,command.session_id.as_str()]).map_err(persistence)?;
        } else {
            tx.execute(
                "INSERT INTO definition_save_commands VALUES (?1,?2,?3)",
                params![id, command.session_id.as_str(), encode(command)?],
            )
            .map_err(persistence)?;
        }
    }
    for (id, fact) in &next.definition_review_facts {
        if previous.definition_review_facts.get(id) == Some(fact) {
            continue;
        }
        if let Some(prior) = previous.definition_review_facts.get(id) {
            let mut expected = prior.clone();
            expected.candidate_outcome = fact.candidate_outcome.clone();
            expected.source_anchor = fact.source_anchor.clone();
            expected.candidate_feedback_delivered = fact.candidate_feedback_delivered;
            let settlement = prior.candidate_outcome == Some(DefinitionCandidateOutcome::Pending)
                && !matches!(
                    fact.candidate_outcome,
                    None | Some(DefinitionCandidateOutcome::Pending)
                )
                && !prior.candidate_feedback_delivered
                && !fact.candidate_feedback_delivered;
            let delivery = prior.candidate_outcome == fact.candidate_outcome
                && matches!(
                    prior.candidate_outcome,
                    Some(DefinitionCandidateOutcome::Rejected { .. })
                )
                && !prior.candidate_feedback_delivered
                && fact.candidate_feedback_delivered;
            let source_binding = prior.source_anchor.is_none() && fact.source_anchor.is_some();
            let source_allowed = prior.source_anchor == fact.source_anchor || source_binding;
            let source_only = source_binding
                && prior.candidate_outcome == fact.candidate_outcome
                && prior.candidate_feedback_delivered == fact.candidate_feedback_delivered;
            if expected != *fact || !source_allowed || !(settlement || delivery || source_only) {
                return Err(persistence(
                    "Only candidate settlement, rejected feedback delivery or an exact first source binding may change",
                ));
            }
            let raw: String = tx.query_row(
                "SELECT fact_json FROM definition_review_facts WHERE event_id=?1 AND session_id=?2",
                params![id, fact.session_id.as_str()], |row| row.get(0),
            ).map_err(persistence)?;
            let observed = decode::<DefinitionReviewFact>(raw.clone())?;
            if observed != *prior {
                return Err(persistence("Candidate result changed before settlement"));
            }
            let changed = tx.execute(
                "UPDATE definition_review_facts SET fact_json=?1 WHERE event_id=?2 AND session_id=?3 AND fact_json=?4",
                params![encode(fact)?, id, fact.session_id.as_str(), raw],
            ).map_err(persistence)?;
            if changed != 1 {
                return Err(persistence(
                    "Candidate settlement lost its original admission",
                ));
            }
            continue;
        }
        tx.execute(
            "INSERT INTO definition_review_facts VALUES (?1,?2,?3)",
            params![id, fact.session_id.as_str(), encode(fact)?],
        )
        .map_err(persistence)?;
    }
    Ok(())
}

pub(super) fn persist_material_preparations(
    tx: &rusqlite::Connection,
    previous: &SessionStore,
    next: &SessionStore,
) -> Result<(), SessionError> {
    for (turn, preparation) in &next.definition_preparations {
        if previous.definition_preparations.get(turn) == Some(preparation) {
            continue;
        }
        let owner = next
            .turns
            .get(turn)
            .ok_or_else(|| SessionError::TurnNotFound(turn.clone()))?;
        if previous.definition_preparations.contains_key(turn) {
            tx.execute("UPDATE definition_preparations SET material_commit=?1 WHERE turn_id=?2 AND session_id=?3",
                params![preparation.material_commit, turn.as_str(), owner.session_id.as_str()]).map_err(persistence)?;
        } else {
            tx.execute(
                "INSERT INTO definition_preparations(turn_id,session_id,material_commit) VALUES (?1,?2,?3)",
                params![turn.as_str(), owner.session_id.as_str(), preparation.material_commit],
            ).map_err(persistence)?;
        }
    }
    Ok(())
}

pub(super) fn load_revision_preparation_bindings(
    db: &Connection,
    scope: &SessionReadScope,
    store: &mut SessionStore,
) -> Result<(), SessionError> {
    read_preparation_bindings(
        db,
        scope,
        store,
        "SELECT turn_id,material_commit,preparation_json FROM (
            SELECT turn_id,session_id,material_commit,preparation_json
            FROM definition_preparations
            WHERE json_type(preparation_json,'$.revisionBasis')='object'
        )",
    )
}

fn read_preparation_bindings(
    db: &Connection,
    scope: &SessionReadScope,
    store: &mut SessionStore,
    select: &str,
) -> Result<(), SessionError> {
    let mut query = db
        .prepare(&scope.query(select, Records::DefinitionPreparations))
        .map_err(persistence)?;
    for row in query
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(persistence)?
    {
        let (turn, commit, raw) = row.map_err(persistence)?;
        let preparation: DefinitionPreparation = decode(raw)?;
        if preparation.turn_id.as_str() != turn || preparation.material_commit != commit {
            return Err(persistence(
                "Definition preparation row identity differs from its binding",
            ));
        }
        store
            .definition_preparations
            .insert(turn.into(), preparation);
    }
    Ok(())
}

pub(super) fn validate_preparation_bindings(
    tx: &rusqlite::Connection,
    previous: &SessionStore,
) -> Result<(), SessionError> {
    for (turn, preparation) in &previous.definition_preparations {
        let stored: String = tx
            .query_row(
                "SELECT preparation_json FROM definition_preparations WHERE turn_id=?1",
                [turn.as_str()],
                |row| row.get(0),
            )
            .map_err(persistence)?;
        if decode::<DefinitionPreparation>(stored)? != *preparation {
            return Err(persistence(
                "Definition preparation changed before the transaction; prepare again",
            ));
        }
    }
    Ok(())
}

pub(super) fn persist_preparation_bindings(
    tx: &rusqlite::Connection,
    previous: &SessionStore,
    next: &SessionStore,
) -> Result<(), SessionError> {
    for (turn, preparation) in &next.definition_preparations {
        if previous.definition_preparations.get(turn) != Some(preparation) {
            let count = tx.execute("UPDATE definition_preparations SET preparation_json=?1 WHERE turn_id=?2 AND material_commit=?3",
                params![encode(preparation)?, turn.as_str(), preparation.material_commit]).map_err(persistence)?;
            if count != 1 {
                return Err(persistence(
                    "Definition preparation was not persisted with its exact material",
                ));
            }
        }
    }
    Ok(())
}
