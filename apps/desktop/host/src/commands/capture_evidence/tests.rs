#![cfg(test)]
use super::*;
use sdable_core::evidence::{EvidenceProvenance, EvidenceSource};

#[test]
fn original_requires_capture_basis_and_unchanged_bytes() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("capture.png");
    std::fs::write(&path, b"original").unwrap();
    let mut capture: sdable_core::runtime::PreviewCapture =
        serde_json::from_value(serde_json::json!({
            "id": "capture", "route": "/", "filePath": path, "createdAtMs": 1,
            "verificationBasis": "basis", "imageSha256": image_digest(b"original"),
        }))
        .unwrap();
    assert_eq!(read_original(&capture, "basis").unwrap(), b"original");
    let changed = read_original(&capture, "new-basis").unwrap_err();
    assert!(crate::git::GitMaterialError::material_change(&changed).is_some());
    capture.verification_basis = None;
    assert!(read_original(&capture, "basis").is_err());
    capture.verification_basis = Some("basis".into());
    capture.image_sha256 = None;
    assert!(
        read_original(&capture, "basis")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("digest")
    );
    capture.image_sha256 = Some(image_digest(b"original"));
    std::fs::write(&path, b"changed").unwrap();
    assert!(
        read_original(&capture, "basis")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("changed")
    );
    std::fs::remove_file(&path).unwrap();
    assert!(
        read_original(&capture, "basis")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("could not read")
    );
}

#[test]
fn original_pair_shares_summary_and_preserves_source_atomically() {
    use sdable_core::evidence::{EvidenceBindingInput, EvidenceStore};
    let project = ProjectId::from("p".to_string());
    let change = sdable_core::authority::ChangeId::from("c".to_string());
    let attempt = sdable_core::authority::AttemptId::from("a".to_string());
    let observer = Some(sdable_core::session::SessionId::from(
        "current-submitter".to_string(),
    ));
    let capture = serde_json::from_value(serde_json::json!({
        "id": "capture", "sourceTurnId": "original-capture-turn", "route": "/board", "filePath": "/capture.png", "createdAtMs": 1,
        "verificationBasis": "basis", "imageSha256": image_digest(b"original"),
        "webviewWindowState": {"label":"main", "isFullscreen":true, "observedAtMs":1, "runtimeIdentity":{"instanceKey":"original-instance","pid":42,"startedAt":"original-start","supervisorPid":40,"supervisorStartedAt":"original-supervisor","executablePath":"/original-app","applicationIdentifier":"original.preview","appDataDirectory":"/original-data"}}
    }))
    .unwrap();
    let bindings = vec![EvidenceBindingInput {
        requirement_key: "r".into(),
        applicability_rationale: "visible Board and native fullscreen".into(),
        limitations: vec!["one observation".into()],
    }];
    let resources = tempfile::tempdir().unwrap();
    let reference =
        sdable_core::evidence::resources::retain(resources.path(), "data:image/png;base64,AQID")
            .unwrap();
    let mut store = EvidenceStore::default();
    let first = submit_pair(
        &mut store,
        &project,
        &change,
        &attempt,
        observer.clone(),
        &capture,
        &reference,
        "Original Board observation; one capture",
        bindings.clone(),
        "basis",
        "submit",
    )
    .unwrap();
    assert!(first["image"]["evidence"].get("content").is_none());
    assert!(first["image"]["evidence"].get("contentHash").is_some());
    let review = store.review_input(
        &project,
        &change,
        &attempt,
        "basis",
        vec![
            serde_json::from_value(serde_json::json!({
                "id":"r", "changeId":change, "spec":"proof", "operation":"added",
                "content":"visible behavior", "scenarios":[], "contentFingerprint":"r"
            }))
            .unwrap(),
        ],
        1,
    );
    assert_eq!(review.evidence.len(), 2);
    assert!(
        review
            .evidence
            .iter()
            .all(|e| e.observer_session == observer)
    );
    assert_eq!(review.bindings.len(), 2);
    assert!(
        review
            .evidence
            .iter()
            .all(|e| e.summary.as_deref() == Some("Original Board observation; one capture"))
    );
    let image = review
        .evidence
        .iter()
        .find(|e| e.kind == EvidenceKind::Image)
        .unwrap();
    assert_eq!(image.content, reference);
    let facts: serde_json::Value = serde_json::from_str(
        &review
            .evidence
            .iter()
            .find(|e| e.kind == EvidenceKind::Text)
            .unwrap()
            .content,
    )
    .unwrap();
    assert_eq!(
        facts["imageEvidenceId"],
        serde_json::to_value(&image.id).unwrap()
    );
    assert_eq!(facts["capture"]["webviewWindowState"]["isFullscreen"], true);
    assert_eq!(facts["capture"]["sourceTurnId"], "original-capture-turn");
    assert_eq!(
        facts["capture"]["webviewWindowState"]["runtimeIdentity"],
        serde_json::to_value(&capture).unwrap()["webviewWindowState"]["runtimeIdentity"]
    );
    assert_eq!(
        first,
        submit_pair(
            &mut store,
            &project,
            &change,
            &attempt,
            observer.clone(),
            &capture,
            &reference,
            "Original Board observation; one capture",
            bindings.clone(),
            "basis",
            "submit"
        )
        .unwrap()
    );
    let image_receipt = store.submission_receipt("submit:image").unwrap();
    let facts_receipt = store.submission_receipt("submit:facts").unwrap();
    assert_eq!(
        replay_pair(
            image_receipt.clone(),
            facts_receipt.clone(),
            "Original Board observation; one capture",
            "submit"
        )
        .unwrap(),
        first
    );
    let replay_before = serde_json::to_value(&store).unwrap();
    let conflict = replay_pair(
        image_receipt,
        facts_receipt,
        "Changed observation",
        "submit",
    )
    .unwrap_err();
    assert!(
        matches!(conflict.find_source::<sdable_core::evidence::EvidenceError>(),
        Some(sdable_core::evidence::EvidenceError::CommandPayloadMismatch(key)) if key == "submit")
    );
    assert_eq!(replay_before, serde_json::to_value(&store).unwrap());
    assert!(
        submit_pair(
            &mut store,
            &project,
            &change,
            &attempt,
            observer.clone(),
            &capture,
            &reference,
            "Changed observation",
            bindings.clone(),
            "basis",
            "submit"
        )
        .is_err()
    );
    assert_eq!(replay_before, serde_json::to_value(&store).unwrap());
    assert!(
        submit_pair(
            &mut store,
            &project,
            &change,
            &attempt,
            observer.clone(),
            &capture,
            &reference,
            "invalid\nsummary",
            bindings.clone(),
            "basis",
            "invalid"
        )
        .is_err()
    );
    assert_eq!(replay_before, serde_json::to_value(&store).unwrap());
    store
        .submit_evidence(
            &project,
            &change,
            &attempt,
            None,
            EvidenceInput {
                summary: "Observed result; native and live Agent scope remains explicit".into(),
                kind: EvidenceKind::Text,
                content: "other".into(),
            },
            vec![],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "conflict:facts".into(),
        )
        .unwrap();
    let before = serde_json::to_value(&store).unwrap();
    assert!(
        submit_pair(
            &mut store,
            &project,
            &change,
            &attempt,
            observer.clone(),
            &capture,
            &reference,
            "Original Board observation; one capture",
            bindings,
            "basis",
            "conflict"
        )
        .is_err()
    );
    assert_eq!(before, serde_json::to_value(&store).unwrap());
}

#[test]
fn capture_context_preserves_ui_source_and_excludes_other_scopes() {
    use sdable_core::runtime::{RegisteredPreviewCapture, RuntimeStore, ServiceId};
    let record = |project: &str, change: &str, attempt: &str, service: &str, id: &str| {
        RegisteredPreviewCapture {
        project_id:ProjectId::from(project.to_owned()),change_id:sdable_core::authority::ChangeId::from(change.to_owned()),
        attempt_id:sdable_core::authority::AttemptId::from(attempt.to_owned()),source_service_id:ServiceId::parse(service).unwrap(),
        source_runtime_revision:None,source_runtime_basis_digest:None,source_bundle:None,
        capture:serde_json::from_value(serde_json::json!({"id":id,"route":"tauri://pid/1/window/2","filePath":"/not-read.png","createdAtMs":42,
            "verificationBasis":"old-basis","imageSha256":"original-digest",
            "webviewWindowState":{"label":"main","isFullscreen":false,"observedAtMs":43}})).unwrap(),
    }
    };
    let mut store = RuntimeStore::default();
    for entry in [
        record("p", "c", "a", "tauri", "ui-first-projects"),
        record("p", "other-change", "a", "other", "wrong-change"),
        record("other-project", "c", "a", "peer", "wrong-project"),
        record("p", "c", "old-attempt", "tauri", "wrong-attempt"),
    ] {
        store.register_capture(entry).unwrap();
    }
    let documents = context_documents(
        &store,
        &ProjectId::from("p".to_string()),
        &sdable_core::authority::ChangeId::from("c".to_string()),
        &sdable_core::authority::AttemptId::from("a".to_string()),
    )
    .unwrap();
    assert_eq!(documents.len(), 1);
    assert_eq!(documents[0].kind, "previewCapture");
    assert_eq!(documents[0].key, "ui-first-projects");
    let value: serde_json::Value = serde_json::from_str(&documents[0].content).unwrap();
    assert_eq!(value["capture"]["createdAtMs"], 42);
    assert_eq!(value["capture"]["verificationBasis"], "old-basis");
    assert!(value["capture"].get("sourceTurnId").is_none());
    assert_eq!(
        value["capture"]["webviewWindowState"]["isFullscreen"],
        false
    );
    assert!(!documents[0].content.contains("data:image"));
}

#[test]
fn capture_reference_and_inline_inputs_are_distinct() {
    assert!(matches!(
        serde_json::from_value::<SubmissionInput>(
            serde_json::json!({"captureId":"capture","summary":"Observed capture"})
        )
        .unwrap(),
        SubmissionInput::Capture(_)
    ));
    assert!(matches!(
        serde_json::from_value::<SubmissionInput>(
            serde_json::json!({"kind":"text", "summary":"Observed result", "content":"raw result"})
        )
        .unwrap(),
        SubmissionInput::Inline(_)
    ));
    for missing in [
        serde_json::json!({"captureId":"capture"}),
        serde_json::json!({"kind":"text","content":"raw"}),
    ] {
        assert!(serde_json::from_value::<SubmissionInput>(missing).is_err());
    }
    assert!(
        serde_json::from_value::<SubmissionInput>(
            serde_json::json!({"captureId":"capture", "summary":"Observed capture", "basis":"agent supplied"})
        )
        .is_err()
    );
}
#[test]
fn capture_retry_key_keeps_observation_and_binding_purpose_distinct() {
    let project = ProjectId::from("p".to_string());
    let change = sdable_core::authority::ChangeId::from("c".to_string());
    let attempt = sdable_core::authority::AttemptId::from("a".to_string());
    let bindings = vec![sdable_core::evidence::EvidenceBindingInput {
        requirement_key: "r".into(),
        applicability_rationale: "observed path".into(),
        limitations: vec![],
    }];
    let first = submission_key(&project, &change, &attempt, "capture-one", &bindings).unwrap();
    assert_eq!(
        first,
        submission_key(&project, &change, &attempt, "capture-one", &bindings).unwrap()
    );
    assert_ne!(
        first,
        submission_key(&project, &change, &attempt, "capture-two", &bindings).unwrap()
    );
    let mut different = bindings.clone();
    different[0].applicability_rationale = "other purpose".into();
    assert_ne!(
        first,
        submission_key(&project, &change, &attempt, "capture-one", &different).unwrap()
    );
}

#[test]
fn code_and_terminal_inputs_are_references_and_inline_forms_require_a_reference() {
    let code: SubmissionInput = serde_json::from_value(serde_json::json!({
        "kind": "code",
        "summary": "Selected lines",
        "path": "src/lib.rs",
        "commit": "a".repeat(40),
        "range": { "startLine": 2, "endLine": 3 }
    }))
    .unwrap();
    let SubmissionInput::Code(code) = code else {
        panic!("code input did not parse as a reference");
    };
    let submission = ReferenceSubmission::code(code).unwrap();
    assert_eq!(submission.kind, sdable_core::evidence::EvidenceKind::Code);
    assert_eq!(
        submission.reference,
        sdable_core::evidence::EvidenceReference::CommitFile {
            path: "src/lib.rs".into(),
            commit: "a".repeat(40),
            range: Some(sdable_core::evidence::EvidenceRange {
                start_line: 2,
                end_line: 3,
            }),
        }
    );

    let terminal: SubmissionInput = serde_json::from_value(serde_json::json!({
        "kind": "terminal",
        "summary": "Failed command",
        "captureId": "capture",
    }))
    .unwrap();
    let SubmissionInput::Terminal(terminal) = terminal else {
        panic!("terminal input did not parse as a reference");
    };
    let submission = ReferenceSubmission::terminal(terminal);
    assert_eq!(
        submission.kind,
        sdable_core::evidence::EvidenceKind::Terminal
    );
    assert_eq!(
        submission.reference,
        sdable_core::evidence::EvidenceReference::TerminalCapture {
            capture_id: "capture".into(),
            range: None,
        }
    );

    let inline: SubmissionInput = serde_json::from_value(serde_json::json!({
        "kind": "code",
        "summary": "Inline code",
        "content": "fn main() {}"
    }))
    .unwrap();
    let SubmissionInput::Inline(inline) = inline else {
        panic!("inline evidence changed shape");
    };
    assert!(requires_source_reference(inline.kind));
}

fn code_input(commit: &str) -> serde_json::Value {
    serde_json::json!({
        "kind": "code",
        "summary": "Selected lines",
        "path": "src/lib.rs",
        "commit": commit,
    })
}

fn assert_commit_issue(error: &ErrorInput) -> &serde_json::Value {
    let rejection = error
        .operation_rejection()
        .expect("incomplete commit identity is a pure input rejection");
    let issue = &rejection.data.as_ref().unwrap()["issues"][0];
    assert_eq!(issue["path"], "evidence.commit");
    issue
}

#[test]
fn complete_commit_shapes_are_normalized_and_incomplete_shapes_are_rejected_with_the_field() {
    for (commit, canonical) in [
        ("a".repeat(40), "a".repeat(40)),
        (format!("0{}", "B".repeat(39)), format!("0{}", "b".repeat(39))),
        ("C".repeat(64), "c".repeat(64)),
        (
            format!("0{}", "D".repeat(63)),
            format!("0{}", "d".repeat(63)),
        ),
    ] {
        let code: CodeReference = serde_json::from_value(code_input(&commit)).unwrap();
        assert_eq!(
            ReferenceSubmission::code(code).unwrap().reference,
            sdable_core::evidence::EvidenceReference::CommitFile {
                path: "src/lib.rs".into(),
                commit: canonical,
                range: None,
            },
            "{commit}"
        );
    }

    for commit in [
        "5d98c36e8".to_string(),
        "a".repeat(39),
        "a".repeat(41),
        "a".repeat(63),
        "a".repeat(65),
        "g".repeat(40),
        "0".repeat(40),
        "0".repeat(64),
        String::new(),
        "not a hash".to_string(),
    ] {
        let code: CodeReference = serde_json::from_value(code_input(&commit)).unwrap();
        let Err(error) = ReferenceSubmission::code(code) else {
            panic!("incomplete commit identity was accepted: {commit:?}");
        };
        let issue = assert_commit_issue(&error);
        assert!(
            issue["message"].as_str().unwrap().contains(&commit),
            "{issue}"
        );
        let outcome = agents::ToolOutcome::from_rejection(&error).unwrap();
        assert!(outcome.is_error);
        assert_eq!(outcome.data.unwrap()["issues"][0]["path"], "evidence.commit");
    }

    let worktree: CodeReference = serde_json::from_value(serde_json::json!({
        "kind": "code",
        "summary": "Worktree source",
        "path": "src/lib.rs",
    }))
    .unwrap();
    assert!(matches!(
        ReferenceSubmission::code(worktree).unwrap().reference,
        sdable_core::evidence::EvidenceReference::WorktreeFile { .. }
    ));
}

#[test]
fn a_resolved_abbreviation_is_reported_as_a_pure_input_rejection() {
    let resolved = format!("5d98c36e8{}", "a".repeat(31));
    let error = abbreviated_commit_rejection("5d98c36e8", &resolved);
    let rejection = error
        .operation_rejection()
        .expect("abbreviated commit identity is a pure input rejection");
    assert!(rejection.message.contains(&resolved));
    let issue = &rejection.data.as_ref().unwrap()["issues"][0];
    assert_eq!(issue["path"], "evidence.commit");
    assert!(issue["message"].as_str().unwrap().contains(&resolved));
    let outcome = agents::ToolOutcome::from_rejection(&error).unwrap();
    assert!(outcome.is_error);
    assert_eq!(outcome.data.unwrap()["issues"][0]["path"], "evidence.commit");
}
