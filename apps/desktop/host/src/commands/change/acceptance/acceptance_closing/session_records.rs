use super::*;
use sdable_core::{
    action::{ActionStep, ActionStepStatus},
    error::ErrorScope,
    session::SessionId,
};

pub(super) fn save(
    owner: &mut control_plane::managed_execution::ManagedExecution<'_>,
    change_controller: &ChangeController,
    controller: &Arc<agent_runtime::SessionController>,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    checked: &[SessionId],
    closing: Option<&sdable_core::acceptance::AcceptClosing>,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
    invalidate: impl FnOnce(),
) -> Result<(), ErrorInput> {
    owner.refresh_accept_receipt()?;
    let historical = super::super::acceptance_execution::read_authority(
        change_controller,
        project,
        |authority| {
            let progress = authority
                .accept_progress(change)?
                .ok_or("Accept progress is missing")?;
            historical_records(authority, project, change, &progress.command_id)
        },
    )?;
    let controller = Arc::clone(controller);
    let project = project.clone();
    let change = change.clone();
    let checked = checked.to_vec();
    let closing = closing.cloned();
    let permit = permit.cloned();
    let unconfirmed = checked
        .iter()
        .filter(|id| {
            super::super::session_context::is_close_unconfirmed(&controller, id, closing.as_ref())
        })
        .count();
    let checked_count = checked.len();
    let (result, projection_errors) = owner.domain_progress(|producer| async move {
        const KEY: &str = "acceptSessionRecords";
        producer
            .admit_children(
                "stopChangeSessions",
                vec![ActionStep {
                    key: KEY.into(),
                    label: Some("保存会话关闭结果".into()),
                    ..Default::default()
                }],
            )
            .await
            .map_err(|e| ErrorScope::named("acceptFailed").capture(e))?;
        producer.observe(
            KEY,
            ActionStepStatus::Active,
            Some(format!("本轮检查 {} 个会话", checked.len())),
            None,
        );
        let started = std::time::Instant::now();
        let result = control_plane::blocking::run("Accept Session close result batch", move || {
            super::super::session_context::settle_closed_sessions(
                &controller,
                &project,
                &change,
                &checked,
                closing.as_ref(),
                permit.as_ref(),
            )
        })
        .await;
        match result {
            Ok(batch) => {
                producer.observe(
                    KEY,
                    ActionStepStatus::Completed,
                    Some(format!(
                        "{}{}",
                        batch.detail(started.elapsed()),
                        historical_detail(&historical, Some(&batch))
                    )),
                    None,
                );
                Ok(!batch.updated.is_empty())
            }
            Err(error) => {
                let error = ErrorScope::named("acceptFailed").capture(error);
                producer.observe(
                    KEY,
                    ActionStepStatus::Failed,
                    Some(format!(
                        "{}{}",
                        failure_detail(checked_count, unconfirmed, started.elapsed()),
                        historical_detail(&historical, None)
                    )),
                    Some(error.clone()),
                );
                Err(error)
            }
        }
    });
    if result.as_ref().is_ok_and(|changed| *changed) {
        invalidate();
    }
    let mut result = result.map(|_| ()).map_err(ErrorInput::from);
    for error in projection_errors {
        result = combine(result, Err(error));
    }
    result
}

#[derive(Debug)]
struct HistoricalRecord {
    action: sdable_core::action::ActionExecutionId,
    step: ActionStep,
}

fn historical_records(
    authority: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    accept_command: &str,
) -> Result<Vec<HistoricalRecord>, ErrorInput> {
    Ok(authority
        .actions_for_accept(project, change, accept_command)?
        .into_iter()
        .filter(|action| {
            action.kind == sdable_core::action::ActionKey::AcceptChange
                && action.change_id.as_ref() == Some(change)
                && action
                    .accept_command_id()
                    .is_none_or(|command| command == accept_command)
        })
        .flat_map(|action| {
            action
                .steps
                .into_iter()
                .filter(|step| step.key.starts_with("acceptSessionRecord:"))
                .map(move |step| HistoricalRecord {
                    action: action.id.clone(),
                    step,
                })
        })
        .collect())
}

fn historical_detail(
    records: &[HistoricalRecord],
    batch: Option<&super::super::session_context::ClosingBatch>,
) -> String {
    let mut detail = String::new();
    for record in records {
        if matches!(
            record.step.status,
            ActionStepStatus::Completed | ActionStepStatus::Skipped
        ) {
            continue;
        }
        let id = record
            .step
            .key
            .strip_prefix("acceptSessionRecord:")
            .expect("filtered");
        let outcome = match batch {
            Some(batch) if batch.updated.iter().any(|saved| saved.as_str() == id) => {
                "本次批量已保存，原剩余保存责任已结算"
            }
            Some(batch) if batch.unchanged.iter().any(|saved| saved.as_str() == id) => {
                "本次回读无需更新，原剩余保存责任已结算"
            }
            Some(_) => "本次未确认关闭，原剩余保存责任未结算",
            None => "本次保存结果未知，原剩余保存责任未结算",
        };
        detail.push_str(&format!(
            "；原记录 {}/{}（原状态 {:?}）：{outcome}；历史状态、时间和诊断不改写",
            record.action.as_str(),
            record.step.key,
            record.step.status
        ));
    }
    detail
}

fn failure_detail(checked: usize, unconfirmed: usize, elapsed: Duration) -> String {
    format!(
        "本轮检查范围 {checked} 个会话；保存前未确认关闭 {unconfirmed}；实际更新未知；无需更新未知；批次数据库工作用时 {} ms（不含进度接纳与结果发布）；失败范围与阶段见诊断",
        elapsed.as_millis()
    )
}

#[cfg(test)]
mod tests;
