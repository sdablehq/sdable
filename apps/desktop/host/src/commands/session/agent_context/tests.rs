#![cfg(test)]
use super::*;

use serde_json::json;

#[test]
fn plan_context_reads_project_versions_without_chat_material() {
    use crate::commands::definition_recovery::test_support::{human_turn, review};
    use sdable_core::session::*;
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("project.sqlite");
    let project = sdable_core::ProjectId::from("project:plan-read".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let turn = human_turn(
        &mut store,
        &session.id,
        "turn:plan-read",
        SessionAnchorKind::UserMessage,
    );
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let repo = DefinitionPlanRepository::open(&path, &project).unwrap();
    let mut review = review();
    review.title = Some("Plan read fixture".into());
    let publish = |id: &str| {
        repo.publish_project_submission(
            ProjectPlanSubmission {
                request_id: id,
                target: None,
                review: &review,
                material_commit: "commit:one",
                source_ref: "refs/heads/main",
                source_session: Some(session.id.as_str()),
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap()
    };
    let proposal = publish("request:plan-a");
    let plan_id = &proposal.plan_id;
    let (terminal, versions) = repo.project_plan_versions(plan_id).unwrap();
    let single = plan_projection(plan_id, terminal, &versions, None, 0).unwrap();
    let version = single["version"].as_str().unwrap();
    let before_chat = store.clone();
    store
        .admit_human_anchor(
            &session.id,
            &turn.id,
            "user:unrelated-followup",
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "Unrelated follow-up",
        )
        .unwrap();
    store
        .persist_project_delta(&path, &project, &before_chat)
        .unwrap();
    let other_plan = publish("request:plan-b");
    assert_ne!(proposal.plan_id, other_plan.plan_id);
    assert_eq!(
        repo.linked_project_plans(session.id.as_str())
            .unwrap()
            .len(),
        2
    );
    let requests = vec![
        sdable_core::agent_context::MaterialReadRequest {
            reference: plan_id.clone(),
            version: version.into(),
            offset: 0,
        },
        sdable_core::agent_context::MaterialReadRequest {
            reference: "plan:wrong".into(),
            version: version.into(),
            offset: 0,
        },
    ];
    let batch = AgentContextAssembly::read_material_batch_with(
        None,
        &requests,
        0,
        |item| {
            let (terminal, versions) = repo
                .project_plan_versions(&item.reference)
                .map_err(ErrorInput::source)?;
            plan_projection(
                &item.reference,
                terminal,
                &versions,
                Some(&item.version),
                item.offset,
            )
        },
        |error| (error.as_error().to_string(), None),
    )
    .unwrap();
    assert_eq!(single, batch["items"][0]["result"]);
    assert_eq!(batch["items"][1]["status"], "error");
    assert_eq!(single["storedVersion"]["materialCommit"], "commit:one");
    assert_eq!(single["storedVersion"]["sourceRef"], "refs/heads/main");
    assert!(single["storedVersion"].get("preparedTurnId").is_none());
    assert!(single["storedVersion"].get("preparedRequestId").is_none());
    assert!(single["proposal"].get("originTurnId").is_none());
    assert_eq!(single["proposal"]["fingerprint"], proposal.fingerprint);
    assert_eq!(single["current"], true);
    assert!(single["unavailableReason"].is_null());
    assert_eq!(single["sourceStatus"], "recorded");
    assert!(repo.project_plan_versions("plan:wrong").is_err());
    assert!(plan_projection(plan_id, terminal, &versions, Some("stale"), 0).is_err());
}

#[test]
fn context_image_attachment_matches_scoped_material_and_only_first_page() {
    let image: sdable_core::evidence::EvidenceRecord = serde_json::from_value(json!({
        "id":"image:one", "projectId":"project:test", "changeId":"change:test",
        "attemptId":"attempt:test", "kind":"image", "summary":null, "contentHash":"hash",
        "content":"data:image/png;base64,AQID"
    }))
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut image = image;
    image.content = sdable_core::evidence::resources::retain(dir.path(), &image.content).unwrap();
    let mut result = json!({"offset":0,"content":"readable metadata", "material":{"sources":[{"kind":"evidence","key":"image:one"}]}});
    let attached = attach_image(result.clone(), &[image.clone()], &[], dir.path()).unwrap();
    assert_eq!(
        attached.data.as_ref().unwrap()["content"],
        "readable metadata"
    );
    assert_eq!(
        attached.data.as_ref().unwrap()["imageEvidenceId"],
        "image:one"
    );
    assert_eq!(
        attached.content.as_ref().unwrap()[0],
        json!({"type":"image", "mimeType":"image/png","data":"AQID"})
    );
    assert_eq!(
        attach_image(result.clone(), &[], &[], dir.path())
            .unwrap()
            .data
            .unwrap(),
        result
    );
    result["offset"] = json!(1);
    assert_eq!(
        attach_image(result.clone(), &[image.clone()], &[], dir.path())
            .unwrap()
            .data
            .unwrap(),
        result
    );
    result["offset"] = json!(0);
    result["material"]["sources"][0]["key"] = json!("image:outside-scope");
    assert_eq!(
        attach_image(result.clone(), &[image], &[], dir.path())
            .unwrap()
            .data
            .unwrap(),
        result
    );
}

#[test]
fn historical_capture_without_summary_is_discoverable_and_readable_after_uncertain_receipt() {
    use sdable_core::agent_context::AgentContextAssembly;
    use sdable_core::session_context::SessionContextEnvelope;
    let directory = tempfile::tempdir().unwrap();
    let original = "data:image/png;base64,AQID";
    let reference = sdable_core::evidence::resources::retain(directory.path(), original).unwrap();
    let image = json!({"id":"capture:image","projectId":"p","changeId":"c","attemptId":"a",
        "kind":"image","summary":null,"contentHash":sdable_core::evidence::resources::content_hash(sdable_core::evidence::EvidenceKind::Image, original).unwrap(),
        "content":reference,"source":"agentReport"});
    let facts_content =
        json!({"captureId":"registered-capture","imageEvidenceId":"capture:image"}).to_string();
    let facts = json!({"id":"capture:facts","projectId":"p","changeId":"c","attemptId":"a",
        "kind":"text","summary":null,
        "contentHash":sdable_core::evidence::resources::content_hash(sdable_core::evidence::EvidenceKind::Text, &facts_content).unwrap(),
        "content":facts_content,"source":"agentReport"});
    let envelope: SessionContextEnvelope = serde_json::from_value(json!({
        "schemaVersion":sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION,
        "lifecycle":[],"currentStage":"Running","currentTask":"Recover uncertain observation",
        "sessionSpace":"changes","projectId":"p","workspace":"/managed",
        "change":null,"attempt":null,"semanticDocuments":[],"evidence":[image,facts],"evidenceBindings":[],"candidates":[]
    })).unwrap();
    let assembly = AgentContextAssembly::new(&envelope).unwrap();
    let index = assembly.index(0).unwrap();
    for id in ["capture:image", "capture:facts"] {
        let entry = index["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| {
                entry["sources"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|source| source["kind"] == "evidence" && source["key"] == id)
            })
            .unwrap();
        let material = assembly
            .read(entry["ref"].as_str().unwrap(), entry["version"].as_str(), 0)
            .unwrap();
        let metadata: serde_json::Value =
            serde_json::from_str(material["content"].as_str().unwrap()).unwrap();
        assert_eq!(metadata["id"], id);
        assert!(metadata["summary"].is_null());
        assert!(metadata.get("contentSummary").is_none());
        let attached = attach_image(
            material,
            &envelope.evidence,
            &envelope.semantic_documents,
            directory.path(),
        )
        .unwrap();
        if id == "capture:image" {
            assert_eq!(attached.data.as_ref().unwrap()["imageEvidenceId"], id);
            assert_eq!(attached.content.as_ref().unwrap()[0]["data"], "AQID");
        } else {
            assert!(
                metadata["content"]
                    .as_str()
                    .unwrap()
                    .contains("registered-capture")
            );
            assert!(
                attached
                    .content
                    .as_ref()
                    .is_none_or(|content| content.is_empty())
            );
        }
    }
}

#[test]
fn registered_capture_original_keeps_historical_facts_and_batch_failure_identity() {
    use sdable_core::{
        agent_context::AgentContextAssembly, session_context::SessionContextEnvelope,
    };
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("original.png");
    let bytes = b"\x89PNG\r\n\x1a\noriginal";
    std::fs::write(&file, bytes).unwrap();
    let metadata = json!({"capture":{"id":"capture:old","route":"/old","filePath":file,
        "createdAtMs":7,"verificationBasis":"old-basis","imageSha256":super::super::capture_evidence::image_digest(bytes)},
        "source":{"serviceId":"native","runtimeRevision":2}}).to_string();
    let facts: SessionContextEnvelope = serde_json::from_value(json!({
        "schemaVersion":sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION,"lifecycle":[],"currentStage":"Running","currentTask":"Rework",
        "sessionSpace":"changes","projectId":"p","workspace":directory.path(),
        "change":null,"attempt":null,"semanticDocuments":[{"kind":"previewCapture","key":"capture:old","path":"","content":metadata}],
        "evidence":[],"evidenceBindings":[],"candidates":[]
    })).unwrap();
    let assembly = AgentContextAssembly::new(&facts).unwrap();
    let entry = &assembly.index(0).unwrap()["items"][0];
    let read = assembly
        .read(entry["ref"].as_str().unwrap(), entry["version"].as_str(), 0)
        .unwrap();
    let attached = attach_image(
        read.clone(),
        &[],
        &facts.semantic_documents,
        directory.path(),
    )
    .unwrap();
    assert!(!attached.is_error);
    assert_eq!(attached.data.as_ref().unwrap()["captureId"], "capture:old");
    assert_eq!(attached.data.as_ref().unwrap()["content"], metadata);
    assert_eq!(
        attached.content.as_ref().unwrap()[0]["mimeType"],
        "image/png"
    );
    use base64::Engine as _;
    assert_eq!(
        attached.content.as_ref().unwrap()[0]["data"],
        base64::engine::general_purpose::STANDARD.encode(bytes)
    );
    let batch = json!({"nextRequestIndex":null,"items":[{"requestIndex":0,"ref":entry["ref"],"status":"ok","result":read.clone()}]});
    let batch = super::batch::attach_images(
        batch,
        &[],
        &facts.semantic_documents,
        directory.path(),
        |_| panic!("readable Capture must not report a fault"),
    )
    .unwrap();
    assert!(!batch.is_error);
    assert_eq!(
        batch.data.as_ref().unwrap()["items"][0]["result"],
        attached.data.as_ref().unwrap().clone()
    );
    assert_eq!(
        batch.content.as_ref().unwrap()[1],
        attached.content.as_ref().unwrap()[0]
    );
    assert!(
        batch.content.as_ref().unwrap()[0]["text"]
            .as_str()
            .unwrap()
            .contains("requestIndex=0")
    );
    assert!(
        batch.content.as_ref().unwrap()[0]["text"]
            .as_str()
            .unwrap()
            .contains(entry["ref"].as_str().unwrap())
    );
    let mut later = read.clone();
    later["offset"] = json!(1);
    assert_eq!(
        attach_image(
            later.clone(),
            &[],
            &facts.semantic_documents,
            directory.path()
        )
        .unwrap()
        .data
        .unwrap(),
        later
    );
    assert!(
        attach_image(read.clone(), &[], &[], directory.path())
            .unwrap()
            .content
            .as_ref()
            .is_none_or(|content| content.is_empty())
    );
    std::fs::write(&file, b"changed").unwrap();
    assert!(
        attach_image(
            read.clone(),
            &[],
            &facts.semantic_documents,
            directory.path()
        )
        .is_err()
    );
    std::fs::remove_file(&file).unwrap();
    let batch = json!({"nextRequestIndex":null,"items":[{"requestIndex":0,"ref":entry["ref"],"status":"ok","result":read}]});
    let reported = std::cell::RefCell::new(Vec::new());
    let failed = super::batch::attach_images(
        batch,
        &[],
        &facts.semantic_documents,
        directory.path(),
        |error| reported.borrow_mut().push(error),
    )
    .unwrap();
    assert!(failed.is_error);
    assert_eq!(reported.borrow().len(), 1);
    assert!(
        failed
            .content
            .as_ref()
            .is_none_or(|content| content.is_empty())
    );
    let failed = failed.data.as_ref().unwrap();
    assert_eq!(failed["items"][0]["status"], "error");
    assert_eq!(failed["items"][0]["requestIndex"], 0);
    assert_eq!(failed["items"][0]["ref"], entry["ref"]);
    assert!(failed["items"][0].get("result").is_none());
    assert_eq!(
        failed["items"][0]["diagnostic"],
        reported.borrow()[0].diagnostic_data()
    );
}
