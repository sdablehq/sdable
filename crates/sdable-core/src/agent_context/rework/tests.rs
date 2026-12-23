#![cfg(test)]
use super::*;
use crate::session_context::{ContextDocument, InternalPromptConfiguration, assemble_agent_input};

#[test]
fn rework_execution_payloads_stay_in_exact_materials_on_every_assembly() {
    let mut facts = facts();
    let body = "历史完整 Definition 正文🙂".repeat(900);
    let payload = json!({"startupResult":{"change":{"definitionDocuments":{"proposal":body}}}});
    let mut executions = Vec::new();
    for (key, kind, status, summary) in [
        (
            "startup",
            "resumeChange",
            "completed",
            Some(payload.clone()),
        ),
        (
            "ready",
            "implementChange",
            "completed",
            Some(payload.clone()),
        ),
        (
            "failure",
            "implementChange",
            "failed",
            Some(payload.clone()),
        ),
        ("unknown", "implementChange", "cancelled", None),
    ] {
        let execution: crate::rework_context::ReworkExecution = serde_json::from_value(json!({
            "executionId":format!("execution:{key}"), "kind":kind, "status":status,
            "resultReason":format!("原记录：{key}"), "resultSummary":summary,
            "errorCode":(key == "failure").then_some(crate::action::ErrorCode::AGENT_TURN_FAILED),
            "blocker":(key == "unknown").then_some("操作结果未知，先核实原记录"),
            "startedAtMs":7, "updatedAtMs":8, "revision":2,
        }))
        .unwrap();
        facts.semantic_documents.push(ContextDocument {
            kind: "executionResult".into(),
            key: execution.execution_id.as_str().into(),
            path: String::new(),
            content: serde_json::to_string(&execution).unwrap(),
        });
        executions.push(execution);
    }
    let rework = facts.rework_context.as_mut().unwrap();
    rework.original_ready = Some(
        serde_json::from_value(json!({
            "receipt":{"requestId":"ready:original", "executionId":"execution:ready",
                "requesterSessionId":null, "requesterTurnId":null, "commitMessage":null, "requestKey":"original",
                "status":"completed", "createdAtMs":7, "updatedAtMs":8},
            "changeRevision":8, "execution":executions[1],
        }))
        .unwrap(),
    );
    rework.executions = executions.clone();

    for observed_at in [42, 99] {
        facts.workspace_observation.as_mut().unwrap().observed_at_ms = observed_at;
        let assembly = AgentContextAssembly::new(&facts).unwrap();
        assert!(
            !assembly
                .initial
                .to_string()
                .contains("历史完整 Definition 正文")
        );
        let handoff = &assembly.initial["rework"];
        assert_eq!(handoff["currentScene"]["git"]["observedAtMs"], observed_at);
        let mut projected = handoff["executionResults"]["items"]
            .as_array()
            .unwrap()
            .clone();
        projected.push(handoff["originalReady"]["executionResult"].clone());
        for item in projected {
            let original = executions
                .iter()
                .find(|e| Some(e.execution_id.as_str()) == item["executionId"].as_str())
                .unwrap();
            assert_eq!(item["status"], json!(original.status));
            assert_eq!(item["resultReason"], json!(original.result_reason));
            assert_eq!(item["errorCode"], json!(original.error_code));
            assert_eq!(item["blocker"], json!(original.blocker));
            assert_eq!(
                item["resultSummaryStatus"],
                if original.result_summary.is_some() {
                    "recorded"
                } else {
                    "notRecorded"
                }
            );
            let entry = &item["original"];
            let mut content = String::new();
            let mut offset = 0;
            loop {
                let page = assembly
                    .read(
                        entry["ref"].as_str().unwrap(),
                        entry["version"].as_str(),
                        offset,
                    )
                    .unwrap();
                content.push_str(page["content"].as_str().unwrap());
                let Some(next) = page["nextOffset"].as_u64() else {
                    break;
                };
                offset = next as usize;
            }
            assert_eq!(
                serde_json::from_str::<Value>(&content).unwrap(),
                json!(original)
            );
        }
    }
    assert_eq!(facts.rework_context.unwrap().executions, executions);
}

fn facts() -> SessionContextEnvelope {
    let mut facts = super::super::tests::facts();
    facts.rework_context = Some(serde_json::from_value(json!({
        "submittedReview":{"candidateBasis":"old-basis","revision":8,"comments":{"overall":"只修问题 B，复用已完成 A。","requirements":{"R:B":"原生窗口仍未证明"}}},
        "originalReady":null,"originalCandidate":null,
        "originalReview":{"sessionId":"review:original","executionId":"execution:original","readyRequestId":"request:original","policyDigest":"original-policy",
            "input":{"commitMessage":null,"projectId":"project:context","changeId":"change:original","attemptId":"attempt:original","materialBasis":"old-basis","requirements":[],"evidence":[],"bindings":[],"previewContext":null},
            "result":{"codebase":{"summary":"原代码审查通过","approved":true,"reason":"已有实现 A 完成"},"verdicts":[{"summary":null,"requirementKey":"R:B","approved":false,"reason":"原生窗口尚未观察；失败恢复仍有缺口","evidenceFeedback":[]}]},
            "failure":null,"failureDiagnostic":null},
        "executions":[],"limitations":["历史缺少完整 Ready 来源"]
    })).unwrap());
    facts.workspace_observation = Some(WorkspaceContextObservation {
        observed_at_ms: 42,
        git: crate::git_material::GitObservation {
            head: Some("current-head".into()),
            branch: Some("work".into()),
            refs: vec![],
            tracked_changes: vec!["fix-b.rs".into()],
            untracked: vec![],
            conflicts: vec![],
        },
        verification_basis: "changed-basis".into(),
    });
    facts.preview_context = Some(
        serde_json::from_value(json!({
            "availability":"unknown", "reason":"没有当前 Preview 观察", "diagnostic":null,
            "services":[],"projectServices":null,"selection":null
        }))
        .unwrap(),
    );
    facts
}

#[test]
fn rework_first_input_keeps_full_feedback_gaps_and_original_entrances() {
    let mut facts = facts();
    let comment = "本次意见🙂".repeat(CONTENT_PAGE);
    facts
        .rework_context
        .as_mut()
        .unwrap()
        .submitted_review
        .comments
        .overall = comment.clone();
    let prompts = InternalPromptConfiguration::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/desktop/resources/prompts/manifest.json"),
    )
    .unwrap();
    let input = assemble_agent_input(
        &facts,
        crate::session::AgentIntent::Execute,
        &prompts,
        &[],
        "",
        "继续返工",
    )
    .unwrap();
    assert_eq!(
        input.context["rework"]["feedback"]["record"]["comments"]["overall"],
        comment
    );
    assert_eq!(
        input.context["rework"]["feedback"]["record"]["comments"]["requirements"]["R:B"],
        "原生窗口仍未证明"
    );
    assert_eq!(
        input.context["rework"]["previousReview"]["result"]["verdicts"][0]["reason"],
        "原生窗口尚未观察；失败恢复仍有缺口"
    );
    assert!(
        input.context["rework"]["previousReview"]["result"]["verdicts"][0]["summary"].is_null()
    );
    assert_eq!(
        input.context["change"]["description"],
        "Exact Human description"
    );
    assert_eq!(
        input.context["rework"]["currentScene"]["workspace"],
        "/managed"
    );
    assert_eq!(
        input.context["rework"]["currentScene"]["git"]["verificationBasis"],
        "changed-basis"
    );
    assert_eq!(input.context["previewContext"]["availability"], "unknown");
    assert_eq!(
        input.context["rework"]["materials"]["evidence"]["status"],
        "noRecords"
    );
    assert!(
        input
            .instructions
            .contains("verify unknown results before retrying")
    );
    assert!(!input.instructions.contains(&comment));

    let assembly = AgentContextAssembly::new(&facts).unwrap();
    let entry = assembly
        .materials
        .values()
        .find(|(entry, _)| entry.sources.iter().any(|s| s.kind == "reworkFeedback"))
        .unwrap()
        .0
        .clone();
    let mut content = String::new();
    let mut offset = 0;
    loop {
        let page = assembly
            .read(&entry.reference, Some(&entry.version), offset)
            .unwrap();
        content.push_str(page["content"].as_str().unwrap());
        let Some(next) = page["nextOffset"].as_u64() else {
            break;
        };
        offset = next as usize;
    }
    let original: Value = serde_json::from_str(&content).unwrap();
    assert_eq!(original["comments"]["overall"], comment);
    assert!(assembly.read(&entry.reference, Some("stale"), 0).is_err());
}

#[test]
fn rework_catalog_paging_survives_a_fresh_scene_and_preserves_capture_time() {
    let mut facts = facts();
    for i in 0..75 {
        facts.semantic_documents.push(ContextDocument { kind:"previewCapture".into(), key:format!("capture:{i}"), path:String::new(), content:json!({
            "capture":{"id":format!("capture:{i}"),"createdAtMs":7,"verificationBasis":"old-basis"},
            "source":{"serviceId":"native","runtimeRevision":2}
        }).to_string() });
    }
    let before = AgentContextAssembly::new(&facts).unwrap();
    let capture_index = &before.initial["rework"]["materials"]["captures"];
    assert_eq!(capture_index["total"], 75);
    assert_eq!(capture_index["omitted"], 55);
    assert_eq!(capture_index["items"][0]["capture"]["createdAtMs"], 7);
    assert!(capture_index["items"][0]["summary"].is_null());
    let first = before.index(0).unwrap();
    facts.workspace_observation.as_mut().unwrap().observed_at_ms = 99;
    let after = AgentContextAssembly::new(&facts).unwrap();
    let continued = after
        .read(
            "index",
            first["version"].as_str(),
            first["nextOffset"].as_u64().unwrap() as usize,
        )
        .unwrap();
    assert!(continued["items"].as_array().unwrap().len() > 0);
    assert_eq!(
        after.initial["rework"]["currentScene"]["git"]["observedAtMs"],
        99
    );
    assert_eq!(
        before.initial["rework"]["feedback"],
        after.initial["rework"]["feedback"]
    );
}

#[test]
fn changed_git_scene_preserves_exact_context_reads() {
    let mut facts = facts();
    let stable = AgentContextAssembly::new(&facts).unwrap();
    let index = stable.index(0).unwrap();
    let source = index["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| {
            item["sources"]
                .as_array()
                .unwrap()
                .iter()
                .any(|source| source["kind"] == "reworkFeedback")
        })
        .unwrap();
    let reference = source["ref"].as_str().unwrap();
    let version = source["version"].as_str().unwrap();
    let original = stable.read(reference, Some(version), 0).unwrap();

    facts.workspace_observation = None;
    facts.workspace_material_change = Some("Changed during observation: working material".into());
    let mut changing = AgentContextAssembly::new(&facts).unwrap();
    assert_eq!(
        changing.initial["rework"]["currentScene"]["gitStatus"],
        "basisChanged"
    );
    assert!(changing.initial["rework"]["currentScene"]["git"].is_null());
    let index_during_change = changing.index(0).unwrap();
    assert_eq!(index_during_change["version"], index["version"]);
    assert_eq!(
        index_during_change["workspaceMaterialChange"]["reason"],
        "basisChanged"
    );
    let single = changing.read(reference, Some(version), 0).unwrap();
    assert_eq!(single["content"], original["content"]);
    assert_eq!(single["workspaceMaterialChange"]["reason"], "basisChanged");
    let batch = changing
        .read_batch(
            &serde_json::from_value(json!({
                "operation": "materials", "requests":[{"ref":reference,"version":version}],
            }))
            .unwrap(),
        )
        .unwrap();
    assert_eq!(batch["items"][0]["status"], "ok");
    assert_eq!(batch["items"][0]["result"]["content"], original["content"]);
    assert_eq!(batch["workspaceMaterialChange"]["reason"], "basisChanged");
    let stale = MaterialReadRequest {
        reference: reference.into(),
        version: "stale".into(),
        offset: 0,
    };
    let unprepared = changing
        .read_batch(&BatchContextRequest::Materials {
            requests: vec![stale.clone()],
            start_index: 0,
        })
        .unwrap();
    changing.add_deferred_materials(&[(
        MaterialSource {
            kind: "spec".into(),
            key: "target/spec".into(),
            path: "git:prepared:openspec/specs/target/spec.md".into(),
        },
        crate::agent_context::DeferredMaterialVersion::Opaque("prepared-blob".into()),
    )]);
    let prepared = AgentContextAssembly::read_material_batch_with(
        Some(&changing),
        &[stale],
        0,
        |request| {
            changing.read_with(
                &request.reference,
                Some(&request.version),
                request.offset,
                |_| panic!("a stale request must not load the prepared body"),
            )
        },
        |error| (error.as_error().to_string(), None),
    )
    .unwrap();
    assert_eq!(prepared["items"][0]["status"], "error");
    assert_eq!(prepared, unprepared);
    println!("{}", json!({"unprepared":unprepared,"prepared":prepared}));
    let recovered = stable.read(reference, Some(version), 0).unwrap();
    assert!(recovered.get("workspaceMaterialChange").is_none());
}

#[test]
fn optional_missing_rework_history_does_not_prevent_assembly() {
    let mut facts = facts();
    let rework = facts.rework_context.as_mut().unwrap();
    rework.submitted_review.comments = Default::default();
    rework.original_review = None;
    facts.workspace_observation = None;
    let assembly = AgentContextAssembly::new(&facts).unwrap();
    assert_eq!(
        assembly.initial["rework"]["feedback"]["status"],
        "submittedWithoutComments"
    );
    assert_eq!(
        assembly.initial["rework"]["previousReview"]["status"],
        "unavailable"
    );
    assert_eq!(
        assembly.initial["rework"]["currentScene"]["gitStatus"],
        "unavailable"
    );
    facts.rework_context = None;
    assert!(
        AgentContextAssembly::new(&facts)
            .unwrap()
            .initial
            .get("rework")
            .is_none()
    );
}

#[test]
fn rework_original_review_input_is_readable_without_embedding_image_bytes() {
    let mut facts = facts();
    let original = "data:image/png;base64,original-image-data";
    let image: crate::evidence::EvidenceRecord = serde_json::from_value(json!({
        "id":"image:original", "projectId":"project:context", "changeId":"change:original",
        "attemptId":"attempt:original", "kind":"image", "contentHash":"original-image-hash",
        "summary":null, "content":original
    }))
    .unwrap();
    facts.evidence.push(image.clone());
    let input = &mut facts
        .rework_context
        .as_mut()
        .unwrap()
        .original_review
        .as_mut()
        .unwrap()
        .input;
    input.evidence.push(image);
    input.frozen_definition_revision = Some(7);
    let assembly = AgentContextAssembly::new(&facts).unwrap();
    let (entry, _) = assembly
        .materials
        .values()
        .find(|(entry, _)| entry.sources.iter().any(|s| s.kind == "reworkReview"))
        .unwrap();
    let page = assembly
        .read(&entry.reference, Some(&entry.version), 0)
        .unwrap();
    let text = page["content"].as_str().unwrap();
    let review: Value = serde_json::from_str(text).unwrap();
    assert_eq!(review["input"]["materialBasis"], "old-basis");
    assert_eq!(review["input"]["frozenDefinitionRevision"], 7);
    assert_eq!(
        review["input"]["evidence"][0]["contentHash"],
        "original-image-hash"
    );
    assert!(review["input"]["evidence"][0]["summary"].is_null());
    assert!(review["input"]["previewContext"].is_null());
    assert!(!text.contains(original));
    assert!(!assembly.initial.to_string().contains("original-image-hash"));
    assert_eq!(facts.evidence[0].content, original);
    assert!(assembly.materials.values().any(|(entry, _)| {
        entry
            .sources
            .iter()
            .any(|s| s.kind == "evidence" && s.key == "image:original")
    }));
}
