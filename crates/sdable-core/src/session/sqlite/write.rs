use super::*;
use rusqlite::{Connection, OptionalExtension, ToSql};

fn insert_session(
    transaction: &Connection,
    session: &AgentSession,
    legacy_row_owner: bool,
) -> Result<(), SessionError> {
    let (subject_kind, subject_key) = subject_columns(&session.subject);
    let (owner_column, owner_value, owner_update) = if legacy_row_owner {
        (",project_id", ",?24", "project_id=excluded.project_id,")
    } else {
        ("", "", "")
    };
    let owner = session.project_id.as_str();
    transaction
        .execute(
            &format!("INSERT INTO sessions (
               id,session_space,subject_kind,subject_key,created_stage,attempt_id,adapter,title,
               input_model,input_reasoning_effort,input_service_tier,status,revision,last_error,
               provider_session_id,provider_workspace,last_read_sequence,intent_trigger,
               parent_session_id,delegated_from_turn_id,delegated_task,delegated_order,delegated_workspace{owner_column}
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23{owner_value})
             ON CONFLICT(id) DO UPDATE SET
               {owner_update}session_space=excluded.session_space,
               subject_kind=excluded.subject_kind,subject_key=excluded.subject_key,
               created_stage=excluded.created_stage,attempt_id=excluded.attempt_id,
               adapter=excluded.adapter,title=excluded.title,input_model=excluded.input_model,
               input_reasoning_effort=excluded.input_reasoning_effort,
               input_service_tier=excluded.input_service_tier,status=excluded.status,
               revision=excluded.revision,last_error=excluded.last_error,
               provider_session_id=excluded.provider_session_id,
               provider_workspace=excluded.provider_workspace,
               last_read_sequence=excluded.last_read_sequence,intent_trigger=excluded.intent_trigger,
               parent_session_id=excluded.parent_session_id,
               delegated_from_turn_id=excluded.delegated_from_turn_id,
               delegated_task=excluded.delegated_task,
               delegated_order=excluded.delegated_order,
               delegated_workspace=excluded.delegated_workspace"),
            rusqlite::params_from_iter(params![
                session.id.as_str(),
                session.session_space.as_ref().map(encode).transpose()?,
                subject_kind,
                subject_key,
                session.created_stage.as_ref().map(encode).transpose()?,
                session.attempt_id.as_ref().map(|id| id.as_str()),
                session.adapter,
                session.title,
                session.model,
                session.reasoning_effort,
                session.service_tier,
                encode(&session.status)?,
                sql_integer(session.revision)?,
                session.last_error,
                session.provider_session_id,
                session.provider_workspace,
                optional_sql_integer(session.last_read_sequence)?,
                session.trigger.as_ref().map(encode).transpose()?,
                session.parent_session_id.as_ref().map(SessionId::as_str),
                session.delegated_from_turn_id.as_ref().map(TurnId::as_str),
                session.delegated_task,
                optional_sql_integer(session.delegated_order)?,
                session.delegated_workspace,
            ].iter().copied().chain(legacy_row_owner.then_some(&owner as &dyn ToSql))),
        )
        .map_err(persistence)?;
    transaction
        .execute(
            "DELETE FROM session_context_changes WHERE session_id=?1",
            [session.id.as_str()],
        )
        .map_err(persistence)?;
    for (ordinal, change_id) in session.context_change_ids.iter().enumerate() {
        transaction
            .execute(
                "INSERT INTO session_context_changes VALUES (?1,?2,?3)",
                params![session.id.as_str(), ordinal as i64, change_id.as_str()],
            )
            .map_err(persistence)?;
    }
    Ok(())
}

fn insert_turn(transaction: &Connection, turn: &AgentTurn) -> Result<(), SessionError> {
    let query = "INSERT INTO turns (id,session_id,input_model,input_reasoning_effort,input_service_tier,permission_mode,input_fingerprint,action_execution_id,event_id,status,phase,outcome,provider_turn_id,started_at_ms,finished_at_ms,error,revision,confirmed_definition_event_id,definition_confirmation_basis,intent_snapshot,native_provider_session_id,provider_turns_json,provider_duration_ms) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23)
             ON CONFLICT(id) DO UPDATE SET
               session_id=excluded.session_id,input_model=excluded.input_model,
               input_reasoning_effort=excluded.input_reasoning_effort,
               input_service_tier=excluded.input_service_tier,
               permission_mode=excluded.permission_mode,
               input_fingerprint=excluded.input_fingerprint,
               confirmed_definition_event_id=excluded.confirmed_definition_event_id,
               definition_confirmation_basis=excluded.definition_confirmation_basis,
               intent_snapshot=excluded.intent_snapshot,
               native_provider_session_id=excluded.native_provider_session_id,provider_turns_json=excluded.provider_turns_json,
               action_execution_id=excluded.action_execution_id,event_id=excluded.event_id,
               status=excluded.status,phase=excluded.phase,outcome=excluded.outcome,
               provider_turn_id=excluded.provider_turn_id,started_at_ms=excluded.started_at_ms,
               finished_at_ms=excluded.finished_at_ms,error=excluded.error,
               provider_duration_ms=excluded.provider_duration_ms,revision=excluded.revision";
    let values = params![
        turn.id.as_str(),
        turn.session_id.as_str(),
        turn.model,
        turn.reasoning_effort,
        turn.service_tier,
        turn.permission_mode,
        turn.input_fingerprint,
        turn.action_execution_id,
        turn.event_id,
        encode(&turn.status)?,
        encode(&turn.phase)?,
        turn.outcome.as_ref().map(encode).transpose()?,
        turn.provider_turn_id,
        sql_integer(turn.started_at_ms)?,
        optional_sql_integer(turn.finished_at_ms)?,
        turn.error,
        sql_integer(turn.revision)?,
        turn.confirmed_definition_event_id,
        turn.definition_confirmation_basis
            .as_ref()
            .map(encode)
            .transpose()?,
        turn.intent_snapshot.as_ref().map(encode).transpose()?,
        turn.provider_session_id,
        encode(&turn.provider_turns)?,
        optional_sql_integer(turn.provider_duration_ms)?,
    ];
    transaction.execute(query, values).map_err(persistence)?;
    Ok(())
}

fn receipt<'a>(store: &'a SessionStore, id: &str) -> Option<(&'a str, &'a SessionCommandOutcome)> {
    Some((
        store.command_payloads.get(id)?.as_str(),
        store.command_outcomes.get(id)?,
    ))
}

fn persist_governance_facts(
    tx: &Connection,
    previous: &SessionStore,
    next: &SessionStore,
) -> Result<(), SessionError> {
    for anchors in next.anchors.values() {
        for anchor in anchors {
            if previous
                .anchor(&anchor.session_id, &anchor.event_id)
                .as_ref()
                == Some(anchor)
            {
                continue;
            }
            tx.execute(
                "INSERT INTO session_anchors VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
                ON CONFLICT(event_id) DO UPDATE SET active=excluded.active,source=excluded.source",
                params![
                    anchor.event_id,
                    anchor.session_id.as_str(),
                    sql_integer(anchor.sequence)?,
                    anchor.turn_id.as_ref().map(TurnId::as_str),
                    encode(&anchor.kind)?,
                    anchor.source.as_ref().map(encode).transpose()?,
                    anchor.provider_turn_id,
                    anchor.interrupted,
                    anchor.replaces_event_id,
                    anchor.active
                ],
            )
            .map_err(persistence)?;
        }
    }
    for (id, item) in &next.interactions {
        if previous.interactions.get(id) != Some(item) {
            let record = encode(item)?;
            tx.execute("INSERT INTO session_interactions VALUES (?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET record_json=excluded.record_json", params![id,item.source_session_id.as_ref().map(SessionId::as_str),item.change_id.as_ref().map(ChangeId::as_str),record]).map_err(persistence)?;
        }
    }
    for id in previous.interactions.keys() {
        if !next.interactions.contains_key(id) {
            tx.execute("DELETE FROM session_interactions WHERE id=?1", [id])
                .map_err(persistence)?;
        }
    }
    for (id, response) in &next.interaction_responses {
        if previous.interaction_responses.get(id) == Some(response) {
            continue;
        }
        tx.execute(
            "INSERT INTO interaction_responses VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(request_id) DO UPDATE SET display_after_event_id=excluded.display_after_event_id,display_after_part_id=excluded.display_after_part_id",
            params![
                id,
                response.session_id.as_str(),
                response.turn_id.as_ref().map(TurnId::as_str),
                response.event_id,
                sql_integer(response.sequence)?,
                response.kind,
                encode(&response.value)?,
                response.assistant_event_id,
                response.after_part_id
            ],
        )
        .map_err(persistence)?;
    }
    for (id, fact) in &next.delegated_facts {
        if previous.delegated_facts.get(id) == Some(fact) {
            continue;
        }
        tx.execute(
            "INSERT INTO delegated_facts VALUES (?1,?2,?3,?4,?5,?6)
            ON CONFLICT(id) DO UPDATE SET kind_json=excluded.kind_json",
            params![
                id,
                fact.source_session_id.as_str(),
                fact.source_turn_id.as_str(),
                fact.target_session_id.as_str(),
                sql_integer(fact.sequence)?,
                encode(&fact.kind)?
            ],
        )
        .map_err(persistence)?;
    }
    for (id, delivery) in &next.pending_parent_deliveries {
        if previous.pending_parent_deliveries.get(id) == Some(delivery) {
            continue;
        }
        tx.execute(
            "INSERT INTO pending_parent_deliveries VALUES (?1,?2,?3,?4,?5)
            ON CONFLICT(continuation_turn_id) DO UPDATE SET content=excluded.content,
            claimed_by_turn_id=excluded.claimed_by_turn_id,state=excluded.state",
            params![
                id.as_str(),
                delivery.result_fact_id,
                delivery.content,
                delivery.claimed_by_turn_id.as_ref().map(TurnId::as_str),
                encode(&delivery.state)?
            ],
        )
        .map_err(persistence)?;
    }
    for (id, message) in &next.pending_delegated_messages {
        if previous.pending_delegated_messages.get(id) == Some(message) {
            continue;
        }
        tx.execute(
            "INSERT INTO pending_delegated_messages VALUES (?1,?2,?3)
            ON CONFLICT(fact_id) DO UPDATE SET content=excluded.content,
            claimed_by_turn_id=excluded.claimed_by_turn_id",
            params![
                id,
                message.content,
                message.claimed_by_turn_id.as_ref().map(TurnId::as_str)
            ],
        )
        .map_err(persistence)?;
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn persist_bootstrap(
    transaction: &Connection,
    store: &SessionStore,
) -> Result<(), SessionError> {
    transaction
        .execute_batch(
            "DELETE FROM command_receipts;
             DELETE FROM interaction_responses;
             DELETE FROM session_interactions;
             DELETE FROM definition_proposals;
             DELETE FROM pending_parent_deliveries;
             DELETE FROM pending_delegated_messages;
             DELETE FROM delegated_facts;
             DELETE FROM session_anchors;
             DELETE FROM turns;
             DELETE FROM pending_delegated_followups;
             DELETE FROM session_context_changes;
             DELETE FROM sessions;",
        )
        .map_err(persistence)?;
    persist_delta(transaction, &SessionStore::default(), store)
}

#[cfg(test)]
pub(super) fn persist_delta(
    transaction: &Connection,
    previous: &SessionStore,
    next: &SessionStore,
) -> Result<(), SessionError> {
    persist_delta_with_receipts(transaction, previous, next, "command_receipts", true)
}

pub(super) fn validate_project_working_set(
    transaction: &Connection,
    previous: &SessionStore,
    next: &SessionStore,
) -> Result<(), SessionError> {
    for id in next.sessions.keys() {
        if !previous.sessions.contains_key(id)
            && transaction
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sessions WHERE id=?1)",
                    [id.as_str()],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(persistence)?
        {
            return Err(SessionError::Persistence(format!(
                "Session working set did not load existing identity: {}",
                id.as_str()
            )));
        }
    }
    for id in next.interactions.keys() {
        if !previous.interactions.contains_key(id)
            && transaction
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM session_interactions WHERE id=?1)",
                    [id],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(persistence)?
        {
            return Err(persistence(
                "Session working set did not load existing interaction identity",
            ));
        }
    }
    for id in next.turns.keys() {
        if !previous.turns.contains_key(id)
            && transaction
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM turns WHERE id=?1)",
                    [id.as_str()],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(persistence)?
        {
            return Err(SessionError::TurnAlreadyExists(id.clone()));
        }
    }
    for id in next.command_payloads.keys() {
        if receipt(previous, id).is_none() {
            let existing: Option<String> = transaction
                .query_row(
                    "SELECT payload_hash FROM session_command_receipts WHERE id=?1",
                    [id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(persistence)?;
            if existing.is_some() {
                return Err(SessionError::CommandPayloadMismatch(id.clone()));
            }
        }
    }
    Ok(())
}

pub(super) fn persist_delta_with_receipts(
    transaction: &Connection,
    previous: &SessionStore,
    next: &SessionStore,
    receipt_table: &str,
    legacy_row_owner: bool,
) -> Result<(), SessionError> {
    super::definition_save::validate_preparation_bindings(transaction, previous)?;
    persist_session_rows(transaction, previous, next, receipt_table, legacy_row_owner)?;
    persist_historical_definitions(transaction, previous, next)?;
    super::definition_save::persist_preparation_bindings(transaction, previous, next)
}

pub(super) fn persist_current_project_delta(
    transaction: &Connection,
    previous: &SessionStore,
    next: &SessionStore,
) -> Result<(), SessionError> {
    super::definition_save::validate_preparation_bindings(transaction, previous)?;
    persist_session_rows(
        transaction,
        previous,
        next,
        "session_command_receipts",
        false,
    )?;
    super::definition_save::persist_material_preparations(transaction, previous, next)?;
    super::definition_save::persist_preparation_bindings(transaction, previous, next)
}

fn persist_historical_definitions(
    tx: &Connection,
    previous: &SessionStore,
    next: &SessionStore,
) -> Result<(), SessionError> {
    for (id, proposal) in &next.definition_proposals {
        if previous.definition_proposals.get(id) == Some(proposal) {
            continue;
        }
        tx.execute(
            "INSERT INTO definition_proposals VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                id,
                proposal.session_id.as_str(),
                proposal.origin_turn_id.as_ref().map(TurnId::as_str),
                sql_integer(proposal.sequence)?,
                encode(&proposal.review)?,
                proposal.fingerprint
            ],
        )
        .map_err(persistence)?;
    }
    super::definition_save::persist(tx, previous, next)
}

fn persist_session_rows(
    transaction: &Connection,
    previous: &SessionStore,
    next: &SessionStore,
    receipt_table: &str,
    legacy_row_owner: bool,
) -> Result<(), SessionError> {
    for id in previous.sessions.keys() {
        if !next.sessions.contains_key(id) {
            transaction
                .execute("DELETE FROM sessions WHERE id=?1", [id.as_str()])
                .map_err(persistence)?;
        }
    }
    for session in next
        .sessions
        .values()
        .filter(|session| session.parent_session_id.is_none())
        .chain(
            next.sessions
                .values()
                .filter(|session| session.parent_session_id.is_some()),
        )
    {
        if previous.sessions.get(&session.id) != Some(session) {
            insert_session(transaction, session, legacy_row_owner)?;
        }
    }

    for (id, queue) in &next.message_queues {
        if previous.message_queues.get(id) != Some(queue) {
            transaction.execute("INSERT INTO session_message_queues VALUES (?1,?2) ON CONFLICT(session_id) DO UPDATE SET queue_json=excluded.queue_json", params![id.as_str(), serde_json::to_string(queue).map_err(persistence)?]).map_err(persistence)?;
        }
    }
    for id in previous.message_queues.keys() {
        if !next.message_queues.contains_key(id) {
            transaction
                .execute(
                    "DELETE FROM session_message_queues WHERE session_id=?1",
                    [id.as_str()],
                )
                .map_err(persistence)?;
        }
    }
    for id in previous.turns.keys() {
        if !next.turns.contains_key(id) {
            transaction
                .execute("DELETE FROM turns WHERE id=?1", [id.as_str()])
                .map_err(persistence)?;
        }
    }
    for (id, turn) in &next.turns {
        if previous.turns.get(id) != Some(turn) {
            insert_turn(transaction, turn)?;
        }
    }
    for id in previous.pending_delegated_followups.keys() {
        if !next.pending_delegated_followups.contains_key(id) {
            transaction
                .execute(
                    "DELETE FROM pending_delegated_followups WHERE session_id=?1",
                    [id.as_str()],
                )
                .map_err(persistence)?;
        }
    }
    for (id, turn_id) in &next.pending_delegated_followups {
        if previous.pending_delegated_followups.get(id) != Some(turn_id) {
            transaction.execute(
                "INSERT INTO pending_delegated_followups VALUES (?1,?2) ON CONFLICT(session_id) DO UPDATE SET turn_id=excluded.turn_id",
                params![id.as_str(), turn_id.as_str()],
            ).map_err(persistence)?;
        }
    }

    for id in previous.pending_action_receipts.keys() {
        if !next.pending_action_receipts.contains_key(id) {
            transaction
                .execute(
                    "DELETE FROM pending_action_receipts WHERE turn_id=?1",
                    [id.as_str()],
                )
                .map_err(persistence)?;
        }
    }
    for (id, action_id) in &next.pending_action_receipts {
        if previous.pending_action_receipts.get(id) != Some(action_id) {
            transaction.execute("INSERT INTO pending_action_receipts VALUES (?1,?2) ON CONFLICT(turn_id) DO UPDATE SET action_execution_id=excluded.action_execution_id", params![id.as_str(), action_id]).map_err(persistence)?;
        }
    }

    super::plan_sources::persist(transaction, previous, next)?;
    super::initiative_sources::persist(transaction, previous, next)?;
    super::part_categories::persist(transaction, previous, next, receipt_table)?;
    persist_governance_facts(transaction, previous, next)?;

    for id in previous.command_payloads.keys() {
        if receipt(next, id).is_none() {
            transaction
                .execute(&format!("DELETE FROM {receipt_table} WHERE id=?1"), [id])
                .map_err(persistence)?;
        }
    }
    for id in next.command_payloads.keys() {
        let current = receipt(next, id).ok_or_else(|| {
            SessionError::Persistence(format!("command receipt {id} has no outcome"))
        })?;
        if receipt(previous, id) != Some(current) {
            transaction
                .execute(
                    &format!(
                        "INSERT INTO {receipt_table} VALUES (?1,?2,?3)
                     ON CONFLICT(id) DO UPDATE SET payload_hash=excluded.payload_hash,
                       outcome_json=excluded.outcome_json"
                    ),
                    params![id, current.0, encode(current.1)?],
                )
                .map_err(persistence)?;
        }
    }
    if next
        .command_outcomes
        .keys()
        .any(|id| !next.command_payloads.contains_key(id))
    {
        return Err(SessionError::Persistence(
            "Conversation Store contains a command outcome without a payload".to_string(),
        ));
    }
    Ok(())
}
