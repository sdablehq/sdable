#![cfg(test)]
use super::*;

#[test]
fn recovery_requires_previous_start_guard_to_exit() {
    let registry = Arc::new(Mutex::new(ExecutionRegistry::default()));
    let project = ProjectId::from("project:admission-test".to_owned());
    let change = sdable_core::authority::ChangeId::from("change:admission-test".to_owned());
    {
        let mut locked = registry.lock().unwrap();
        register_start(&mut locked, &project, Some(&change), false).unwrap();
        assert!(register_start(&mut locked, &project, Some(&change), true).is_err());
        register_start(&mut locked, &project, Some(&change), false).unwrap();
    }
    let first = ProjectExecutionStartGuard {
        registry: registry.clone(),
        project_id: project.clone(),
        change_id: Some(change.clone()),
    };
    let second = ProjectExecutionStartGuard {
        registry: registry.clone(),
        project_id: project.clone(),
        change_id: Some(change.clone()),
    };
    drop(first);
    assert!(register_start(&mut registry.lock().unwrap(), &project, Some(&change), true).is_err());
    drop(second);
    register_start(&mut registry.lock().unwrap(), &project, Some(&change), true).unwrap();
    assert!(register_start(&mut registry.lock().unwrap(), &project, Some(&change), true).is_err());
    let recovery = ProjectExecutionStartGuard {
        registry: registry.clone(),
        project_id: project.clone(),
        change_id: Some(change.clone()),
    };
    drop(recovery);
    assert!(
        !registry
            .lock()
            .unwrap()
            .has_change_starts(&project, &change)
    );
}

#[test]
fn another_change_start_does_not_hold_this_change_drain() {
    let registry = Arc::new(Mutex::new(ExecutionRegistry::default()));
    let project = ProjectId::from("project:change-drain-test".to_owned());
    let first = sdable_core::authority::ChangeId::from("change:first".to_owned());
    let second = sdable_core::authority::ChangeId::from("change:second".to_owned());
    {
        let mut locked = registry.lock().unwrap();
        locked.begin_scoped_start(&project, Some(&first)).unwrap();
        locked.finish_scoped_start(&project, Some(&first));
        locked.begin_scoped_start(&project, Some(&second)).unwrap();
    }

    tauri::async_runtime::block_on(wait_for_change_starts(
        registry.clone(),
        project.clone(),
        first,
    ))
    .unwrap();

    assert!(registry.lock().unwrap().has_change_starts(&project, &second));
}
