use super::*;
use crate::authority::ChangeId;
use crate::session::{SessionReadRowCounts, SessionStore};
use std::cell::RefCell;

#[derive(Debug, Clone)]
pub enum SessionReadScope {
    Project,
    Index,
    Navigation(Vec<ChangeId>),
    SpaceNavigation(SessionSpace),
    NavigationPage(Option<crate::session::SessionNavigationCursor>),
    ChangeSummaries(Vec<ChangeId>),
    RailChangeFamilies(Vec<ChangeId>),
    Admission {
        command: String,
        requester: Option<SessionId>,
    },
    ReviewAdmission {
        command: String,
        requester: SessionId,
        turn: TurnId,
    },
    InitialReviewDispatch {
        reviewer: SessionId,
        requester: Option<SessionId>,
        turn: Option<TurnId>,
    },
    FirstMessageAdmission {
        command: String,
        source: Option<SessionId>,
    },
    Identity(SessionId),
    Session(SessionId),
    Queue(SessionId),
    LatestTurn(SessionId),
    Family(SessionId),
    Activity(Vec<SessionId>),
    Change(ChangeId),
    Interaction {
        session: SessionId,
        interaction: String,
    },
    InteractionRequest(String),
    Turn(TurnId),
    ReadMarker {
        session: SessionId,
        command: String,
    },
}

#[derive(Debug, Clone)]
pub struct SessionReadDiagnostic {
    pub scope: SessionReadScope,
    pub rows: SessionReadRowCounts,
}

thread_local! {
    static READ_DIAGNOSTICS: RefCell<Option<Vec<SessionReadDiagnostic>>> =
        const { RefCell::new(None) };
}

pub fn observe_read_diagnostics<T>(read: impl FnOnce() -> T) -> (T, Vec<SessionReadDiagnostic>) {
    READ_DIAGNOSTICS.with(|slot| *slot.borrow_mut() = Some(Vec::new()));
    let result = read();
    let records = READ_DIAGNOSTICS.with(|slot| slot.borrow_mut().take().unwrap_or_default());
    (result, records)
}

pub(super) fn record_read(scope: &SessionReadScope, store: &SessionStore) {
    READ_DIAGNOSTICS.with(|slot| {
        if let Some(records) = slot.borrow_mut().as_mut() {
            records.push(SessionReadDiagnostic {
                scope: scope.clone(),
                rows: store.row_counts(),
            });
        }
    });
}

pub(super) enum Records {
    Sessions,
    Context,
    Turns,
    Queues,
    Followups,
    ActionReceipts,
    Anchors,
    Definitions,
    DefinitionPreparations,
    Interactions,
    InteractionResponses,
    DelegatedFacts,
    ParentDeliveries,
    DelegatedMessages,
    Commands,
}

fn literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn owned_turn(session: &SessionId, turn: &TurnId) -> String {
    format!(
        "id={} AND session_id={}",
        literal(turn.as_str()),
        literal(session.as_str()),
    )
}

impl SessionReadScope {
    pub(super) fn is_summary(&self) -> bool {
        matches!(
            self,
            Self::Navigation(_)
                | Self::SpaceNavigation(_)
                | Self::NavigationPage(_)
                | Self::ChangeSummaries(_)
                | Self::RailChangeFamilies(..)
        )
    }
    pub(super) fn members(&self) -> String {
        match self {
            Self::Navigation(ids) => {
                let changes = Self::ChangeSummaries(ids.clone()).members();
                let roots = navigation_roots(None, 50);
                format!(
                    "{changes} UNION SELECT id FROM ({roots}) UNION SELECT id FROM sessions WHERE parent_session_id IN (SELECT id FROM ({roots}))"
                )
            }
            Self::SpaceNavigation(space) => {
                let filter = match space {
                    SessionSpace::Changes => r#" AND session_space='"changes"'"#,
                    SessionSpace::Specs => r#" AND session_space='"specs"'"#,
                    SessionSpace::Principles => r#" AND session_space='"principles"'"#,
                    SessionSpace::Guide => r#" AND session_space='"guide"'"#,
                    SessionSpace::Settings => r#" AND session_space='"settings"'"#,
                };
                let roots = navigation_roots_filtered(None, 50, filter);
                format!(
                    "SELECT id FROM ({roots}) UNION SELECT id FROM sessions WHERE parent_session_id IN (SELECT id FROM ({roots}))"
                )
            }
            Self::NavigationPage(cursor) => {
                let roots = navigation_roots(cursor.as_ref(), 51);
                format!(
                    "SELECT id FROM ({roots}) UNION SELECT id FROM sessions WHERE parent_session_id IN (SELECT id FROM ({roots}))"
                )
            }
            Self::ChangeSummaries(ids) | Self::RailChangeFamilies(ids) => {
                let keys = ids
                    .iter()
                    .map(|id| literal(id.as_str()))
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "SELECT id FROM sessions WHERE subject_kind='change' AND subject_key IN ({keys}) UNION SELECT child.id FROM sessions child JOIN sessions parent ON child.parent_session_id=parent.id WHERE parent.subject_kind='change' AND parent.subject_key IN ({keys})"
                )
            }
            Self::Project | Self::Index => "SELECT id FROM sessions".into(),
            Self::Admission { command, requester } => {
                let receipts = admission_receipts(command);
                let mut members = format!(
                    "SELECT json_extract(outcome_json,'$.Session.id') FROM session_command_receipts WHERE id IN ({receipts})"
                );
                if let Some(requester) = requester {
                    members.push_str(&format!(" UNION SELECT {}", literal(requester.as_str())));
                }
                members
            }
            Self::ReviewAdmission {
                command, requester, ..
            } => Self::Admission {
                command: command.clone(),
                requester: Some(requester.clone()),
            }
            .members(),
            Self::InitialReviewDispatch {
                reviewer,
                requester,
                ..
            } => {
                let reviewer = literal(reviewer.as_str());
                match requester {
                    Some(requester) => format!(
                        "SELECT {reviewer} UNION SELECT {}",
                        literal(requester.as_str())
                    ),
                    None => format!("SELECT {reviewer}"),
                }
            }
            Self::FirstMessageAdmission { command, .. } => format!(
                "SELECT json_extract(outcome_json,'$.Session.id') FROM session_command_receipts WHERE id IN ({})",
                admission_receipts(command)
            ),
            Self::Identity(id)
            | Self::Session(id)
            | Self::Queue(id)
            | Self::LatestTurn(id)
            | Self::ReadMarker { session: id, .. } => {
                format!("SELECT {}", literal(id.as_str()))
            }
            Self::Family(id) => {
                let root = format!(
                    "SELECT COALESCE(parent_session_id,id) FROM sessions WHERE id={}",
                    literal(id.as_str())
                );
                format!("SELECT id FROM sessions WHERE id=({root}) OR parent_session_id=({root})")
            }
            Self::Activity(ids) => {
                let keys = ids
                    .iter()
                    .map(|id| literal(id.as_str()))
                    .collect::<Vec<_>>()
                    .join(",");
                if keys.is_empty() {
                    return "SELECT NULL WHERE 0".into();
                }
                let roots = format!(
                    "SELECT COALESCE(parent_session_id,id) FROM sessions WHERE id IN ({keys})"
                );
                format!(
                    "SELECT id FROM sessions WHERE id IN ({roots}) OR parent_session_id IN ({roots})"
                )
            }
            Self::InteractionRequest(_) => "SELECT NULL WHERE 0".into(),
            Self::Interaction { session, .. } => format!("SELECT {}", literal(session.as_str())),
            Self::Change(change) => {
                let key = literal(change.as_str());
                format!(
                    "SELECT session_id FROM session_interactions WHERE change_id={key} AND session_id IS NOT NULL                      UNION SELECT id FROM sessions WHERE subject_kind='change' AND subject_key={key}                      UNION SELECT child.id FROM sessions child JOIN sessions parent ON child.parent_session_id=parent.id                      WHERE parent.subject_kind='change' AND parent.subject_key={key}"
                )
            }
            Self::Turn(id) => format!(
                "SELECT session_id FROM turns WHERE id={}",
                literal(id.as_str())
            ),
        }
    }

    pub(super) fn query(&self, query: &str, records: Records) -> String {
        use Records::*;
        if matches!(self, Self::Project) {
            return query.into();
        }
        let members = self.members();
        let session = format!("session_id IN ({members})");
        let turns = match self {
            Self::Turn(id) => format!("id={}", literal(id.as_str())),
            Self::Queue(_) => format!("{session} AND outcome IS NULL"),
            Self::LatestTurn(_) => format!(
                "id=(SELECT id FROM turns WHERE {session} ORDER BY started_at_ms DESC,id DESC LIMIT 1)"
            ),
            _ => session.clone(),
        };
        let facts = format!("source_session_id IN ({members}) OR target_session_id IN ({members})");
        if self.is_summary() {
            let predicate = match &records {
                Sessions => format!("id IN ({members})"),
                Context => session.clone(),
                Interactions => {
                    let ids = match self {
                        Self::Navigation(ids) | Self::ChangeSummaries(ids) => ids.as_slice(),
                        _ => &[],
                    };
                    let keys = ids
                        .iter()
                        .map(|id| literal(id.as_str()))
                        .collect::<Vec<_>>()
                        .join(",");
                    format!(
                        "change_id IN ({keys}) AND json_extract(record_json,'$.result') IS NULL"
                    )
                }
                _ => "0".into(),
            };
            return append_predicate(query, &predicate);
        }
        let predicate = match (self, &records) {
            (Self::Turn(id), DefinitionPreparations) => format!("turn_id={}", literal(id.as_str())),
            (Self::Index, Sessions | Context) => "1".into(),
            (Self::Index, _) => "0".into(),
            (Self::Admission { command, .. } | Self::ReviewAdmission { command, .. }, Commands) => {
                format!("id IN ({})", admission_receipts(command))
            }
            (Self::Identity(_), Sessions) => format!("id IN ({members})"),
            (Self::Identity(_), Context) => session.clone(),
            (Self::Identity(_), _) => "0".into(),
            (Self::FirstMessageAdmission { command, .. }, Commands) => {
                format!(
                    "id IN ({},{})",
                    admission_receipts(command),
                    literal(&format!("{command}:placement"))
                )
            }
            // Read the source identity for creation, without loading its transcript or queue.
            (
                Self::FirstMessageAdmission {
                    source: Some(id), ..
                },
                Sessions,
            ) => {
                format!("(id IN ({members}) OR id={})", literal(id.as_str()))
            }
            (Self::FirstMessageAdmission { .. }, Sessions) => format!("id IN ({members})"),
            (Self::FirstMessageAdmission { .. }, Context | Turns | Queues | Anchors) => {
                session.clone()
            }
            (Self::FirstMessageAdmission { .. }, _) => "0".into(),
            (
                Self::ReviewAdmission {
                    requester, turn, ..
                },
                Turns,
            ) => owned_turn(requester, turn),
            (
                Self::InitialReviewDispatch {
                    reviewer,
                    requester,
                    turn,
                },
                Turns,
            ) => {
                let reviewer = literal(reviewer.as_str());
                let mut turns =
                    format!("id IN (SELECT id FROM turns WHERE session_id={reviewer} LIMIT 1)");
                if let Some((requester, turn)) = requester.as_ref().zip(turn.as_ref()) {
                    turns.push_str(&format!(" OR ({})", owned_turn(requester, turn)));
                }
                turns
            }
            (
                Self::Admission { .. }
                | Self::ReviewAdmission { .. }
                | Self::InitialReviewDispatch { .. },
                Sessions | Context,
            ) => match records {
                Sessions => format!("id IN ({members})"),
                _ => session.clone(),
            },
            (
                Self::Admission { .. }
                | Self::ReviewAdmission { .. }
                | Self::InitialReviewDispatch { .. },
                _,
            ) => "0".into(),
            (Self::ReadMarker { command, .. }, Commands) => {
                format!("id={}", literal(command))
            }
            (Self::ReadMarker { .. }, Anchors) => format!(
                "{session} AND sequence=(SELECT MAX(sequence) FROM session_anchors WHERE {session})"
            ),
            (Self::ReadMarker { .. }, Sessions | Context) => match records {
                Sessions => format!("id IN ({members})"),
                _ => session.clone(),
            },
            (Self::ReadMarker { .. }, _) => "0".into(),
            (
                Self::Turn(_),
                Anchors | Definitions | Interactions | InteractionResponses | DelegatedFacts
                | ParentDeliveries | DelegatedMessages | Followups,
            ) => "0".into(),
            (Self::Change(change), Interactions) => {
                format!("change_id={}", literal(change.as_str()))
            }
            (Self::Change(change), InteractionResponses) => format!(
                "request_id IN (SELECT id FROM session_interactions WHERE change_id={})",
                literal(change.as_str())
            ),
            (
                Self::InteractionRequest(interaction) | Self::Interaction { interaction, .. },
                Interactions,
            ) => {
                format!("id={}", literal(interaction))
            }
            (Self::Interaction { interaction, .. }, InteractionResponses) => {
                format!("request_id={}", literal(interaction))
            }
            (Self::Interaction { .. }, Sessions) => format!("id IN ({members})"),
            (Self::Interaction { .. }, Context) => session,
            (Self::Interaction { .. }, Turns) => turns,
            (Self::InteractionRequest(_) | Self::Interaction { .. }, _) => "0".into(),
            (_, Sessions) => format!("id IN ({members})"),
            (
                _,
                Context
                | Queues
                | Followups
                | Definitions
                | DefinitionPreparations
                | Interactions
                | InteractionResponses
                | Anchors,
            ) => session,
            (_, Turns) => turns.clone(),
            (_, ActionReceipts) => format!("turn_id IN (SELECT id FROM turns WHERE {turns})"),
            (_, DelegatedFacts) => facts.clone(),
            (_, ParentDeliveries) => {
                format!("result_fact_id IN (SELECT id FROM delegated_facts WHERE {facts})")
            }
            (_, DelegatedMessages) => {
                format!("fact_id IN (SELECT id FROM delegated_facts WHERE {facts})")
            }
            (_, Commands) => format!(
                "json_extract(outcome_json,'$.Session.id') IN ({members}) OR \
                 json_extract(outcome_json,'$.DelegatedFollowup.session.id') IN ({members}) OR \
                 EXISTS(SELECT 1 FROM json_each(outcome_json,'$.Sessions') \
                 WHERE json_extract(value,'$.id') IN ({members}))"
            ),
        };
        append_predicate(query, &predicate)
    }
}

fn append_predicate(query: &str, predicate: &str) -> String {
    let (select, ordering) = query
        .split_once(" ORDER BY ")
        .map_or((query, String::new()), |(select, order)| {
            (select, format!(" ORDER BY {order}"))
        });
    format!("{select} WHERE ({predicate}){ordering}")
}

fn admission_receipts(command: &str) -> String {
    format!(
        "{},{}",
        literal(command),
        literal(&format!("{command}:model-selection"))
    )
}

fn navigation_roots(
    cursor: Option<&crate::session::SessionNavigationCursor>,
    limit: usize,
) -> String {
    navigation_roots_filtered(cursor, limit, "")
}

fn navigation_roots_filtered(
    cursor: Option<&crate::session::SessionNavigationCursor>,
    limit: usize,
    filter: &str,
) -> String {
    let latest = "COALESCE((SELECT MAX(started_at_ms) FROM turns WHERE session_id=sessions.id),0)";
    let after = cursor
        .map(|c| {
            format!(
                " AND ({latest}<{} OR ({latest}={} AND id>{}))",
                c.started_at_ms,
                c.started_at_ms,
                literal(c.session_id.as_str())
            )
        })
        .unwrap_or_default();
    format!(
        "SELECT id FROM sessions WHERE parent_session_id IS NULL AND subject_kind IS NOT 'change' AND status<>'\"archived\"' AND EXISTS(SELECT 1 FROM session_anchors WHERE session_id=sessions.id AND kind IN ('\"userMessage\"','\"humanCommand\"')){filter}{after} ORDER BY {latest} DESC,id LIMIT {limit}"
    )
}
