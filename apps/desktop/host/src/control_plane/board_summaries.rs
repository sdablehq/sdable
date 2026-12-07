use crate::RegistryState;
use sdable_core::{
    ProjectId,
    authority::{ChangeCard, ChangeCardBatch, ChangeId, Revision},
    work_round::WorkRoundCardObservation,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Mutex,
};
use tauri::Emitter;

pub(crate) const SUMMARY_EVENT: &str = "sdable-change-summaries-changed";
const BASELINE_LIMIT: usize = 512;
pub(crate) const SUMMARY_BATCH_LIMIT: usize = 100;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSummaryEvent {
    pub project_id: String,
    pub revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change_id: Option<String>,
    pub membership: bool,
    pub metadata: bool,
    pub total: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_stage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<ChangeCard>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_round: Option<WorkRoundCardObservation>,
    pub removed: bool,
    pub unresolved: bool,
}

#[derive(Default)]
pub struct BoardSummaryPublisher {
    projects: Mutex<BTreeMap<String, ProjectSummaries>>,
}

#[derive(Default)]
struct ProjectSummaries {
    revision: u64,
    baseline: BTreeMap<String, Published>,
    order: VecDeque<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Published {
    change: Option<PublishedChange>,
    work_round: Option<WorkRoundCardObservation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PublishedChange {
    fingerprint: String,
    revision: Revision,
    membership: String,
    stage: sdable_core::authority::Stage,
}

pub(crate) fn lock_summary_order(order: &std::sync::Mutex<()>) -> std::sync::MutexGuard<'_, ()> {
    order.lock().unwrap_or_else(|error| error.into_inner())
}

impl BoardSummaryPublisher {
    pub(crate) fn seed(&self, project: &ProjectId, items: &[ChangeCard]) {
        if items.is_empty() {
            return;
        }
        let Ok(mut projects) = self.projects.lock() else {
            return;
        };
        let entry = projects.entry(project.as_str().to_owned()).or_default();
        seed_baseline(entry, items);
    }

    pub(crate) fn revisions(&self, projects: &[String]) -> Vec<(String, u64)> {
        let Ok(state) = self.projects.lock() else {
            return projects.iter().map(|id| (id.clone(), 0)).collect();
        };
        projects
            .iter()
            .map(|id| (id.clone(), state.get(id).map_or(0, |entry| entry.revision)))
            .collect()
    }

    pub(crate) fn observe_work_round(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        status: WorkRoundCardObservation,
    ) -> Option<BoardSummaryEvent> {
        let mut projects = self.projects.lock().ok()?;
        let entry = projects.entry(project.as_str().to_owned()).or_default();
        compare_work_round(entry, project, change, status)
    }

    pub(crate) fn emit(&self, state: &RegistryState, event: BoardSummaryEvent) {
        let _ = state.app_handle.emit(SUMMARY_EVENT, event);
    }

    pub(crate) fn publish(&self, state: &RegistryState, project: &ProjectId, changed: &[ChangeId]) {
        if changed.is_empty() {
            return;
        }
        let changed: BTreeSet<ChangeId> = changed.iter().cloned().collect();
        let ids: Vec<ChangeId> = changed.into_iter().collect();
        let order = super::change::order_state(project);
        let observed = state.change.authority.read_owned(project, |repository| {
            let ordered = lock_summary_order(&order);
            let previous = {
                let Ok(mut projects) = self.projects.lock() else {
                    return Ok((ordered, Vec::new()));
                };
                let entry = projects.entry(project.as_str().to_owned()).or_default();
                capture_published(entry, &ids)
            };
            let read = repository
                .with_read_snapshot(|repository| read_summaries(state, repository, project, &ids))
                .map_err(|_| ());
            Ok((ordered, self.material_events(project, previous, read)))
        });
        let (_ordered, events) = observed.unwrap_or_else(|_| {
            let ordered = lock_summary_order(&order);
            (
                ordered,
                self.material_events(project, BTreeMap::new(), Err(())),
            )
        });
        for event in events {
            self.emit(state, event);
        }
    }

    fn material_events(
        &self,
        project: &ProjectId,
        previous: BTreeMap<String, Published>,
        read: Result<ChangeCardBatch, ()>,
    ) -> Vec<BoardSummaryEvent> {
        let Ok(mut projects) = self.projects.lock() else {
            return Vec::new();
        };
        let entry = projects.entry(project.as_str().to_owned()).or_default();
        compare(entry, project, previous, read)
    }
}

fn compare(
    entry: &mut ProjectSummaries,
    project: &ProjectId,
    previous: BTreeMap<String, Published>,
    read: Result<ChangeCardBatch, ()>,
) -> Vec<BoardSummaryEvent> {
    let mut events = Vec::new();
    match read {
        Ok(batch) => {
            for item in batch.items {
                let id = item.change.id.as_str();
                let known = entry.baseline.get(id);
                if known
                    .and_then(|known| known.change.as_ref())
                    .is_some_and(|change| change.revision > item.change.revision)
                {
                    continue;
                }
                let mut published = published_summary(&item);
                let prior = previous.get(id);
                let prior_change = prior.and_then(|known| known.change.as_ref());
                let membership = prior_change.map(|old| &old.membership)
                    != published.change.as_ref().map(|change| &change.membership);
                let changed = prior_change != published.change.as_ref();
                if changed {
                    entry.revision = entry.revision.saturating_add(1);
                    events.push(BoardSummaryEvent {
                        project_id: project.as_str().to_owned(),
                        revision: entry.revision,
                        change_id: Some(id.to_owned()),
                        membership,
                        metadata: false,
                        total: prior_change.is_none(),
                        previous_stage: prior_change.and_then(|old| stage_name(old.stage)),
                        summary: Some(item.clone()),
                        work_round: None,
                        removed: false,
                        unresolved: false,
                    });
                }
                published.work_round = known
                    .and_then(|known| known.work_round.clone())
                    .or(published.work_round);
                remember(entry, id, published);
            }
            let gone: BTreeSet<String> = batch
                .missing
                .iter()
                .map(|id| id.as_str().to_owned())
                .collect();
            for id in gone {
                let previous_stage = previous
                    .get(&id)
                    .and_then(|old| old.change.as_ref())
                    .and_then(|old| stage_name(old.stage));
                entry.revision = entry.revision.saturating_add(1);
                events.push(BoardSummaryEvent {
                    project_id: project.as_str().to_owned(),
                    revision: entry.revision,
                    change_id: Some(id.clone()),
                    membership: true,
                    metadata: false,
                    total: true,
                    previous_stage,
                    summary: None,
                    work_round: None,
                    removed: true,
                    unresolved: false,
                });
                forget(entry, &id);
            }
        }
        Err(()) => {
            entry.revision = entry.revision.saturating_add(1);
            events.push(BoardSummaryEvent {
                project_id: project.as_str().to_owned(),
                revision: entry.revision,
                change_id: None,
                membership: true,
                metadata: false,
                total: true,
                previous_stage: None,
                summary: None,
                work_round: None,
                removed: false,
                unresolved: true,
            });
        }
    }
    events
}

fn compare_work_round(
    entry: &mut ProjectSummaries,
    project: &ProjectId,
    change: &ChangeId,
    observation: WorkRoundCardObservation,
) -> Option<BoardSummaryEvent> {
    let mut known = entry
        .baseline
        .get(change.as_str())
        .cloned()
        .unwrap_or_default();
    if known.work_round.as_ref() == Some(&observation) {
        return None;
    }
    entry.revision = entry.revision.saturating_add(1);
    known.work_round = Some(observation.clone());
    remember(entry, change.as_str(), known);
    Some(BoardSummaryEvent {
        project_id: project.as_str().to_owned(),
        revision: entry.revision,
        change_id: Some(change.as_str().to_owned()),
        membership: false,
        metadata: false,
        total: false,
        previous_stage: None,
        summary: None,
        work_round: Some(observation),
        removed: false,
        unresolved: false,
    })
}

fn read_summaries(
    state: &RegistryState,
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    ids: &[ChangeId],
) -> Result<ChangeCardBatch, sdable_core::error::ErrorInput> {
    let mut batch = ChangeCardBatch::default();
    for chunk in ids.chunks(SUMMARY_BATCH_LIMIT) {
        let part = crate::commands::change_query::read_cards_in(state, repository, project, chunk)?;
        batch.items.extend(part.items);
        batch.missing.extend(part.missing);
    }
    Ok(batch)
}

fn published_summary(item: &ChangeCard) -> Published {
    let change_fingerprint =
        serde_json::to_string(&(&item.change, &item.initiative)).unwrap_or_default();
    let membership = serde_json::to_string(&(
        &item.change.id,
        &item.change.project_id,
        item.change.stage,
        item.change.created_at_ms,
        item.change.stage_entered_at_ms,
    ))
    .unwrap_or_default();
    Published {
        change: Some(PublishedChange {
            fingerprint: change_fingerprint,
            membership,
            revision: item.change.revision,
            stage: item.change.stage,
        }),
        work_round: item
            .work_round
            .clone()
            .map(|status| WorkRoundCardObservation {
                change_revision: item.change.revision,
                status,
            }),
    }
}

fn stage_name(stage: sdable_core::authority::Stage) -> Option<String> {
    serde_json::to_value(stage)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
}

fn seed_baseline(entry: &mut ProjectSummaries, items: &[ChangeCard]) -> bool {
    let mut inserted = false;
    for item in items {
        let id = item.change.id.as_str();
        let known = entry.baseline.get(id);
        if known.is_some_and(|known| known.change.is_some()) {
            continue;
        }
        let mut published = published_summary(item);
        published.work_round = known
            .and_then(|known| known.work_round.clone())
            .or(published.work_round);
        remember(entry, id, published);
        inserted = true;
    }
    inserted
}

fn capture_published(entry: &ProjectSummaries, ids: &[ChangeId]) -> BTreeMap<String, Published> {
    ids.iter()
        .filter_map(|id| {
            entry
                .baseline
                .get(id.as_str())
                .filter(|known| known.change.is_some())
                .map(|published| (id.as_str().to_owned(), published.clone()))
        })
        .collect()
}

fn remember(entry: &mut ProjectSummaries, id: &str, published: Published) {
    if !entry.baseline.contains_key(id) {
        entry.order.push_back(id.to_owned());
        while entry.baseline.len() >= BASELINE_LIMIT {
            let Some(oldest) = entry.order.pop_front() else {
                break;
            };
            if oldest != id {
                entry.baseline.remove(&oldest);
            }
        }
    }
    entry.baseline.insert(id.to_owned(), published);
}

fn forget(entry: &mut ProjectSummaries, id: &str) {
    entry.baseline.remove(id);
    entry.order.retain(|candidate| candidate != id);
}

#[cfg(test)]
mod tests;
