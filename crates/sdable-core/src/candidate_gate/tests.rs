#![cfg(test)]
use super::*;
#[test]
fn replacing_the_single_gate_changes_configuration_basis() {
    let first = CandidateGate::new(vec!["pnpm".into(), "test".into()]).unwrap();
    let second = CandidateGate::new(vec!["cargo".into(), "test".into()]).unwrap();
    assert_ne!(first.configuration_basis, second.configuration_basis);
    let mut store = CandidateGateStore::default();
    store.replace_gate(ProjectId::from("p".to_string()), Some(first));
    store.replace_gate(ProjectId::from("p".to_string()), Some(second.clone()));
    assert_eq!(store.gate(&ProjectId::from("p".to_string())), Some(second));
}

#[test]
fn runtime_change_invalidates_the_gate_configuration_basis() {
    let gate = CandidateGate::new(vec!["pnpm".into(), "test".into()]).unwrap();

    assert_ne!(
        gate.bind_runtime("node-runtime-a").configuration_basis,
        gate.bind_runtime("node-runtime-b").configuration_basis
    );
}

#[test]
fn latest_exact_basis_result_controls_success() {
    let project = ProjectId::from("p".to_string());
    let change = ChangeId::from("c".to_string());
    let attempt = AttemptId::from("a".to_string());
    let configuration_basis = "config".to_string();
    let result = |outcome| CandidateGateResult {
        project_id: project.clone(),
        change_id: change.clone(),
        attempt_id: attempt.clone(),
        action_execution_id: ActionExecutionId::from(format!("op:{outcome:?}")),
        material_basis: "material".into(),
        configuration_basis: configuration_basis.clone(),
        outcome,
        reason: None,
    };
    let mut store = CandidateGateStore::default();
    store.record(result(CandidateGateOutcome::Succeeded));
    assert!(store.has_success(
        &project,
        &change,
        &attempt,
        "material",
        &configuration_basis
    ));
    store.record(result(CandidateGateOutcome::Failed));
    assert!(!store.has_success(
        &project,
        &change,
        &attempt,
        "material",
        &configuration_basis
    ));
}
