use super::*;
use crate::session_context::WorkspaceContextObservation;

const HANDOFF_INDEX_LIMIT: usize = 20;

impl AgentContextAssembly {
    pub(super) fn add_rework_materials(
        &mut self,
        facts: &SessionContextEnvelope,
    ) -> Result<(), String> {
        let Some(rework) = &facts.rework_context else {
            return Ok(());
        };
        let revision = rework.submitted_review.revision.to_string();
        for (kind, value) in [
            (
                "reworkFeedback",
                serde_json::to_value(&rework.submitted_review),
            ),
            ("reworkReady", serde_json::to_value(&rework.original_ready)),
            (
                "reworkReview",
                rework
                    .original_review
                    .as_ref()
                    .map(review_material)
                    .transpose()
                    .map(|value| value.unwrap_or(Value::Null)),
            ),
            (
                "reworkCandidate",
                serde_json::to_value(&rework.original_candidate),
            ),
        ] {
            let value = value.map_err(|error| error.to_string())?;
            if !value.is_null() {
                self.add(
                    MaterialSource {
                        kind: kind.into(),
                        key: revision.clone(),
                        path: String::new(),
                    },
                    value.to_string(),
                );
            }
        }
        Ok(())
    }

    pub(super) fn rework_projection(
        &self,
        facts: &SessionContextEnvelope,
    ) -> Result<Option<Value>, String> {
        let Some(rework) = &facts.rework_context else {
            return Ok(None);
        };
        let ready = rework.original_ready.as_ref().map(|source| {
            json!({
                "requestId": source.receipt.request_id,
                "executionId": source.receipt.execution_id,
                "changeRevision": source.change_revision,
                "createdAtMs": source.receipt.created_at_ms,
                "completedAtMs": source.receipt.updated_at_ms,
                "candidateBasis": rework.submitted_review.candidate_basis,
                "executionResult": self.rework_execution_projection(&source.execution),
            })
        });
        let sealed_review = rework
            .original_candidate
            .as_ref()
            .and_then(|c| c.review_basis.as_ref());
        let (verdicts, verdict_source) = match rework
            .original_review
            .as_ref()
            .and_then(|r| r.result.as_ref())
        {
            Some(result) => (Some(result), "originalReview"),
            None => (
                sealed_review.map(|review| &review.result),
                "sealedCandidateRecord",
            ),
        };
        let mut executions = rework.executions.iter().collect::<Vec<_>>();
        executions.sort_by_key(|e| std::cmp::Reverse(e.started_at_ms));
        let execution_count = executions.len();
        executions.truncate(HANDOFF_INDEX_LIMIT);
        let executions = executions
            .into_iter()
            .map(|execution| self.rework_execution_projection(execution))
            .collect::<Vec<_>>();
        Ok(Some(json!({
            "kind": "committedRework",
            "feedback": {
                "status": if rework.submitted_review.comments.is_empty() { "submittedWithoutComments" } else { "submitted" },
                "record": rework.submitted_review,
                "recordedAtMs": null,
                "timeNote": "已有意见记录未保存提交时间；revision 和原 Ready 来源保持原值。"
            },
            "originalReady": ready,
            "previousReview": {
                "status": if verdicts.is_some() { "recorded" } else { "unavailable" },
                "source": verdict_source,
                "reviewSessionId": rework.original_review.as_ref().map(|r| &r.session_id).or_else(|| sealed_review.map(|r| &r.review_session_id)),
                "result": verdicts,
                "failure": rework.original_review.as_ref().and_then(|r| r.failure.as_ref()),
                "failureDiagnostic": rework.original_review.as_ref().and_then(|r| r.failure_diagnostic.as_ref()),
                "summaryNote": "summary 为 null 表示原作者未提供摘要；原理由按原文保留。历史结论不自动证明当前有效。"
            },
            "confirmedTarget": {
                "contextPath": "/change",
                "instruction": "本输入 change 中的 Description 与全部 Requirement/Scenario 是当前已确认目标；执行范围由 scope、当前指令和工具权限决定。返工意见不自行修改冻结承诺。"
            },
            "executionResults": {
                "items": executions,
                "total": execution_count,
                "omitted": execution_count.saturating_sub(HANDOFF_INDEX_LIMIT),
                "note": if execution_count == 0 { "没有已记录的执行结果；这不表示工作未完成。" } else { "这里呈现持久回执的身份、状态和原结果理由。resultSummaryStatus 为 notRecorded 表示原回执没有结果载荷，不证明原生命令未执行；先核实结果未知的操作再决定是否重试。完整结果、步骤和输出按 original 的精确 ref/version 读取；original 为 null 表示本次上下文没有该材料入口。" }
            },
            "currentScene": {
                "workspace": facts.workspace,
                "git": facts.workspace_observation.as_ref().map(workspace_projection),
                "gitStatus": if facts.workspace_material_change.is_some() { "basisChanged" } else if facts.workspace_observation.is_some() { "observed" } else { "unavailable" },
                "gitMaterialChange": facts.workspace_material_change.as_deref().map(workspace_material_change),
                "previewContextPath": "/previewContext",
                "previewNote": "previewContext 来自 Host 已记录的状态与限制；没有启动、重启或重新探测 Preview，未记录的原观察时间保持未知。"
            },
            "materials": {
                "definition": self.rework_material_index(&["recordedDefinition", "proposedChange"]),
                "evidence": self.rework_material_index(&["evidence", "evidenceBinding"]),
                "captures": self.rework_material_index(&["previewCapture"]),
                "history": self.rework_material_index(&["executionResult", "reworkFeedback", "reworkReady", "reworkReview", "reworkCandidate"]),
            },
            "limitations": rework.limitations,
        })))
    }

    fn rework_execution_projection(
        &self,
        execution: &crate::rework_context::ReworkExecution,
    ) -> Value {
        let original = self.materials.values().find_map(|(entry, _)| {
            entry
                .sources
                .iter()
                .any(|source| {
                    source.kind == "executionResult"
                        && source.key == execution.execution_id.as_str()
                })
                .then_some(entry)
        });
        json!({
            "executionId": execution.execution_id, "kind": execution.kind,
            "attemptId": execution.attempt_id, "sessionId": execution.session_id,
            "status": execution.status, "objective": execution.objective,
            "trigger": execution.trigger, "supersedesExecutionId": execution.supersedes_execution_id,
            "materialBasis": execution.material_basis, "resultReason": execution.result_reason,
            "errorCode": execution.error_code, "blocker": execution.blocker,
            "resultSourceTurnId": execution.result_source_turn_id,
            "startedAtMs": execution.started_at_ms, "updatedAtMs": execution.updated_at_ms,
            "revision": execution.revision,
            "resultSummaryStatus": if execution.result_summary.is_some() { "recorded" } else { "notRecorded" },
            "original": original,
        })
    }

    fn rework_material_index(&self, kinds: &[&str]) -> Value {
        let entries = self
            .materials
            .values()
            .filter(|(entry, _)| {
                entry
                    .sources
                    .iter()
                    .any(|source| kinds.contains(&source.kind.as_str()))
            })
            .collect::<Vec<_>>();
        let items = entries.iter().take(HANDOFF_INDEX_LIMIT).map(|(entry, content)| {
            let metadata = content.as_deref().and_then(|content| serde_json::from_str::<Value>(content).ok());
            let mut item = json!(entry);
            item["summary"] = metadata.as_ref().and_then(|v| v.get("summary")).cloned().unwrap_or(Value::Null);
            if let Some(metadata) = metadata {
                for key in ["source", "observerSession", "sourceActionExecution", "attemptId"] {
                    if let Some(value) = metadata.get(key) { item[key] = value.clone(); }
                }
                if let Some(capture) = metadata.get("capture") {
                    item["capture"] = json!({"id":capture["id"], "createdAtMs":capture["createdAtMs"], "verificationBasis":capture["verificationBasis"]});
                }
            }
            item
        }).collect::<Vec<_>>();
        json!({
            "items": items,
            "total": entries.len(),
            "omitted": entries.len().saturating_sub(HANDOFF_INDEX_LIMIT),
            "status": if entries.is_empty() { "noRecords" } else { "available" },
            "fullIndex": {"tool":"sdable_read_context_batch", "arguments":{"operation":"index"}, "instruction":"完整目录按返回的 version、nextOffset 续读；材料按此处精确 ref/version 读取。"},
        })
    }
}

fn review_material(
    review: &crate::rework_context::ReworkReview,
) -> Result<Value, serde_json::Error> {
    let input = &review.input;
    let evidence = input
        .evidence
        .iter()
        .map(evidence_material)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({
        "sessionId":review.session_id, "executionId":review.execution_id,
        "readyRequestId":review.ready_request_id, "policyDigest":review.policy_digest,
        "input":{
            "humanReview":input.human_review, "projectId":input.project_id,
            "changeId":input.change_id, "attemptId":input.attempt_id,
            "materialBasis":input.material_basis, "requirements":input.requirements,
            "frozenDefinitionRevision":input.frozen_definition_revision,
            "evidence":evidence, "bindings":input.bindings, "previewContext":input.preview_context
        },
        "result":review.result, "failure":review.failure, "failureDiagnostic":review.failure_diagnostic
    }))
}

pub(super) fn workspace_material_change(detail: &str) -> Value {
    json!({
        "reason": "basisChanged", "detail": detail,
        "instruction": "The Git workspace changed during the read. Read context again for the current workspace observation. Use the returned ref and version for other materials.",
    })
}

fn workspace_projection(observation: &WorkspaceContextObservation) -> Value {
    let paths = |values: &[std::path::PathBuf]| {
        json!({
            "items": values.iter().take(HANDOFF_INDEX_LIMIT).collect::<Vec<_>>(),
            "total": values.len(), "omitted": values.len().saturating_sub(HANDOFF_INDEX_LIMIT),
        })
    };
    json!({
        "observedAtMs": observation.observed_at_ms,
        "head": observation.git.head, "branch": observation.git.branch,
        "dirty": observation.git.dirty(), "verificationBasis": observation.verification_basis,
        "trackedChanges": paths(&observation.git.tracked_changes),
        "untracked": paths(&observation.git.untracked), "conflicts": paths(&observation.git.conflicts),
    })
}

#[cfg(test)]
mod tests;
