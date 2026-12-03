#![cfg(test)]
use super::*;
use crate::session::{AgentIntent, AgentTurnStatus, IntentPromptSnapshot, TurnId};

fn review_snapshot() -> IntentPromptSnapshot {
    IntentPromptSnapshot {
        intent: AgentIntent::Review,
        configuration_revision: 1,
        prompt: crate::evidence::review::POLICY.into(),
        subagent_model_preference: None,
    }
}

#[test]
fn continuation_preflight_requires_original_intent_and_bound_configuration() {
    let mut f = fixture();
    let (mut sessions, reviewer_id) = reviewer(&f, &f.request);
    let reviewer = sessions.session(&reviewer_id).unwrap();
    sessions
        .record_model_selection(
            &reviewer_id,
            "model".into(),
            reviewer.revision,
            "model".into(),
            Some("high".into()),
            Some("standard".into()),
        )
        .unwrap();
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &sessions, &reviewer_id, &f.input)
        .unwrap();
    let initial = TurnId::from("original".to_owned());
    sessions
        .begin_turn(
            initial.clone(),
            &reviewer_id,
            "model".into(),
            Some("high".into()),
            Some("standard".into()),
            Some("requestApproval".into()),
            "input".into(),
            "event".into(),
            30,
        )
        .unwrap();
    let mut missing = sessions.clone();
    missing
        .finish_turn(
            &initial,
            AgentTurnStatus::Failed,
            None,
            Some("failed".into()),
            31,
        )
        .unwrap();
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    let session = missing.session(&reviewer_id).unwrap();
    assert!(
        AuthorityRepository::review_continuation_input(
            &session,
            &missing,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_err()
    );
    sessions
        .bind_turn_intent(&initial, review_snapshot())
        .unwrap();
    sessions
        .finish_turn(
            &initial,
            AgentTurnStatus::Failed,
            None,
            Some("failed".into()),
            31,
        )
        .unwrap();
    let session = sessions.session(&reviewer_id).unwrap();
    assert!(
        AuthorityRepository::review_continuation_input(
            &session,
            &sessions,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_ok()
    );
    let mut unsupported_permission = serde_json::to_value(&sessions).unwrap();
    unsupported_permission["turns"][initial.as_str()]["permissionMode"] = "approveForMe".into();
    let unsupported_permission: SessionStore =
        serde_json::from_value(unsupported_permission).unwrap();
    let error = AuthorityRepository::review_continuation_input(
        &session,
        &unsupported_permission,
        &authority,
        &work.review_facts(),
        "basis",
    )
    .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("permission is unavailable or unsupported")
    );
    let mut historical = serde_json::to_value(&sessions).unwrap();
    historical["turns"][initial.as_str()]["intentSnapshot"]["intent"] = "execute".into();
    let historical: SessionStore = serde_json::from_value(historical).unwrap();
    assert!(
        AuthorityRepository::review_continuation_input(
            &session,
            &historical,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_err()
    );
    let mut missing_permission = serde_json::to_value(&sessions).unwrap();
    missing_permission["turns"][initial.as_str()]["permissionMode"] = serde_json::Value::Null;
    let missing_permission: SessionStore = serde_json::from_value(missing_permission).unwrap();
    assert!(
        AuthorityRepository::review_continuation_input(
            &session,
            &missing_permission,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_err()
    );
    for (model, effort, tier) in [
        ("other", Some("high"), Some("standard")),
        ("model", Some("low"), Some("standard")),
        ("model", Some("high"), Some("other")),
    ] {
        let mut changed = sessions.clone();
        changed
            .record_model_selection(
                &reviewer_id,
                format!("selection:{model}:{effort:?}:{tier:?}"),
                session.revision,
                model.into(),
                effort.map(str::to_owned),
                tier.map(str::to_owned),
            )
            .unwrap();
        let changed_session = changed.session(&reviewer_id).unwrap();
        assert!(
            AuthorityRepository::review_continuation_input(
                &changed_session,
                &changed,
                &authority,
                &work.review_facts(),
                "basis"
            )
            .is_err()
        );
    }
}

#[test]
fn settlement_accepts_completed_old_policy_but_rejects_unfinished_old_policy() {
    for decision in [None, Some(true), Some(false)] {
        let mut f = fixture();
        let (mut sessions, reviewer_id) = reviewer(&f, &f.request);
        f.repository
            .admit_evidence_review_session(
                &f.request,
                &f.sessions,
                &sessions,
                &reviewer_id,
                &f.input,
            )
            .unwrap();
        let turn = TurnId::from("review".to_owned());
        sessions
            .begin_turn(
                turn.clone(),
                &reviewer_id,
                "model".into(),
                None,
                None,
                Some("requestApproval".into()),
                "input".into(),
                "event".into(),
                30,
            )
            .unwrap();
        let session = sessions.session(&reviewer_id).unwrap();
        if let Some(approved) = decision {
            let result = crate::evidence::review::ReviewResult {
                codebase: crate::evidence::review::CodebaseVerdict {
                    summary: Some("代码复核结果".into()),
                    approved,
                    reason: "核查了当前材料".into(),
                },
                verdicts: vec![],
            };
            f.repository
                .submit_evidence_review_for_turn(
                    &session,
                    &turn,
                    &sessions,
                    f.change.revision,
                    |_| Ok("basis".into()),
                    result,
                )
                .unwrap();
        }
        f.repository
            .seed_domains_for_test(
                &f.input.project_id,
                &FixtureSelection::Change(f.change.id.clone()),
                |work| {
                    work.evidence
                        .reviews
                        .get_mut(&reviewer_id)
                        .unwrap()
                        .policy_digest = "previous-policy".into();
                    Ok(())
                },
            )
            .unwrap();
        let (authority, work) = f
            .repository
            .read_change_fixture(&f.input.project_id, &f.change.id)
            .unwrap();
        assert!(
            AuthorityRepository::review_input_for_turn(
                &session,
                &turn,
                &sessions,
                &authority,
                &work.review_facts(),
                "basis"
            )
            .is_err()
        );
        sessions
            .finish_turn(
                &turn,
                AgentTurnStatus::Failed,
                None,
                Some("transport failed".into()),
                31,
            )
            .unwrap();
        let (authority, work) = f
            .repository
            .read_change_fixture(&f.input.project_id, &f.change.id)
            .unwrap();
        let result = AuthorityRepository::review_input_for_settlement(
            &session,
            &turn,
            &sessions,
            &authority,
            &work.review_facts(),
            "basis",
        );
        assert_eq!(result.is_ok(), decision.is_some());
        assert!(
            AuthorityRepository::review_input_for_settlement(
                &session,
                &turn,
                &sessions,
                &authority,
                &work.review_facts(),
                "changed-basis"
            )
            .is_err()
        );
        assert_eq!(
            work.evidence
                .review_for_session(&reviewer_id)
                .unwrap()
                .result
                .as_ref()
                .map(|r| r.codebase.approved),
            decision
        );
    }
}
