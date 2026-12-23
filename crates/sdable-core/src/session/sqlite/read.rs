use super::read_scope::Records;
use super::*;

#[cfg(test)]
pub(super) fn load_snapshot(connection: &Connection) -> Result<SessionStore, SessionError> {
    load_snapshot_body(
        connection,
        "command_receipts",
        true,
        true,
        &SessionReadScope::Project,
        false,
        None,
    )
}

pub(super) fn load_scoped(
    connection: &Connection,
    scope: &SessionReadScope,
    project: &ProjectId,
) -> Result<SessionStore, SessionError> {
    let mut store = load_snapshot_body(
        connection,
        "session_command_receipts",
        true,
        !matches!(
            scope,
            SessionReadScope::SpaceNavigation(_)
                | SessionReadScope::Identity(_)
                | SessionReadScope::RailChangeFamilies(..)
                | SessionReadScope::Queue(_)
                | SessionReadScope::LatestTurn(_)
        ),
        scope,
        true,
        Some(project),
    )?;
    if scope.is_summary() || matches!(scope, SessionReadScope::Family(_)) {
        super::navigation_summary::load(
            connection,
            &mut store,
            matches!(scope, SessionReadScope::RailChangeFamilies(..)),
        )?;
    }
    if !scope.is_summary()
        && !matches!(
            scope,
            SessionReadScope::Queue(_)
                | SessionReadScope::LatestTurn(_)
                | SessionReadScope::Identity(_)
        )
    {
        super::definition_save::load_revision_preparation_bindings(connection, scope, &mut store)?;
    }
    Ok(store)
}

pub(super) fn session_columns(project_owner: Option<&ProjectId>) -> String {
    let owner_column = if project_owner.is_some() {
        "NULL"
    } else {
        "project_id"
    };
    format!(
        "id,{owner_column},session_space,subject_kind,subject_key,created_stage,attempt_id,adapter,title,input_model,input_reasoning_effort,input_service_tier,status,revision,last_error,provider_session_id,provider_workspace,last_read_sequence,intent_trigger,parent_session_id,delegated_from_turn_id,delegated_task,delegated_order,delegated_workspace"
    )
}

pub(super) fn session_from_row(
    row: &rusqlite::Row<'_>,
    project_owner: Option<&ProjectId>,
) -> Result<AgentSession, SessionError> {
    let id = SessionId::from(row.get::<_, String>(0).map_err(persistence)?);
    let session_space = row
        .get::<_, Option<String>>(2)
        .map_err(persistence)?
        .map(decode)
        .transpose()?;
    let subject = subject_from_columns(
        row.get(3).map_err(persistence)?,
        row.get(4).map_err(persistence)?,
    )?;
    Ok(AgentSession {
        parent_session_id: row
            .get::<_, Option<String>>(19)
            .map_err(persistence)?
            .map(SessionId::from),
        delegated_from_turn_id: row
            .get::<_, Option<String>>(20)
            .map_err(persistence)?
            .map(TurnId::from),
        delegated_task: row.get(21).map_err(persistence)?,
        delegated_order: optional_stored_integer(row.get(22).map_err(persistence)?)?,
        delegated_workspace: row.get(23).map_err(persistence)?,
        trigger: row
            .get::<_, Option<String>>(18)
            .map_err(persistence)?
            .map(decode)
            .transpose()?,
        id,
        project_id: match project_owner {
            Some(project) => project.clone(),
            None => ProjectId::from(row.get::<_, String>(1).map_err(persistence)?),
        },
        session_space,
        subject,
        context_change_ids: Vec::new(),
        created_stage: row
            .get::<_, Option<String>>(5)
            .map_err(persistence)?
            .map(decode)
            .transpose()?,
        attempt_id: row
            .get::<_, Option<String>>(6)
            .map_err(persistence)?
            .map(AttemptId::from),
        adapter: row.get(7).map_err(persistence)?,
        title: row.get(8).map_err(persistence)?,
        model: row.get(9).map_err(persistence)?,
        reasoning_effort: row.get(10).map_err(persistence)?,
        service_tier: row.get(11).map_err(persistence)?,
        status: decode(row.get(12).map_err(persistence)?)?,
        revision: stored_integer(row.get(13).map_err(persistence)?)?,
        last_error: row.get(14).map_err(persistence)?,
        provider_session_id: row.get(15).map_err(persistence)?,
        provider_workspace: row.get(16).map_err(persistence)?,
        last_read_sequence: optional_stored_integer(row.get(17).map_err(persistence)?)?,
    })
}

fn load_snapshot_body(
    connection: &Connection,
    receipt_table: &str,
    governance: bool,
    current_interactions: bool,
    scope: &SessionReadScope,
    current_project: bool,
    project_owner: Option<&ProjectId>,
) -> Result<SessionStore, SessionError> {
    let mut store = SessionStore::default();
    if current_interactions {
        let source = if current_project {
            "SELECT record_json FROM session_interactions"
        } else {
            "SELECT record_json FROM (SELECT id,session_id,change_id,record_json FROM session_interactions
                WHERE json_extract(record_json,'$.kind') IS NOT 'humanBlocker')"
        };
        let mut statement = connection
            .prepare(&scope.query(source, Records::Interactions))
            .map_err(persistence)?;
        let records = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(persistence)?;
        for raw in records {
            let raw = raw.map_err(persistence)?;
            let item: SessionInteraction = decode(raw)?;
            store.interactions.insert(item.interaction_id.clone(), item);
        }
    }
    let columns = session_columns(project_owner);
    let mut statement = connection
        .prepare(&scope.query(
            &format!("SELECT {columns} FROM sessions ORDER BY id"),
            Records::Sessions,
        ))
        .map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let session = session_from_row(row, project_owner)?;
        store.sessions.insert(session.id.clone(), session);
    }
    if let SessionReadScope::Queue(session) = scope {
        load_turns(connection, &mut store, scope)?;
        load_message_queues(connection, &mut store, scope)?;
        if let Some(queue) = store.message_queues.get(session)
            && !queue.messages.is_empty()
        {
            let ids: Vec<_> = queue
                .messages
                .iter()
                .map(|message| {
                    super::super::message_queue::queue_transcript_anchor_id(&message.turn_id)
                })
                .collect();
            let ids = serde_json::to_string(&ids).map_err(persistence)?;
            load_anchors(
                connection,
                &mut store,
                &format!(
                    "SELECT {ANCHOR_COLUMNS} FROM (SELECT DISTINCT value FROM json_each(?2)) keys
                     CROSS JOIN session_anchors WHERE event_id=keys.value AND session_id=?1
                     ORDER BY sequence",
                ),
                (session.as_str(), ids),
            )?;
        }
        return Ok(store);
    }
    if !matches!(scope, SessionReadScope::RailChangeFamilies(..)) {
        let mut statement = connection
            .prepare(&scope.query(
                "SELECT session_id,change_id FROM session_context_changes ORDER BY session_id,ordinal",
                Records::Context,
            ))
            .map_err(persistence)?;
        let mut rows = statement.query([]).map_err(persistence)?;
        while let Some(row) = rows.next().map_err(persistence)? {
            let session_id = SessionId::from(row.get::<_, String>(0).map_err(persistence)?);
            let session = store
                .sessions
                .get_mut(&session_id)
                .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
            session.context_change_ids.push(ChangeId::from(
                row.get::<_, String>(1).map_err(persistence)?,
            ));
        }
    }
    if scope.is_summary() || matches!(scope, SessionReadScope::Identity(_)) {
        return Ok(store);
    }
    load_turns(connection, &mut store, scope)?;
    if matches!(
        scope,
        SessionReadScope::Session(_) | SessionReadScope::Turn(_) | SessionReadScope::Project
    ) {
        super::plan_sources::load(connection, &mut store, scope, receipt_table)?;
        super::initiative_sources::load(connection, &mut store, scope, receipt_table)?;
    }
    super::part_categories::load(connection, &mut store, scope, receipt_table)?;
    if matches!(scope, SessionReadScope::LatestTurn(_)) {
        return Ok(store);
    }
    let mut statement = connection
        .prepare(&scope.query(
            "SELECT session_id,turn_id FROM pending_delegated_followups",
            Records::Followups,
        ))
        .map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        store.pending_delegated_followups.insert(
            SessionId::from(row.get::<_, String>(0).map_err(persistence)?),
            TurnId::from(row.get::<_, String>(1).map_err(persistence)?),
        );
    }
    let mut statement = connection
        .prepare(&scope.query(
            "SELECT turn_id,action_execution_id FROM pending_action_receipts",
            Records::ActionReceipts,
        ))
        .map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        store.pending_action_receipts.insert(
            TurnId::from(row.get::<_, String>(0).map_err(persistence)?),
            row.get(1).map_err(persistence)?,
        );
    }
    if governance {
        load_governance_facts(
            connection,
            &mut store,
            scope,
            project_owner.is_some(),
            current_project,
        )?;
    }
    let mut statement = connection
        .prepare(&scope.query(
            &format!("SELECT id,payload_hash,outcome_json FROM {receipt_table} ORDER BY id"),
            Records::Commands,
        ))
        .map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let id: String = row.get(0).map_err(persistence)?;
        store
            .command_payloads
            .insert(id.clone(), row.get(1).map_err(persistence)?);
        let raw: String = row.get(2).map_err(persistence)?;
        store.command_outcomes.insert(id, decode(raw)?);
    }
    load_message_queues(connection, &mut store, scope)?;
    Ok(store)
}

fn load_message_queues(
    connection: &Connection,
    store: &mut SessionStore,
    scope: &SessionReadScope,
) -> Result<(), SessionError> {
    let mut statement = connection
        .prepare(&scope.query(
            "SELECT session_id,queue_json FROM session_message_queues",
            Records::Queues,
        ))
        .map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        store.message_queues.insert(
            SessionId::from(row.get::<_, String>(0).map_err(persistence)?),
            decode(row.get(1).map_err(persistence)?)?,
        );
    }
    Ok(())
}

fn load_turns(
    connection: &Connection,
    store: &mut SessionStore,
    scope: &SessionReadScope,
) -> Result<(), SessionError> {
    let mut statement = connection.prepare(&scope.query("SELECT id,session_id,input_model,input_reasoning_effort,input_service_tier,permission_mode,input_fingerprint,action_execution_id,event_id,status,phase,outcome,provider_turn_id,started_at_ms,finished_at_ms,error,revision,confirmed_definition_event_id,definition_confirmation_basis,intent_snapshot,native_provider_session_id,provider_turns_json,provider_duration_ms FROM turns ORDER BY started_at_ms,id", Records::Turns)).map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let id = TurnId::from(row.get::<_, String>(0).map_err(persistence)?);
        let outcome = row
            .get::<_, Option<String>>(11)
            .map_err(persistence)?
            .map(decode)
            .transpose()?;
        store.turns.insert(
            id.clone(),
            AgentTurn {
                provider_duration_ms: optional_stored_integer(row.get(22).map_err(persistence)?)?,
                provider_session_id: row.get(20).map_err(persistence)?,
                provider_turns: decode(row.get(21).map_err(persistence)?)?,
                definition_draft_basis: None,
                intent_snapshot: row
                    .get::<_, Option<String>>(19)
                    .map_err(persistence)?
                    .map(decode)
                    .transpose()?,
                id,
                session_id: SessionId::from(row.get::<_, String>(1).map_err(persistence)?),
                model: row.get(2).map_err(persistence)?,
                reasoning_effort: row.get(3).map_err(persistence)?,
                service_tier: row.get(4).map_err(persistence)?,
                permission_mode: row.get(5).map_err(persistence)?,
                input_fingerprint: row.get(6).map_err(persistence)?,
                confirmed_definition_event_id: row.get(17).map_err(persistence)?,
                definition_confirmation_basis: row
                    .get::<_, Option<String>>(18)
                    .map_err(persistence)?
                    .map(decode)
                    .transpose()?,
                action_execution_id: row.get(7).map_err(persistence)?,
                event_id: row.get(8).map_err(persistence)?,
                status: decode(row.get(9).map_err(persistence)?)?,
                phase: decode(row.get(10).map_err(persistence)?)?,
                outcome,
                provider_turn_id: row.get(12).map_err(persistence)?,
                started_at_ms: stored_integer(row.get(13).map_err(persistence)?)?,
                finished_at_ms: optional_stored_integer(row.get(14).map_err(persistence)?)?,
                error: row.get(15).map_err(persistence)?,
                revision: stored_integer(row.get(16).map_err(persistence)?)?,
            },
        );
    }
    Ok(())
}

fn load_governance_facts(
    db: &Connection,
    store: &mut SessionStore,
    scope: &SessionReadScope,
    owner_scoped: bool,
    current_project: bool,
) -> Result<(), SessionError> {
    load_anchors(
        db,
        store,
        &scope.query(
            &format!("SELECT {ANCHOR_COLUMNS} FROM session_anchors ORDER BY session_id,sequence"),
            Records::Anchors,
        ),
        [],
    )?;
    if !current_project {
        let mut statement = db.prepare(&scope.query("SELECT event_id,session_id,origin_turn_id,sequence,review_json,fingerprint FROM definition_proposals", Records::Definitions)).map_err(persistence)?;
        let mut rows = statement.query([]).map_err(persistence)?;
        while let Some(row) = rows.next().map_err(persistence)? {
            let proposal = DefinitionProposal {
                event_id: row.get(0).map_err(persistence)?,
                session_id: SessionId::from(row.get::<_, String>(1).map_err(persistence)?),
                origin_turn_id: row
                    .get::<_, Option<String>>(2)
                    .map_err(persistence)?
                    .map(TurnId::from),
                sequence: stored_integer(row.get(3).map_err(persistence)?)?,
                review: decode(row.get(4).map_err(persistence)?)?,
                fingerprint: row.get(5).map_err(persistence)?,
                material_commit: None,
            };
            store
                .definition_proposals
                .insert(proposal.event_id.clone(), proposal);
        }
        super::definition_save::load(db, scope, store, owner_scoped)?;
    }
    let mut statement = db.prepare(&scope.query("SELECT request_id,session_id,turn_id,event_id,sequence,kind,response_json,display_after_event_id,display_after_part_id FROM interaction_responses", Records::InteractionResponses)).map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let fact = InteractionResponseFact {
            request_id: row.get(0).map_err(persistence)?,
            session_id: SessionId::from(row.get::<_, String>(1).map_err(persistence)?),
            turn_id: row
                .get::<_, Option<String>>(2)
                .map_err(persistence)?
                .map(TurnId::from),
            event_id: row.get(3).map_err(persistence)?,
            sequence: stored_integer(row.get(4).map_err(persistence)?)?,
            kind: row.get(5).map_err(persistence)?,
            value: decode(row.get(6).map_err(persistence)?)?,
            assistant_event_id: row.get(7).map_err(persistence)?,
            after_part_id: row.get(8).map_err(persistence)?,
        };
        store
            .interaction_responses
            .insert(fact.request_id.clone(), fact);
    }
    let mut statement = db.prepare(&scope.query("SELECT id,source_session_id,source_turn_id,target_session_id,sequence,kind_json FROM delegated_facts", Records::DelegatedFacts)).map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let fact = DelegatedFact {
            id: row.get(0).map_err(persistence)?,
            source_session_id: SessionId::from(row.get::<_, String>(1).map_err(persistence)?),
            source_turn_id: TurnId::from(row.get::<_, String>(2).map_err(persistence)?),
            target_session_id: SessionId::from(row.get::<_, String>(3).map_err(persistence)?),
            sequence: stored_integer(row.get(4).map_err(persistence)?)?,
            kind: decode(row.get(5).map_err(persistence)?)?,
        };
        store.delegated_facts.insert(fact.id.clone(), fact);
    }
    let mut statement = db.prepare(&scope.query("SELECT continuation_turn_id,result_fact_id,content,claimed_by_turn_id,state FROM pending_parent_deliveries", Records::ParentDeliveries)).map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let delivery = PendingParentDelivery {
            continuation_turn_id: TurnId::from(row.get::<_, String>(0).map_err(persistence)?),
            result_fact_id: row.get(1).map_err(persistence)?,
            content: row.get(2).map_err(persistence)?,
            claimed_by_turn_id: row
                .get::<_, Option<String>>(3)
                .map_err(persistence)?
                .map(TurnId::from),
            state: decode(row.get(4).map_err(persistence)?)?,
        };
        store
            .pending_parent_deliveries
            .insert(delivery.continuation_turn_id.clone(), delivery);
    }
    let mut statement = db
        .prepare(&scope.query(
            "SELECT fact_id,content,claimed_by_turn_id FROM pending_delegated_messages",
            Records::DelegatedMessages,
        ))
        .map_err(persistence)?;
    let mut rows = statement.query([]).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let message = PendingDelegatedMessage {
            fact_id: row.get(0).map_err(persistence)?,
            content: row.get(1).map_err(persistence)?,
            claimed_by_turn_id: row
                .get::<_, Option<String>>(2)
                .map_err(persistence)?
                .map(TurnId::from),
        };
        store
            .pending_delegated_messages
            .insert(message.fact_id.clone(), message);
    }
    Ok(())
}

const ANCHOR_COLUMNS: &str = "event_id,session_id,sequence,turn_id,kind,source,provider_turn_id,interrupted,replaces_event_id,active";

fn load_anchors(
    db: &Connection,
    store: &mut SessionStore,
    query: &str,
    params: impl rusqlite::Params,
) -> Result<(), SessionError> {
    let mut statement = db.prepare(query).map_err(persistence)?;
    let mut rows = statement.query(params).map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let session_id = SessionId::from(row.get::<_, String>(1).map_err(persistence)?);
        store
            .anchors
            .entry(session_id.clone())
            .or_default()
            .push(SessionAnchor {
                event_id: row.get(0).map_err(persistence)?,
                session_id,
                sequence: stored_integer(row.get(2).map_err(persistence)?)?,
                turn_id: row
                    .get::<_, Option<String>>(3)
                    .map_err(persistence)?
                    .map(TurnId::from),
                kind: decode(row.get(4).map_err(persistence)?)?,
                source: row
                    .get::<_, Option<String>>(5)
                    .map_err(persistence)?
                    .map(decode)
                    .transpose()?,
                provider_turn_id: row.get(6).map_err(persistence)?,
                interrupted: row.get(7).map_err(persistence)?,
                replaces_event_id: row.get(8).map_err(persistence)?,
                active: row.get(9).map_err(persistence)?,
            });
    }
    Ok(())
}
