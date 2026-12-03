#![cfg(test)]
use super::*;
use crate::{
    commands::attempt_runtime_lifecycle::adopt_explicit_runtime,
    control_plane::preview::PreviewController,
};
use sdable_core::{
    action::{ActionStepStatus, startup},
    runtime::*,
};
use std::{cell::Cell, sync::Arc, time::Duration};

fn input(
    approval: &RecoveryApproval,
    ids: &[&str],
    revision: u64,
) -> startup_execution::StartupInput {
    let services = ids
        .iter()
        .map(|id| {
            let mut service = crate::preview_provider::tests::service();
            service.id = ServiceId::parse(*id).unwrap();
            if *id == "web" {
                service.configuration.depends_on_service_ids =
                    vec![ServiceId::parse("api").unwrap()];
            }
            service
        })
        .collect::<Vec<_>>();
    startup_execution::StartupInput {
        selection: ChangeRuntimeSelection {
            project_id: approval.project_id.clone(),
            change_id: approval.change_id.clone(),
            inherit_project_defaults: false,
            selected_service_ids: services
                .last()
                .map(|service| vec![service.id.clone()])
                .unwrap_or_default(),
            revision,
            updated_at_ms: revision,
        },
        services,
        node_basis: Some("node:test".into()),
        node: Some(sdable_core::node_runtime::NodeExecutionBasis {
            command: "/bin/sh".into(),
            version: "fixture".into(),
            digest: "node:test".into(),
        }),
        node_status: None,
        workspace_command: Some("exit 7".into()),
        reuse_runtime: true,
    }
}

async fn prepare(
    _git: &crate::git::GitSession,
    runtime: &PreviewController,
    approval: &RecoveryApproval,
    command: &str,
    at: u64,
) -> WorkspacePreparation {
    let project = &approval.project_id;
    let node = approval.startup.node.as_ref().unwrap();
    let mut run = runtime
        .update_store(project, |store| {
            store
                .set_workspace_command(project.clone(), command.into())
                .map_err(ErrorInput::message)?;
            store
                .begin_workspace_preparation_with_command(
                    project,
                    &approval.attempt_id,
                    &approval.git.path,
                    &WorkspacePreparationBasis {
                        workspace_id: approval.workspace_id.clone(),
                        revision: approval.workspace_revision,
                    },
                    node.digest.clone(),
                    at,
                    approval.startup.workspace_command.clone(),
                )
                .map_err(ErrorInput::message)
        })
        .unwrap()
        .unwrap();
    let output = crate::commands::workspace_preparation::run_workspace_command(
        &approval.git.path,
        &run.command,
        Some(node),
        Duration::from_secs(5),
    )
    .await
    .unwrap();
    run.status = if output.status.success() {
        WorkspacePreparationStatus::Succeeded
    } else {
        WorkspacePreparationStatus::Failed
    };
    run.exit_code = output.status.code();
    run.finished_at_ms = Some(at + 1);
    run.output = String::from_utf8(output.stdout).unwrap();
    run.error = (!output.status.success()).then(|| "fixture preparation exited nonzero".into());
    runtime
        .update_store(project, |store| {
            store
                .finish_workspace_preparation(run.clone())
                .map_err(ErrorInput::message)
        })
        .unwrap();
    run
}

fn stop_bindings(runtime: &PreviewController, project: &ProjectId, attempt: &AttemptId) {
    runtime
        .update_store(project, |store| {
            for mut binding in store.bindings_for_attempt(attempt) {
                binding.state = ServiceRuntimeState::Stopped;
                store.put_binding(binding);
            }
            Ok(())
        })
        .unwrap();
}

fn complete_step(
    steps: &mut [sdable_core::action::ActionStep],
    key: &str,
    at: u64,
) -> Result<(), String> {
    startup::transition(steps, key, ActionStepStatus::Active, at, None)?;
    startup::transition(steps, key, ActionStepStatus::Completed, at + 1, None)
}

#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root drives the production async admission boundary and a finite shell command"
)]
#[test]
fn registered_recovery_retry_adopts_approved_graph_after_failed_preparation() {
    for (old_services, approved_services, changed_pending_approval) in [
        (&[][..], &["api", "web"][..], false),
        (&["legacy"][..], &["api", "web"][..], false),
        (&["legacy"][..], &["api", "web"][..], true),
        (&["legacy"][..], &[][..], false),
    ] {
        let (fixture, before, mut approval, lease, coordinator) = missing();
        let old = input(&approval, old_services, 1);
        let approved = input(&approval, approved_services, 2);
        approval.startup = if changed_pending_approval {
            old.clone()
        } else {
            approved.clone()
        };
        let path = fixture._root.path().join("recovery-runtime.sqlite3");
        sdable_core::project_storage::ProjectDatabase::create(&path, &fixture.project).unwrap();
        let runtime = Arc::new(PreviewController::new());
        runtime.register(&fixture.project, path.clone()).unwrap();
        let old_basis = runtime
            .update_store(&fixture.project, |store| {
                let basis = store.adopt_runtime_basis(
                    &old.selection,
                    approval.attempt_id.clone(),
                    old.services.clone(),
                    old.node_basis.clone(),
                    1,
                )?;
                store.begin_runtime_services(&basis, &approval.git.path)?;
                Ok(basis)
            })
            .unwrap();
        stop_bindings(&runtime, &fixture.project, &approval.attempt_id);

        let (basis, receipt) = material::prepare(
            &coordinator,
            &fixture.controller,
            &approval,
            "recover-startup",
            &lease,
        )
        .unwrap();
        approval.startup = approved;
        approval.continuation = Some(RecoveryContinuation {
            command_id: "recover-startup".into(),
            receipt_id: receipt.id.clone(),
            basis: basis.clone(),
        });
        let (same_basis, same_receipt) = material::prepare(
            &coordinator,
            &fixture.controller,
            &approval,
            "recover-startup",
            &lease,
        )
        .unwrap();
        assert_eq!(same_basis, basis);
        assert_eq!(same_receipt.id, receipt.id);
        material::rebuild(
            &coordinator,
            &fixture.controller,
            &fixture.source,
            &approval,
            &basis,
            &receipt,
            &lease,
        )
        .unwrap();
        let registered = material::commit(
            &coordinator.session(),
            &fixture.controller,
            &fixture.source,
            &approval,
            "recover-startup",
            &basis,
            &receipt,
            &lease,
        )
        .unwrap();
        approval.workspace_revision = registered.workspace.revision;
        std::fs::write(approval.git.path.join("keep-after-recovery"), "retained").unwrap();

        tauri::async_runtime::block_on(async {
            let git = coordinator.session();
            let failed = prepare(&git, &runtime, &approval, "exit 7", 10).await;
            assert_eq!(failed.status, WorkspacePreparationStatus::Failed);
            assert_eq!(failed.exit_code, Some(7));
            assert_eq!(
                runtime
                    .snapshot(&fixture.project)
                    .unwrap()
                    .runtime_basis(&approval.attempt_id),
                Some(old_basis.clone())
            );
            runtime.remove(&fixture.project).unwrap();
            let runtime = Arc::new(PreviewController::new());
            runtime.register(&fixture.project, path).unwrap();
            let retried = prepare(
                &git,
                &runtime,
                &approval,
                "printf prepared > prepared.txt",
                20,
            )
            .await;
            assert_eq!(retried.status, WorkspacePreparationStatus::Succeeded);
            assert_eq!(retried.run_count, 2);
            assert_eq!(retried.command, "printf prepared > prepared.txt");

            let _lifecycle = runtime.begin_lifecycle(&approval.attempt_id).unwrap();
            let cleanup_error =
                sdable_core::error::ErrorScope::named("previewServiceStartupFailed")
                    .message("old supervisor exit remains unknown");
            let error = adopt_explicit_runtime(
                &runtime,
                &approval.attempt_id,
                &approval.git.path,
                &approval.startup,
                async { Err(cleanup_error.clone().into()) },
            )
            .await
            .unwrap_err();
            let forwarded =
                sdable_core::error::ErrorScope::named("changeStartupFailed").capture(error);
            assert_eq!(forwarded.error_id(), cleanup_error.error_id());
            assert_eq!(
                runtime
                    .snapshot(&fixture.project)
                    .unwrap()
                    .runtime_basis(&approval.attempt_id),
                Some(old_basis)
            );

            let closed = Cell::new(0);
            let (adopted, bindings) = adopt_explicit_runtime(
                &runtime,
                &approval.attempt_id,
                &approval.git.path,
                &approval.startup,
                async {
                    closed.set(closed.get() + 1);
                    stop_bindings(&runtime, &fixture.project, &approval.attempt_id);
                    Ok(())
                },
            )
            .await
            .unwrap();
            assert_eq!(closed.get(), 1);
            assert_eq!(adopted.effective_services, approval.startup.services);
            assert_eq!(
                bindings
                    .iter()
                    .map(|binding| binding.service_id.as_str())
                    .collect::<Vec<_>>(),
                approved_services
            );
            let mut steps = startup::recovery_plan(&approval.startup.services).unwrap();
            for key in [
                "preflight",
                "workspaceUsers",
                "workspaceRebuild",
                "workspaceCommit",
                "managedTools",
                "workspacePreparation",
            ] {
                complete_step(&mut steps, key, 30).unwrap();
            }
            assert!(
                startup::transition(
                    &mut steps,
                    "agentStartup",
                    ActionStepStatus::Active,
                    31,
                    None
                )
                .is_err()
            );
            complete_step(&mut steps, "runtimeRecovery", 31).unwrap();
            if !bindings.is_empty() {
                complete_step(&mut steps, "tiltStartup", 31).unwrap();
            } else {
                assert!(adopted.node_runtime_basis.is_none());
            }
            runtime
                .update_store(&fixture.project, |store| {
                    for mut binding in bindings {
                        complete_step(
                            &mut steps,
                            &startup::service_key(binding.service_id.as_str()),
                            32,
                        )
                        .map_err(ErrorInput::message)?;
                        binding.state = ServiceRuntimeState::Ready;
                        store.put_binding(binding);
                    }
                    Ok(())
                })
                .unwrap();
            startup::transition(
                &mut steps,
                "agentStartup",
                ActionStepStatus::Active,
                33,
                None,
            )
            .unwrap();
            let (reused, _) = adopt_explicit_runtime(
                &runtime,
                &approval.attempt_id,
                &approval.git.path,
                &approval.startup,
                async { panic!("matching committed input must not close existing resources") },
            )
            .await
            .unwrap();
            assert_eq!(reused, adopted);
            if !adopted.effective_services.is_empty() {
                for (state, allow_reuse) in [
                    (ServiceRuntimeState::Stopped, true),
                    (ServiceRuntimeState::Ready, false),
                ] {
                    runtime
                        .update_store(&fixture.project, |store| {
                            for service in &adopted.effective_services {
                                let mut binding =
                                    store.binding(&approval.attempt_id, &service.id).unwrap();
                                binding.state = state;
                                store.put_binding(binding);
                            }
                            Ok(())
                        })
                        .unwrap();
                    let previous_bindings = runtime
                        .snapshot(&fixture.project)
                        .unwrap()
                        .bindings_for_attempt(&approval.attempt_id);
                    let mut next_input = approval.startup.clone();
                    next_input.reuse_runtime = allow_reuse;
                    assert!(
                        adopt_explicit_runtime(
                            &runtime,
                            &approval.attempt_id,
                            &approval.git.path,
                            &next_input,
                            async { Err(cleanup_error.clone().into()) },
                        )
                        .await
                        .is_err()
                    );
                    let retained = runtime.snapshot(&fixture.project).unwrap();
                    assert_eq!(
                        retained.runtime_basis(&approval.attempt_id),
                        Some(adopted.clone())
                    );
                    assert_eq!(
                        retained.bindings_for_attempt(&approval.attempt_id),
                        previous_bindings
                    );
                    let closed = Cell::new(false);
                    let (same_basis, _) = adopt_explicit_runtime(
                        &runtime,
                        &approval.attempt_id,
                        &approval.git.path,
                        &next_input,
                        async {
                            closed.set(true);
                            stop_bindings(&runtime, &fixture.project, &approval.attempt_id);
                            Ok(())
                        },
                    )
                    .await
                    .unwrap();
                    assert!(closed.get());
                    assert_eq!(same_basis, adopted);
                }
            }
            assert_eq!(
                std::fs::read_to_string(approval.git.path.join("keep-after-recovery")).unwrap(),
                "retained"
            );
            assert_eq!(
                std::fs::read_to_string(approval.git.path.join("prepared.txt")).unwrap(),
                "prepared"
            );
            let current = fixture
                .controller
                .authority
                .read_owned(&fixture.project, |authority| {
                    authority
                        .change(&fixture.project, &fixture.change)
                        .map_err(ErrorInput::from)
                })
                .unwrap();
            assert_eq!(current.workspace, registered.workspace);
            assert_eq!(current.attempt_id, before.attempt_id);
            assert_eq!(current.frozen_definition, before.frozen_definition);
            let history = runtime
                .snapshot(&fixture.project)
                .unwrap()
                .workspace_preparations(&fixture.project);
            assert_eq!(history.len(), 2);
            let historical_failure = history
                .iter()
                .find(|run| run.run_count == failed.run_count)
                .unwrap();
            assert_eq!(
                historical_failure.status,
                WorkspacePreparationStatus::Failed
            );
            assert_eq!(historical_failure.exit_code, Some(7));
            assert_eq!(historical_failure.workspace_basis, failed.workspace_basis);
            if changed_pending_approval {
                let original: RecoveryIntent = serde_json::from_str(&basis.material_basis).unwrap();
                assert_eq!(original.approval.startup.services, old.services);
                assert_ne!(
                    original.approval.startup.services,
                    adopted.effective_services
                );
            }
        });
    }
}
