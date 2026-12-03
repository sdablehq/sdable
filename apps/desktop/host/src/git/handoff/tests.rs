#![cfg(test)]
use super::*;
use sdable_core::error::ErrorInput;

fn basis() -> GitHandoffBasis {
    GitHandoffBasis {
        project_id: "project:handoff".to_owned().into(),
        change_id: Some("change:handoff".to_owned().into()),
        command_id: "execution:seal:request".into(),
        workspace: PathBuf::from("/workspace/change"),
        session_id: Some("session:handoff".to_owned().into()),
        turn_id: Some("turn:handoff".to_owned().into()),
        attempt_id: Some("attempt:handoff".to_owned().into()),
        expected_head: Some("a".repeat(40)),
        revision: Some(7),
        definition_revision: Some(3),
        definition_fingerprint: Some("semantic:definition".into()),
    }
}

fn facts() -> HandoffFacts {
    HandoffFacts {
        command_id: Some("execution:seal:request".into()),
        session_id: Some("session:handoff".to_owned().into()),
        turn_id: Some("turn:handoff".to_owned().into()),
        attempt_id: Some("attempt:handoff".to_owned().into()),
        expected_head: Some("a".repeat(40)),
        revision: Some(7),
        workspace: Some(PathBuf::from("/workspace/change")),
        definition_revision: Some(3),
        definition_fingerprint: Some("semantic:definition".into()),
    }
}

fn rejected_fact(error: GitMaterialError) -> String {
    let error = ErrorInput::source(error);
    let scoped = error
        .find_source::<sdable_core::error::ScopedError>()
        .expect("gitBasisChanged diagnostic");
    assert_eq!(
        scoped.code,
        sdable_core::error::ErrorScope::named("gitBasisChanged")
            .descriptor()
            .code
    );
    scoped.context["fact"]
        .as_str()
        .expect("the rejection names the changed fact")
        .to_owned()
}

#[test]
fn unchanged_facts_admit_the_original_business_commit() {
    basis().verify(&facts()).expect("unchanged facts");
}

#[test]
fn command_identity_change_is_rejected_with_its_own_fact() {
    let current = HandoffFacts {
        command_id: Some("execution:seal:other".into()),
        ..facts()
    };
    assert_eq!(
        rejected_fact(basis().verify(&current).expect_err("command changed")),
        "commandId"
    );
}

#[test]
fn revision_change_is_rejected_without_committing() {
    let current = HandoffFacts {
        revision: Some(8),
        ..facts()
    };
    assert_eq!(
        rejected_fact(basis().verify(&current).expect_err("revision changed")),
        "revision"
    );
}

#[test]
fn session_turn_or_attempt_identity_change_is_rejected() {
    for (mutated, fact) in [
        (
            HandoffFacts {
                session_id: Some("session:other".to_owned().into()),
                ..facts()
            },
            "sessionId",
        ),
        (
            HandoffFacts {
                turn_id: Some("turn:other".to_owned().into()),
                ..facts()
            },
            "turnId",
        ),
        (
            HandoffFacts {
                attempt_id: Some("attempt:other".to_owned().into()),
                ..facts()
            },
            "attemptId",
        ),
    ] {
        assert_eq!(
            rejected_fact(basis().verify(&mutated).expect_err("identity changed")),
            fact
        );
    }
}

#[test]
fn workspace_change_is_rejected_with_its_own_fact() {
    let current = HandoffFacts {
        workspace: Some(PathBuf::from("/workspace/other")),
        ..facts()
    };
    assert_eq!(
        rejected_fact(basis().verify(&current).expect_err("workspace changed")),
        "workspace"
    );
}

#[test]
fn definition_identity_change_is_rejected_with_its_own_fact() {
    for current in [
        HandoffFacts {
            definition_revision: Some(4),
            ..facts()
        },
        HandoffFacts {
            definition_fingerprint: Some("semantic:other".into()),
            ..facts()
        },
    ] {
        assert_eq!(
            rejected_fact(basis().verify(&current).expect_err("definition changed")),
            "definition"
        );
    }
}

#[test]
fn expected_head_change_is_rejected_with_the_observed_material_fact() {
    let current = HandoffFacts {
        expected_head: Some("b".repeat(40)),
        ..facts()
    };
    assert_eq!(
        rejected_fact(basis().verify(&current).expect_err("head changed")),
        "expectedHead"
    );
}
