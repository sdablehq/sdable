use super::*;
use crate::workspace_metrics::{Metrics, Snapshot, machine};
use sdable_core::authority::{AttemptId, AttemptState};
use serde_json::{Value, json};
use std::time::Instant;

#[tauri::command(root = "crate")]
pub async fn read_machine_load(
    state: State<'_, RegistryState>,
) -> Result<Value, crate::response::CommandError> {
    crate::command_error_scope!("internalCommandFailed", async {
        let app = state.app_handle.clone();
        control_plane::blocking::run("Machine resources", move || {
            let state = app.state::<RegistryState>();
            let roots = state
                .registry
                .lock()?
                .projects()
                .iter()
                .map(|p| (p.id.clone(), p.source_path.clone()))
                .collect::<Vec<_>>();
            let mut paths = Vec::new();
            for (id, source) in roots {
                if ensure_registered_project(&state, &id).is_err() {
                    continue;
                }
                paths.push(source.clone());
                if let Ok(attempts) = state
                    .change
                    .authority
                    .read_owned(&id, |a| Ok(a.attempts_for_project(&id)?))
                {
                    for a in attempts {
                        if a.project_id == id
                            && a.state == AttemptState::Bound
                            && let Some(workspace) = a.workspace_id
                            && let Ok(path) =
                                crate::git::workspace_path(&source, workspace.as_str())
                        {
                            paths.push(path);
                        }
                    }
                }
            }
            machine::load(
                state
                    .management_root
                    .parent()
                    .unwrap_or(&state.management_root),
                paths,
            )
        })
        .await
    })
}

type ReadOwner = Box<dyn FnOnce(&Snapshot) -> Result<Option<Metrics>, ErrorInput> + Send>;
struct Work {
    project: ProjectId,
    attempt: AttemptId,
    info: Value,
    read: Option<ReadOwner>,
    _usage: Option<Arc<control_plane::resource_access::ResourceUse>>,
}

fn request(project: &ProjectId, attempt: &AttemptId) -> Value {
    json!({"projectId":project.as_str(),"attemptId":attempt.as_str()})
}

#[track_caller]
fn attach_sample(error: ErrorInput, requests: &[Value], stage: &str) -> ErrorInput {
    let mut failure = crate::response::transport_error(
        sdable_core::error::ErrorScope::named("internalCommandFailed"),
        error,
    );
    failure.context["resourceMetricsRequests"] = json!(requests);
    if failure.context.get("processSample").is_none() {
        let caller = std::panic::Location::caller();
        failure.context["processSample"] = json!({"stage":stage,"location":{
            "file":caller.file(),"module":module_path!(),"line":caller.line(),"column":caller.column()
        }});
    }
    failure.into()
}

fn owner_error(project: &ProjectId, attempt: &AttemptId, error: ErrorInput) -> Value {
    let mut failure = crate::response::transport_error(
        sdable_core::error::ErrorScope::named("get_attempt_resource_metrics"),
        error,
    );
    failure.context["resourceMetricsRequest"] = request(project, attempt);
    crate::response::diagnostic("get_attempt_resource_metrics", failure)
}

fn problem(project: &ProjectId, error: ErrorInput) -> Value {
    json!({"project":project.as_str(),"failure":crate::response::diagnostic("internalCommandFailed",error)})
}
fn inventory(state: &RegistryState, only: bool) -> Result<(Vec<Work>, Vec<Value>), ErrorInput> {
    let mut works = Vec::new();
    let mut failures = Vec::new();
    let projects = state
        .registry
        .lock()?
        .projects()
        .iter()
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect::<Vec<_>>();
    for (project, name) in projects {
        if ensure_registered_project(state, &project).is_err() {
            continue;
        }
        let attempts = state.change.authority.read_owned(&project, |authority| {
            authority
                .attempts_for_project(&project)?
                .into_iter()
                .filter(|a| a.project_id == project && a.state == AttemptState::Bound)
                .map(|a| Ok((authority.change_title(&project, &a.change_id)?, a)))
                .collect::<Result<Vec<_>, ErrorInput>>()
        });
        let attempts = match attempts {
            Ok(list) => list,
            Err(error) => {
                failures.push(problem(&project, error));
                continue;
            }
        };
        for (title, a) in attempts {
            let attempt = a.id;
            let mut info = json!({"kind":"preview","project":project.as_str(),"projectName":name,
                "change":a.change_id.as_str(),"title":title,"attempt":attempt.as_str(),"workspace":a.workspace_id});
            if only {
                works.push(Work {
                    project: project.clone(),
                    attempt,
                    info,
                    read: None,
                    _usage: None,
                });
                continue;
            }
            let observed = (|| -> Result<_, ErrorInput> {
                let Some(usage) = state.runtime.observe_resources(&project, &attempt)? else {
                    return Ok(None);
                };
                if !runtime_observation_available(state, &project, &attempt, false)? {
                    return Ok(None);
                }
                let root = state
                    .project_preview_runtime(&project)
                    .map_err(ErrorInput::message)?;
                let read: ReadOwner = Box::new(crate::workspace_tilt::workload_owners(
                    &root, &project, &attempt,
                ));
                Ok(Some((Arc::new(usage), read)))
            })();
            let (usage, read) = match observed {
                Ok(Some((usage, read))) => (Some(usage), Some(read)),
                Ok(None) => {
                    info["partial"] = json!(true);
                    (None, None)
                }
                Err(error) => {
                    info["diagnostics"] = json!([owner_error(&project, &attempt, error)]);
                    info["partial"] = json!(true);
                    (None, None)
                }
            };
            works.push(Work {
                project: project.clone(),
                attempt,
                info,
                read,
                _usage: usage,
            });
        }
    }
    Ok((works, failures))
}

static SWEEP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
#[tauri::command(root = "crate")]
pub async fn read_resource_overview(
    inventory_only: bool,
    state: State<'_, RegistryState>,
) -> Result<Value, crate::response::CommandError> {
    crate::command_error_scope!("internalCommandFailed", async {
        if inventory_only {
            let app = state.app_handle.clone();
            return control_plane::blocking::run("Work inventory",move||{
                let state=app.state::<RegistryState>();
                let (works,mut problems)=inventory(&state,true)?;
                let mut groups=works.into_iter().map(|w|w.info).collect::<Vec<_>>();
                match state.sessions.resource_roots() {
                    Ok(roots)=>for (generation,owner,_,_) in roots{
                        let mut group=json!({"kind":"agent","generation":generation});
                        if let Some((project,id))=owner{ group["project"]=json!(project); group["session"]=json!(id); }
                        groups.push(group);
                    }
                    Err(error)=>problems.push(json!({"failure":crate::response::diagnostic("internalCommandFailed",error)}))
                }
                Ok(json!({"groups":groups,"problems":problems}))
            }).await;
        }
        let _guard = SWEEP.lock().await;
        let start = Instant::now();
        let app = state.app_handle.clone();
        let (works, mut problems, agents, births, requests) =
            control_plane::blocking::run("Resource inventory", move || {
                let state = app.state::<RegistryState>();
                let (works, failures) = inventory(&state, false)?;
                let requests = works
                    .iter()
                    .filter(|w| w.read.is_some())
                    .map(|w| request(&w.project, &w.attempt))
                    .collect::<Vec<_>>();
                Ok((
                    works,
                    failures,
                    state.sessions.resource_roots(),
                    machine::births().map_err(|e| attach_sample(e, &requests, "identityBefore"))?,
                    requests,
                ))
            })
            .await?;
        let sample = machine::capture()
            .await
            .map_err(|e| attach_sample(e, &requests, "processSnapshot"))?;
        let app = state.app_handle.clone();
        control_plane::blocking::run("Resource attribution", move || {
            let state = app.state::<RegistryState>();
            let mut census = machine::Census::new(&sample, births)
                .map_err(|e| attach_sample(e, &requests, "identityAfter"))?;
            let mut groups = Vec::new();
            for mut work in works {
                if let Some(read) = work.read {
                    match read(&sample).and_then(|metrics| {
                        if runtime_observation_available(
                            &state,
                            &work.project,
                            &work.attempt,
                            false,
                        )? {
                            Ok(metrics)
                        } else {
                            Err("Runtime observation no longer available".into())
                        }
                    }) {
                        Ok(Some(metrics)) => {
                            work.info["generation"] = json!(metrics.generation);
                            work.info["partial"] = json!(!metrics.diagnostics.is_empty());
                            work.info["diagnostics"] = json!(metrics.diagnostics);
                            census.claim(groups.len(), &metrics);
                        }
                        Ok(None) => {}
                        Err(error) => {
                            work.info["diagnostics"] =
                                json!([owner_error(&work.project, &work.attempt, error)]);
                            work.info["partial"] = json!(true);
                        }
                    }
                }
                groups.push(work.info);
            }
            let mut failures = groups.iter().filter(|g| g["partial"] == true).count();
            match (agents, state.sessions.resource_roots()) {
                (Ok(before), Ok(after)) => {
                    for agent in before {
                        if !after.contains(&agent) {
                            failures += 1;
                            continue;
                        }
                        let (generation, owner, pid, birth) = agent;
                        let measured = census.agent(groups.len(), pid, birth);
                        let mut group =
                            json!({"kind":"agent","generation":generation,"partial":!measured});
                        if let Some((project, id)) = owner {
                            group["project"] = json!(project);
                            group["session"] = json!(id);
                        }
                        groups.push(group);
                    }
                }
                (Err(error), _) | (_, Err(error)) => problems.push(
                    json!({"failure":crate::response::diagnostic("internalCommandFailed",error)}),
                ),
            }
            let mut result = census
                .report(groups)
                .map_err(|e| attach_sample(e, &requests, "processReport"))?;
            result["failures"] = json!(failures + problems.len());
            result["problems"] = json!(problems);
            result["duration"] = json!(start.elapsed().as_millis());
            result["logical"] = crate::runtime_log::observed_bytes();
            Ok(result)
        })
        .await
    })
}
