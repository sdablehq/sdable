use super::*;
use sdable_core::acceptance::{AcceptPreflight, AcceptPreflightBlocker as B};
use sdable_core::checks::{CheckConclusion as C, CheckItem, CheckReason, CheckState as S};

pub(super) const ITEMS: &[(&str, &str, &[B])] = &[
    ("runtime", "运行时一致性", &[B::RuntimeInconsistent]),
    ("stage", "验收阶段", &[B::NotReady, B::AcceptInProgress]),
    ("definition", "冻结 Definition", &[B::NoFrozenDefinition]),
    (
        "attempt",
        "绑定 Attempt",
        &[B::NoAttempt, B::AttemptNotBound],
    ),
    (
        "candidate",
        "已封存 Candidate",
        &[B::CandidateBasisMissing, B::CandidateNotSealed],
    ),
    ("review", "当前材料 Review", &[B::ReviewNotApplicable]),
    (
        "worktree",
        "执行工作区",
        &[B::WorktreeMissing, B::WorktreeConflict],
    ),
    (
        "destination",
        "目标工作区",
        &[
            B::DestinationNotCheckedOut,
            B::DestinationDirty,
            B::DestinationConflict,
        ],
    ),
    (
        "destinationBasis",
        "目标基础变化",
        &[B::DestinationAdvanced],
    ),
    (
        "openSpecRuntime",
        "OpenSpec 工具",
        &[B::OpenSpecUnavailable],
    ),
    ("openSpecValidation", "OpenSpec 内容", &[B::OpenSpecInvalid]),
    ("writer", "共享写入所有权", &[B::WriterBusy]),
    (
        "acceptanceBasis",
        "精确验收依据",
        &[B::AcceptanceBasisChanged],
    ),
];

pub(super) fn item(id: &str, state: S) -> CheckItem {
    CheckItem {
        id: id.into(),
        title: ITEMS
            .iter()
            .find(|item| item.0 == id)
            .map(|item| item.1)
            .unwrap_or(id)
            .into(),
        state,
    }
}
pub(super) fn reason(code: &str, message: &str) -> CheckReason {
    CheckReason::new(code, message)
}
pub(super) fn settled(id: &str, conclusion: C) -> CheckItem {
    item(id, S::Settled { conclusion })
}
pub(super) fn skipped(id: &str, code: &str, message: &str, dependencies: &[&str]) -> CheckItem {
    item(
        id,
        S::NotRun {
            reason: reason(code, message),
            dependencies: dependencies.iter().map(|s| (*s).into()).collect(),
        },
    )
}
pub(super) fn failed(id: &str, error: ErrorInput) -> CheckItem {
    if let Some(detail) = crate::git::GitMaterialError::material_change(&error) {
        return settled(id, C::Blocked { reason: reason("gitMaterialChanged", detail) });
    }
    let title = ITEMS
        .iter()
        .find(|item| item.0 == id)
        .map(|item| item.1)
        .unwrap_or(id);
    crate::check_projection::failed(id, title, "preflight_accept", error)
}
pub(super) fn probe<T>(
    items: &mut Vec<CheckItem>,
    id: &str,
    result: Result<T, ErrorInput>,
) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            items.push(failed(id, error));
            None
        }
    }
}

pub(super) fn complete(result: &mut AcceptPreflight) {
    for &(id, _, blockers) in ITEMS {
        if result.checks.iter().any(|item| item.id == id) {
            continue;
        }
        let observed = blockers
            .iter()
            .filter(|blocker| result.blockers.contains(blocker))
            .collect::<Vec<_>>();
        if !observed.is_empty() {
            result.checks.push(settled(
                id,
                C::Blocked {
                    reason: reason(
                        &serde_json::to_value(observed[0])
                            .unwrap()
                            .as_str()
                            .unwrap()
                            .to_owned(),
                        &observed
                            .iter()
                            .map(|b| format!("{b:?}"))
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                },
            ));
            continue;
        }
        let unavailable = match id {
            "review" => result.acceptance_basis.is_none(),
            "worktree" => result.worktree_observation.is_none(),
            "destination" | "destinationBasis" => result.destination_observation.is_none(),
            "openSpecValidation" => result.openspec_validation.is_none(),
            "definition" => result.destination_ref.is_none(),
            "attempt" => result.attempt_id.is_none(),
            "candidate" => result.candidate_basis.is_none() || result.attempt_id.is_none(),
            "acceptanceBasis" => result.acceptance_basis.is_none(),
            _ => false,
        };
        if unavailable {
            result.checks.push(skipped(
                id,
                "prerequisiteUnavailable",
                "检查所需前置依据不可用",
                match id {
                    "review" => &["candidate", "worktree"],
                    "candidate" => &["attempt"],
                    "destinationBasis" => &["definition", "destination", "worktree"],
                    "acceptanceBasis" => &["review", "candidate"],
                    "worktree" => &["attempt"],
                    "openSpecValidation" => &["worktree", "openSpecRuntime"],
                    _ => &[],
                },
            ));
        } else {
            result.checks.push(settled(id, C::Passed));
        }
    }
    result.checks.sort_by_key(|item| {
        ITEMS
            .iter()
            .position(|entry| entry.0 == item.id)
            .unwrap_or(ITEMS.len())
    });
}

pub(in crate::commands) fn require_observed(result: &AcceptPreflight) -> Result<(), ErrorInput> {
    let mut errors = Vec::new();
    for item in &result.checks {
        if let S::Settled {
            conclusion: C::Failed { error },
        } = &item.state
        {
            let code = serde_json::from_value(serde_json::json!(error.code))
                .map_err(ErrorInput::source)?;
            errors.push(ErrorInput::from(
                sdable_core::error::ScopedError::from_diagnostics(
                    code,
                    error.data.clone(),
                    error.message.clone(),
                ),
            ));
        }
    }
    if !errors.is_empty() {
        return Err(ErrorInput::combined("Accept observations failed", errors));
    }
    if let Some(reason) = result.checks.iter().find_map(|item| match &item.state {
        S::Settled { conclusion: C::Blocked { reason } } if reason.code == "gitMaterialChanged" => Some(reason),
        _ => None,
    }) {
        return Err(ErrorInput::source(crate::git::GitMaterialError::BasisChanged(reason.message.clone())));
    }
    Ok(())
}

pub(super) fn has_failures(items: &[CheckItem]) -> bool {
    items.iter().any(|item| {
        matches!(
            item.state,
            S::Settled {
                conclusion: C::Failed { .. }
            }
        ) || matches!(&item.state, S::Settled { conclusion: C::Blocked { reason } } if reason.code == "gitMaterialChanged")
    })
}

pub(super) fn skip_completed_material(checks: &mut Vec<CheckItem>, destination_complete: bool) {
    for id in ["candidate", "review", "worktree", "openSpecValidation"] {
        checks.push(skipped(
            id,
            "receiptBasisRetained",
            "当前恢复分支沿用回执中的材料依据，不重新探测材料",
            &[],
        ));
    }
    checks.push(settled(
        "openSpecRuntime",
        C::NotApplicable {
            reason: reason(
                "receiptBasisRetained",
                "恢复剩余效果不需要再次判断 OpenSpec 工具资格",
            ),
        },
    ));
    if destination_complete {
        for id in ["destination", "destinationBasis"] {
            checks.push(skipped(
                id,
                "effectsAlreadySettled",
                "目标效果已完成，不重新观察或判断目标材料",
                &[],
            ));
        }
    }
}

pub(super) fn observed_runtime(healthy: bool) -> CheckItem {
    settled(
        "runtime",
        if healthy {
            C::Passed
        } else {
            C::Blocked {
                reason: reason("runtimeInconsistent", "运行时一致性检查未通过"),
            }
        },
    )
}
pub(super) fn observed_writer(holder: Option<&str>) -> CheckItem {
    settled(
        "writer",
        match holder {
            None => C::Passed,
            Some(holder) => {
                let mut detail = reason("writerBusy", "共享写入所有权正在使用");
                detail
                    .details
                    .push(sdable_core::checks::CheckDetail::Comparison {
                        label: "writerHolder".into(),
                        expected: "unoccupied".into(),
                        actual: holder.into(),
                    });
                C::Blocked { reason: detail }
            }
        },
    )
}
