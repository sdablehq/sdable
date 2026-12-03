use super::*;
use sdable_core::{authority::ChangeId, error::ErrorScope};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Default)]
pub(crate) struct Slot {
    active: bool,
    project_dirty: bool,
    changes: BTreeSet<ChangeId>,
    summaries: BTreeMap<ChangeId, SummaryDemand>,
    decisions: BTreeMap<(ChangeId, String), WorkRoundBlockerScope>,
    start: Arc<tokio::sync::Mutex<()>>,
}

impl Slot {
    fn pending(&self) -> bool {
        self.project_dirty
            || !self.changes.is_empty()
            || !self.summaries.is_empty()
            || !self.decisions.is_empty()
    }
}

#[cfg(feature = "definition-command-test-support")]
pub(crate) fn is_idle(state: &RegistryState, project: &ProjectId) -> bool {
    state
        .work_round_observers
        .lock()
        .unwrap()
        .get(project)
        .is_none_or(|slot| !slot.active && !slot.pending())
}

pub(super) fn start_lock(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<Arc<tokio::sync::Mutex<()>>, ErrorInput> {
    Ok(Arc::clone(
        &state
            .work_round_observers
            .lock()
            .map_err(|_| "WorkRound observer lock poisoned")?
            .entry(project.clone())
            .or_default()
            .start,
    ))
}

fn active_project(state: &RegistryState, project: &ProjectId) -> bool {
    state
        .project_data
        .lock()
        .is_ok_and(|projects| projects.get(project).is_some_and(|data| data.is_active()))
}

#[derive(Default)]
struct SummaryDemand {
    turn_sessions: BTreeSet<SessionId>,
    publish_round: bool,
}

enum Observation {
    Advance(Option<ChangeId>),
    BlockersDecided(WorkRoundBlockerScope),
    PublishSummary(ChangeId, SummaryDemand),
}

pub(crate) fn wake(state: &RegistryState, project: &ProjectId, change: Option<ChangeId>) {
    schedule(state, project, Some(Observation::Advance(change)));
}

pub(super) fn wake_blocker_decision(
    state: &RegistryState,
    project: &ProjectId,
    scope: WorkRoundBlockerScope,
) {
    schedule(state, project, Some(Observation::BlockersDecided(scope)));
}

pub(crate) fn wake_turn_activity(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    session: &SessionId,
) {
    schedule(
        state,
        project,
        Some(Observation::PublishSummary(
            change.clone(),
            SummaryDemand {
                turn_sessions: BTreeSet::from([session.clone()]),
                ..Default::default()
            },
        )),
    );
}

pub(super) fn wake_work_round_summary(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
) {
    schedule(
        state,
        project,
        Some(Observation::PublishSummary(
            change.clone(),
            SummaryDemand {
                publish_round: true,
                ..Default::default()
            },
        )),
    );
}

fn schedule(state: &RegistryState, project: &ProjectId, notification: Option<Observation>) {
    if !active_project(state, project) {
        return;
    }
    let should_start = match state.work_round_observers.lock() {
        Ok(mut slots) => {
            let slot = slots.entry(project.clone()).or_default();
            match notification {
                Some(Observation::Advance(Some(change))) => {
                    slot.changes.insert(change);
                }
                Some(Observation::Advance(None)) => slot.project_dirty = true,
                Some(Observation::BlockersDecided(scope)) => {
                    slot.decisions
                        .insert((scope.change_id.clone(), scope.round_id.clone()), scope);
                }
                Some(Observation::PublishSummary(change, demand)) => {
                    let pending = slot.summaries.entry(change).or_default();
                    pending.turn_sessions.extend(demand.turn_sessions);
                    pending.publish_round |= demand.publish_round;
                }
                None => {}
            }
            if slot.active || !slot.pending() {
                false
            } else {
                slot.active = true;
                true
            }
        }
        Err(_) => false,
    };
    if !should_start {
        return;
    }
    let app = state.app_handle.clone();
    let read_project = project.clone();
    let settled_app = app.clone();
    let settled_project = project.clone();
    let result = control_plane::task_supervisor::supervisor(&app).and_then(|owner| {
        owner.submit(
            "WorkRound observation",
            control_plane::task_supervisor::TaskLifetime::Work,
            async move {
                let result = drive(&app, &read_project)
                    .await
                    .map_err(|error| ErrorScope::named("agentToolFailed").capture(error));
                control_plane::task_supervisor::TaskOutcome::from_scoped_result(result)
            },
            move |result| async move {
                let state = settled_app.state::<RegistryState>();
                let dirty = {
                    let mut slots = state.work_round_observers.lock().map_err(|_| {
                        ErrorScope::named("agentToolFailed")
                            .message("WorkRound observer lock poisoned")
                    })?;
                    let slot = slots.entry(settled_project.clone()).or_default();
                    slot.active = false;
                    slot.pending()
                };
                if dirty {
                    schedule(&state, &settled_project, None);
                }
                match result {
                    Ok(result) => result,
                    Err(error) => Err(error),
                }
            },
        )
    });
    if let Err(error) = result {
        if let Ok(mut slots) = state.work_round_observers.lock() {
            slots.entry(project.clone()).or_default().active = false;
        }
        control_plane::task_supervisor::report(&state.app_handle, error);
    }
}

async fn drive(app: &tauri::AppHandle, project: &ProjectId) -> Result<(), ErrorInput> {
    loop {
        let state = app.state::<RegistryState>();
        if !active_project(&state, project) {
            return Ok(());
        }
        let observation = {
            let mut slots = state
                .work_round_observers
                .lock()
                .map_err(|_| "WorkRound observer lock poisoned")?;
            let slot = slots.entry(project.clone()).or_default();
            if let Some((change, demand)) = slot.summaries.pop_first() {
                Observation::PublishSummary(change, demand)
            } else if let Some((_, scope)) = slot.decisions.pop_first() {
                Observation::BlockersDecided(scope)
            } else if std::mem::take(&mut slot.project_dirty) {
                Observation::Advance(None)
            } else if let Some(change) = slot.changes.pop_first() {
                Observation::Advance(Some(change))
            } else {
                return Ok(());
            }
        };
        match observation {
            Observation::Advance(change) => {
                playback::observe_changes(app, project, change).await?;
            }
            Observation::BlockersDecided(scope) => {
                blocker_decisions::reconcile_decisions(app, project, &scope).await?;
            }
            Observation::PublishSummary(change, demand) => {
                let app = app.clone();
                let project = project.clone();
                crate::control_plane::blocking::run(
                    "Running Change activity projection",
                    move || {
                        let state = app.state::<RegistryState>();
                        let order = crate::control_plane::change::order_state(&project);
                        let observed = state.change.authority.read_owned(&project, |repository| {
                            let ordered =
                                crate::control_plane::board_summaries::lock_summary_order(&order);
                            let status = repository.with_read_snapshot(|repository| {
                                let mut statuses = repository.work_round_card_observations(
                                    &project,
                                    std::slice::from_ref(&change),
                                    |session| demand.turn_sessions.contains(session),
                                    |session| state.sessions.has_committed_turn_activity(session),
                                    !demand.publish_round,
                                )?;
                                Ok(statuses.remove(&change))
                            })?;
                            let event = status.as_ref().and_then(|(status, _)| {
                                state.board_summaries.observe_work_round(
                                    &project,
                                    &change,
                                    status.clone(),
                                )
                            });
                            Ok((ordered, status, event))
                        });
                        let activity = observed.map(|(ordered, status, event)| {
                            if let Some(event) = event {
                                state.board_summaries.emit(&state, event);
                            }
                            drop(ordered);
                            status
                        });

                        if demand.publish_round {
                            let round = state.change.authority.read_owned(&project, |repository| {
                                repository.with_read_snapshot(|repository| {
                                    repository.read_work_round_summary(
                                        &project,
                                        &change,
                                        |session| {
                                            state.sessions.has_committed_turn_activity(session)
                                        },
                                    )
                                })
                            });
                            crate::control_plane::projection_events::emit_work_round_summary(
                                &state,
                                &project,
                                &change,
                                round.ok(),
                            );
                        } else if let Some((status, Some(scope))) =
                            activity.as_ref().ok().and_then(Option::as_ref)
                        {
                            crate::control_plane::projection_events::emit_work_round_activity(
                                &state,
                                &project,
                                &change,
                                scope.clone(),
                                status.status.clone(),
                            );
                        }
                        activity.map(|_| ())
                    },
                )
                .await?;
            }
        }
    }
}
