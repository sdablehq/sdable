#![cfg(test)]
use super::*;
use crate::guide::{GuideRecord, GuideSource, GuideStatus};

fn record(
    project_id: crate::ProjectId,
    status: GuideStatus,
    revision: u64,
    body: &str,
) -> GuideRecord {
    GuideRecord {
        id: "guide:test".into(),
        project_id,
        revision,
        status,
        title: "Review failed execution".into(),
        body: body.into(),
        source: GuideSource::AgentDiscovered,
        created_change_id: None,
        accepted_at_ms: None,
    }
}

#[test]
fn guide_directory_and_batch_use_only_current_project_accepted_records() {
    let mut facts = super::tests::facts();
    facts.accepted_guide = vec![
        record(facts.project_id.clone(), GuideStatus::Accepted, 1, "old"),
        record(
            facts.project_id.clone(),
            GuideStatus::Accepted,
            2,
            "current",
        ),
        record(facts.project_id.clone(), GuideStatus::Draft, 3, "pending"),
        record(
            crate::ProjectId::from("other".to_string()),
            GuideStatus::Accepted,
            4,
            "foreign",
        ),
    ];
    let before = facts.clone();
    let assembly = AgentContextAssembly::new(&facts).unwrap();
    assert_eq!(
        assembly.initial["guides"]["items"],
        json!([{"id":"guide:test","title":"Review failed execution"}])
    );
    let response = assembly
        .read_batch(&BatchContextRequest::Guides {
            ids: vec!["guide:test".into(), "missing".into()],
        })
        .unwrap();
    assert_eq!(response["items"][0]["result"]["body"], "current");
    assert_eq!(response["items"][0]["result"]["revision"], 2);
    assert_eq!(response["items"][1]["status"], "error");
    assert_eq!(facts, before);
    facts.accepted_guide.clear();
    let fresh = AgentContextAssembly::new(&facts).unwrap();
    assert_eq!(
        fresh
            .read_batch(&BatchContextRequest::Guides {
                ids: vec!["guide:test".into()]
            })
            .unwrap()["items"][0]["status"],
        "error"
    );
}

#[test]
fn guide_batch_is_bounded_and_oversized_item_does_not_erase_other_results() {
    let mut facts = super::tests::facts();
    facts.accepted_guide.push(record(
        facts.project_id.clone(),
        GuideStatus::Accepted,
        1,
        &"x".repeat(BATCH_TEXT_BYTES),
    ));
    let assembly = AgentContextAssembly::new(&facts).unwrap();
    assert!(
        assembly
            .read_batch(&BatchContextRequest::Guides { ids: vec![] })
            .is_err()
    );
    assert!(
        assembly
            .read_batch(&BatchContextRequest::Guides {
                ids: vec!["x".into(); 17]
            })
            .is_err()
    );
    let response = assembly
        .read_batch(&BatchContextRequest::Guides {
            ids: vec!["guide:test".into(), "missing".into()],
        })
        .unwrap();
    assert!(response.to_string().len() <= BATCH_TEXT_BYTES);
    assert_eq!(response["items"].as_array().unwrap().len(), 2);
    assert_eq!(response["items"][0]["status"], "error");
}
