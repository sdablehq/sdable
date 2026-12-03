use super::{facts::*, policy::*, *};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::change_history) struct NodeState {
    pub(in crate::change_history) node: HistoryTimelineNode,
    start_at_ms: Option<u64>,
    start_event_id: Option<String>,
    origin_event_id: Option<String>,
}
fn load(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    group: &str,
    open: bool,
) -> Result<Option<NodeState>, AuthorityError> {
    let raw: Option<String> = db.query_row("SELECT summary_json FROM change_history_nodes WHERE project_id=?1 AND change_id=?2 AND group_key=?3 AND (?4=0 OR sealed=0) ORDER BY first_sequence DESC LIMIT 1", (project.as_str(),change.as_str(),group,open), |r|r.get(0)).optional().map_err(error)?;
    raw.map(|raw| decode(&raw)).transpose()
}
pub(in crate::change_history) fn decode(raw: &str) -> Result<NodeState, AuthorityError> {
    serde_json::from_str(raw).map_err(|cause| {
        AuthorityError::ContentDecode("Unreadable materialized history node".into())
            .with_cause(cause)
    })
}
fn content(event: &ReadEvent) -> HistoryNodeContent {
    if let (HistorySource::Action { execution_id, .. }, Some(key)) =
        (&event.summary.source, action_key(&event.data))
    {
        return HistoryNodeContent::Action {
            execution_id: execution_id.clone(),
            key,
            domain: ActionDefinition::registered(key).domain,
            status: None,
            supersedes_execution_id: match &event.data {
                HistoryData::ActionStarted {
                    supersedes_execution_id,
                    ..
                } => supersedes_execution_id.clone(),
                _ => None,
            },
        };
    }
    match (&event.summary.source, &event.data) {
        (HistorySource::Attempt { attempt_id }, _) => HistoryNodeContent::Process {
            group: HistoryGroup::Attempt {
                attempt_id: attempt_id.clone(),
            },
        },
        (HistorySource::Effect { receipt_id }, _) => HistoryNodeContent::Process {
            group: HistoryGroup::Effect {
                receipt_id: receipt_id.clone(),
            },
        },
        (
            HistorySource::Accept { command_id },
            HistoryData::AcceptStepRecorded { .. } | HistoryData::AcceptSettled { .. },
        ) => HistoryNodeContent::Process {
            group: HistoryGroup::Accept {
                command_id: command_id.clone(),
            },
        },
        (
            HistorySource::Cleanup { request_key },
            HistoryData::CleanupStepRecorded { .. } | HistoryData::CleanupFailed { .. },
        ) => HistoryNodeContent::Process {
            group: HistoryGroup::Cleanup {
                request_key: request_key.clone(),
            },
        },
        _ => HistoryNodeContent::Event {
            event_kind: event.summary.kind.clone(),
        },
    }
}
fn new_state(event: &ReadEvent, group: &str, prior: Option<&NodeState>) -> NodeState {
    let p = event_policy(&event.data);
    let key = action_key(&event.data);
    let p = key.map(action_policy).unwrap_or(p);
    let start = explicit_start(&event.data);
    let actor = match &event.data {
        HistoryData::ActionStarted { actor, .. } => Some(actor.clone()),
        _ => prior.and_then(|s| s.node.actor.clone()),
    };
    let origin = if matches!(event.data, HistoryData::ActionStarted { .. }) {
        Some(event.summary.event_id.clone())
    } else {
        prior.and_then(|s| s.origin_event_id.clone())
    };
    NodeState {
        node: HistoryTimelineNode {
            id: format!("{group}:{}", event.summary.event_id),
            anchor_event_id: event.summary.event_id.clone(),
            first_sequence: event.summary.sequence,
            order_sequence: 0,
            order_slot: 1,
            display: p.display,
            lane: p.lane,
            actor,
            time_kind: p.time_kind,
            end_recorded: false,
            end_at_ms: None,
            duration_ms: None,
            result: HistoryResult::None,
            fragment: true,
            member_count: 0,
            step_count: 0,
            summaries_truncated: false,
            title: localized(
                p.zh,
                key.map(|k| ActionDefinition::registered(k).title)
                    .unwrap_or(p.en),
            ),
            summaries: Vec::new(),
            content: content(event),
        },
        start_at_ms: if start {
            event.summary.occurred_at_ms
        } else {
            None
        },
        start_event_id: start.then(|| event.summary.event_id.clone()),
        origin_event_id: origin,
    }
}
fn update(state: &mut NodeState, event: &ReadEvent, grouped: bool) {
    let node = &mut state.node;
    node.anchor_event_id = event.summary.event_id.clone();
    node.member_count += 1;
    if let HistoryData::ActionSettled { receipt } = &event.data {
        if let HistoryNodeContent::Action { status, .. } = &mut node.content {
            *status = Some(receipt.status);
        }
    }
    let result = outcome(&event.data);
    if result != HistoryResult::None {
        node.result = result;
    }
    node.end_recorded = if grouped { settles(&event.data) } else { true };
    node.end_at_ms = node
        .end_recorded
        .then_some(event.summary.occurred_at_ms)
        .flatten();
    node.fragment = grouped && (state.start_event_id.is_none() || !node.end_recorded);
    node.duration_ms = if node.time_kind == HistoryTimeKind::LongRunning && node.end_recorded {
        state
            .start_at_ms
            .zip(node.end_at_ms)
            .and_then(|(s, e)| e.checked_sub(s))
    } else {
        None
    };
    for mut line in summaries(&event.data) {
        if node.summaries.len() == 3 {
            node.summaries_truncated = true;
            break;
        }
        for value in [&mut line.zh_cn, &mut line.en_us] {
            if value.chars().count() > 240 {
                *value = value.chars().take(240).collect();
                node.summaries_truncated = true;
            }
        }
        node.summaries.push(line);
    }
}
fn seal_others(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    id: &str,
) -> Result<(), AuthorityError> {
    db.execute("UPDATE change_history_nodes SET sealed=1 WHERE project_id=?1 AND change_id=?2 AND sealed=0 AND node_id<>?3",(project.as_str(),change.as_str(),id)).map_err(error)?;
    Ok(())
}
fn publish(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    state: &mut NodeState,
    sequence: u64,
    slot: u8,
) -> Result<(), AuthorityError> {
    if state.node.order_sequence == 0 {
        seal_others(db, project, change, &state.node.id)?;
        state.node.order_sequence = sequence;
        state.node.order_slot = slot;
        state.node.display = HistoryDisplay::Main;
    }
    Ok(())
}
pub(in crate::change_history) fn maintain(
    db: &Connection,
    summary: &HistorySummary,
    data: &HistoryData,
) -> Result<(), AuthorityError> {
    let event = ReadEvent {
        summary: summary.clone(),
        data: data.clone(),
    };
    let p = &summary.project_id;
    let c = &summary.change_id;
    let mut group = group_key(&event);
    if group.is_none() && associated_result(data) {
        if let Some(execution) = execution(&event) {
            let candidate = format!("action:{execution}");
            if load(db, p, c, &candidate, true)?.is_some() {
                group = Some(candidate);
            }
        }
    }
    let key = action_key(data);
    let latest = group
        .as_ref()
        .map(|g| load(db, p, c, g, false))
        .transpose()?
        .flatten();
    if let (Some(key), Some(prior)) = (key, latest.as_ref()) {
        if let HistoryNodeContent::Action {
            key: accepted,
            execution_id,
            ..
        } = &prior.node.content
        {
            if *accepted != key {
                let failure = AuthorityError::HistoryActionTypeConflict {
                    execution_id: execution_id.as_str().into(),
                    expected: *accepted,
                    actual: key,
                };
                let classified = crate::error::ScopedError::from(failure.clone());
                return Err(failure.with_cause(classified));
            }
        }
    }
    if matches!(
        data,
        HistoryData::HumanAttentionRaised { .. } | HistoryData::HumanDecisionRecorded { .. }
    ) {
        if let Some(id) = execution(&event) {
            let associated_group = format!("action:{id}");
            if let Some(mut associated) = load(db, p, c, &associated_group, false)? {
                publish(db, p, c, &mut associated, summary.sequence, 0)?;
                db.execute("UPDATE change_history_nodes SET order_sequence=?1,order_slot=?2,sealed=1,summary_json=?3 WHERE node_id=?4",(sql_number(associated.node.order_sequence)?,associated.node.order_slot,json(&associated)?,&associated.node.id)).map_err(error)?;
            }
        }
    }
    let grouped = group.is_some();
    let group = group.unwrap_or_else(|| format!("event:{}", summary.event_id));
    let open = if grouped && !explicit_start(data) {
        load(db, p, c, &group, true)?
    } else {
        None
    };
    if explicit_start(data) {
        db.execute("UPDATE change_history_nodes SET sealed=1 WHERE project_id=?1 AND change_id=?2 AND group_key=?3",(p.as_str(),c.as_str(),&group)).map_err(error)?;
    }
    let mut state = open.unwrap_or_else(|| new_state(&event, &group, latest.as_ref()));
    update(&mut state, &event, grouped);
    let policy = key.map(action_policy).unwrap_or_else(|| event_policy(data));
    if policy.display == HistoryDisplay::Main || adverse(data) {
        publish(db, p, c, &mut state, summary.sequence, 1)?;
    }
    let first_event: Option<String> = db
        .query_row(
            "SELECT first_event_id FROM change_history_nodes WHERE node_id=?1",
            [&state.node.id],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    let first_event = first_event.unwrap_or_else(|| summary.event_id.clone());
    save_with_first(
        db,
        &event,
        &group,
        &state,
        !grouped || settles(data) || adverse(data),
        &first_event,
    )?;
    db.execute(
        "INSERT INTO change_history_node_events VALUES (?1,?2,?3,?4,?5,?6)",
        rusqlite::params![
            summary.event_id,
            state.node.id,
            p.as_str(),
            c.as_str(),
            sql_number(summary.sequence)?,
            execution(&event)
        ],
    )
    .map_err(error)?;
    if super::steps::maintain(db, &event, &state.node)? {
        state.node.step_count += 1;
        db.execute(
            "UPDATE change_history_nodes SET summary_json=?1 WHERE node_id=?2",
            (json(&state)?, &state.node.id),
        )
        .map_err(error)?;
    }
    Ok(())
}
fn save_with_first(
    db: &Connection,
    event: &ReadEvent,
    group: &str,
    state: &NodeState,
    sealed: bool,
    first: &str,
) -> Result<(), AuthorityError> {
    let s = &event.summary;
    let n = &state.node;
    let key = action_key(&event.data).map(|key| json(&key)).transpose()?;
    let version: i64 = db
        .query_row(
            "SELECT history_version FROM change_history_streams WHERE change_id=?1",
            [s.change_id.as_str()],
            |r| r.get(0),
        )
        .map_err(error)?;
    db.execute("INSERT INTO change_history_nodes VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15) ON CONFLICT(node_id) DO UPDATE SET order_sequence=excluded.order_sequence,order_slot=excluded.order_slot,anchor_event_id=excluded.anchor_event_id,sealed=excluded.sealed,summary_json=excluded.summary_json",rusqlite::params![n.id,s.change_id.as_str(),s.project_id.as_str(),version,group,first,sql_number(n.first_sequence)?,state.start_event_id,key,execution(event),(n.order_sequence>0).then(||sql_number(n.order_sequence)).transpose()?,(n.order_sequence>0).then_some(n.order_slot),n.anchor_event_id,sealed,json(state)?]).map_err(error)?;
    Ok(())
}
