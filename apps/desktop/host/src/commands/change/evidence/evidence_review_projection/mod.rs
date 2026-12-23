use super::evidence_review::presentation::review_status;
use sdable_core::{
    ProjectId,
    change_runtime::SessionRuntime as SessionProjection,
    session::{AgentSession, AgentTrigger, SessionId, SessionStore},
    work_storage::review_sessions::ReviewSessionSummary,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct EvidenceReviewProjection {
    requester_session_id: Option<SessionId>,
    ready_request_id: Option<String>,
    order: Option<usize>,
    status: &'static str,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkRoundSessionProjection {
    pub historical: bool,
    pub commands_intercepted: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DesktopSessionProjection {
    #[serde(flatten)]
    runtime: SessionProjection,
    evidence_review: Option<EvidenceReviewProjection>,
    session_views: Vec<crate::agent_runtime::capabilities::SessionViewId>,
    work_round: Option<WorkRoundSessionProjection>,
}

impl DesktopSessionProjection {
    pub(super) fn session_id(&self) -> &SessionId {
        &self.runtime.session.id
    }

    pub(super) fn with_work_round(
        mut self,
        work_round: Option<WorkRoundSessionProjection>,
    ) -> Self {
        self.work_round = work_round;
        self
    }
}

pub(super) fn work_round_membership(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    session: &AgentSession,
) -> Result<Option<WorkRoundSessionProjection>, sdable_core::error::ErrorInput> {
    let Some(change) = session.change_id() else {
        return Ok(None);
    };
    Ok(repository
        .work_round_session_is_current(project, change, session.attempt_id.as_ref(), &session.id)?
        .map(|current| WorkRoundSessionProjection {
            historical: !current,
            commands_intercepted: !current,
        }))
}

fn same_review_scope(
    project: &ProjectId,
    session: &AgentSession,
    review: &ReviewSessionSummary,
) -> bool {
    &session.project_id == project && session.change_id() == Some(&review.change_id)
}

pub(super) fn build_navigation(
    project: &ProjectId,
    sessions: &SessionStore,
    all_sessions: Vec<AgentSession>,
    reviews: Vec<ReviewSessionSummary>,
) -> Result<Vec<DesktopSessionProjection>, sdable_core::error::ErrorInput> {
    build_session_projections(project, sessions, all_sessions, reviews, None)
}

pub(super) fn build_session_projections(
    project: &ProjectId,
    sessions: &SessionStore,
    all_sessions: Vec<AgentSession>,
    mut reviews: Vec<ReviewSessionSummary>,
    requested: Option<&SessionId>,
) -> Result<Vec<DesktopSessionProjection>, sdable_core::error::ErrorInput> {
    // Past delegations remain readable even after the runtime loses the ability
    // to start new ones. This only projects the viewer, never the MCP tools.
    let parents: BTreeSet<_> = all_sessions
        .iter()
        .filter(|child| {
            &child.project_id == project && child.trigger != Some(AgentTrigger::EvidenceReview)
        })
        .filter_map(|child| child.parent_session_id.clone())
        .collect();
    let selected: BTreeSet<_> = all_sessions.iter().map(|s| s.id.clone()).collect();
    reviews.retain(|r| selected.contains(&r.session_id));
    reviews.sort_by(|left, right| {
        (
            left.request_created_at_ms,
            &left.ready_request_id,
            &left.session_id,
        )
            .cmp(&(
                right.request_created_at_ms,
                &right.ready_request_id,
                &right.session_id,
            ))
    });
    let mut orders = BTreeMap::<SessionId, usize>::new();
    let mut review_by_session = BTreeMap::new();
    for review in reviews {
        let Some(reviewer) = sessions.session(&review.session_id).filter(|session| {
            same_review_scope(project, session, &review)
                && session.attempt_id.as_ref() == Some(&review.attempt_id)
                && session.parent_session_id.is_none()
        }) else {
            continue;
        };
        let requester = review
            .requester_session_id
            .as_ref()
            .filter(|_| review.ready_request_id.is_some() && review.request_created_at_ms.is_some())
            .and_then(|id| sessions.session(id))
            .filter(|session| {
                same_review_scope(project, session, &review)
                    && session.id != reviewer.id
                    && session.trigger != Some(AgentTrigger::EvidenceReview)
            });
        let requester_session_id = requester.map(|session| session.id);
        let order = requester_session_id.as_ref().map(|id| {
            let next = orders.entry(id.clone()).or_default();
            *next += 1;
            *next
        });
        let status = review_status(
            review.status,
            sessions.navigation_facts(&reviewer).active_turn,
        );
        review_by_session.insert(
            reviewer.id,
            EvidenceReviewProjection {
                requester_session_id,
                ready_request_id: review.ready_request_id,
                order,
                status,
            },
        );
    }

    all_sessions
        .into_iter()
        .filter(|session| match requested {
            // Only list reads require a first human message. An explicit identity
            // is addressable as soon as the session exists.
            Some(id) => &session.id == id,
            None => {
                sessions.is_established_session(&session.id)
                    || review_by_session.contains_key(&session.id)
                    || session.trigger == Some(AgentTrigger::EvidenceReview)
            }
        })
        .map(|session| {
            let evidence_review = review_by_session.get(&session.id).cloned();
            use crate::agent_runtime::capabilities::{SessionViewId, resolve_views};
            let mut session_views = resolve_views(&session)?;
            if parents.contains(&session.id)
                && !session.is_legacy()
                && session.trigger != Some(AgentTrigger::EvidenceReview)
                && !session_views.contains(&SessionViewId::Subsessions)
            {
                session_views.push(SessionViewId::Subsessions);
            }
            Ok(DesktopSessionProjection {
                runtime: SessionProjection::build(session, sessions),
                evidence_review,
                session_views,
                work_round: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
