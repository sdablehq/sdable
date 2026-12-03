use crate::git::GitSession;
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::managed_storage::ManagedJson;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

pub(crate) mod cancellation;
mod cleanup;
pub(crate) mod generation;
mod process;
mod record;
mod recovery;
mod settlement;
mod use_lease;
pub(crate) use recovery::recover_project_materials;

pub(crate) struct MaterialContext<'a> {
    pub on_started: Option<&'a (dyn Fn() + Send + Sync)>,
    pub project_id: &'a sdable_core::ProjectId,
    pub change_id: Option<&'a sdable_core::authority::ChangeId>,
    pub database_path: &'a Path,
    pub owner: &'a str,
    pub request_id: &'a str,
}

pub(crate) struct MaterialOutcome<T> {
    pub operation: Result<T, ErrorInput>,
    pub cleanup: Result<(), ErrorInput>,
    pub execution_failure: Option<ErrorInput>,
}

impl<T> MaterialOutcome<T> {
    pub fn into_result(self) -> Result<T, ErrorInput> {
        let operation = match (self.operation, self.execution_failure) {
            (Ok(_), Some(error)) => Err(error),
            (Err(primary), Some(error)) => Err(with_cleanup(primary, error)),
            (result, None) => result,
        };
        match (operation, self.cleanup) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), Ok(())) | (Ok(_), Err(error)) => Err(error),
            (Err(primary), Err(cleanup)) => Err(with_cleanup(primary, cleanup)),
        }
    }
}

pub(crate) fn with_material<T>(
    git: &GitSession,
    source: &Path,
    context: &MaterialContext<'_>,
    commit: &str,
    source_ref: &str,
    work: impl FnOnce(
        &GitSession,
        &Path,
        &dyn sdable_core::command_execution::CommandExecutor,
    ) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    with_material_outcome(git, source, context, commit, source_ref, work).into_result()
}

pub(crate) fn with_material_outcome<T>(
    git: &GitSession,
    source: &Path,
    context: &MaterialContext<'_>,
    commit: &str,
    source_ref: &str,
    work: impl FnOnce(
        &GitSession,
        &Path,
        &dyn sdable_core::command_execution::CommandExecutor,
    ) -> Result<T, ErrorInput>,
) -> MaterialOutcome<T> {
    with_material_outcome_and_steps(
        git,
        source,
        context,
        commit,
        source_ref,
        &super::DirectSteps,
        work,
    )
}

pub(crate) fn with_material_and_steps<T>(
    git: &GitSession,
    source: &Path,
    context: &MaterialContext<'_>,
    commit: &str,
    source_ref: &str,
    steps: &impl super::DefinitionSteps,
    work: impl FnOnce(
        &GitSession,
        &Path,
        &dyn sdable_core::command_execution::CommandExecutor,
    ) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    with_material_outcome_and_steps(git, source, context, commit, source_ref, steps, work)
        .into_result()
}

fn with_material_outcome_and_steps<T>(
    git: &GitSession,
    source: &Path,
    context: &MaterialContext<'_>,
    commit: &str,
    source_ref: &str,
    steps: &impl super::DefinitionSteps,
    work: impl FnOnce(
        &GitSession,
        &Path,
        &dyn sdable_core::command_execution::CommandExecutor,
    ) -> Result<T, ErrorInput>,
) -> MaterialOutcome<T> {
    let scoped_git = git
        .with_business_scope(context.project_id.clone(), context.change_id.cloned())
        .with_receipt_owner(crate::git::ReceiptOwner {
            project_id: context.project_id.clone(),
            command_id: context.request_id.to_owned(),
        });
    let git = &scoped_git;
    if let Err(error) = steps.begin("prepareWorkspace") {
        return MaterialOutcome {
            operation: Err(error),
            cleanup: Ok(()),
            execution_failure: None,
        };
    }
    let owner = context.owner;
    let mut registered_generation = None;
    let execution = (|| {
        let mut repo = sdable_core::session::DefinitionPlanRepository::open(
            context.database_path,
            context.project_id,
        )
        .map_err(ErrorInput::source)?;
        if repo
            .material_generation(owner)
            .map_err(ErrorInput::source)?
            .is_some()
        {
            recover_material(git, source, context)?;
            if repo
                .material_generation(owner)
                .map_err(ErrorInput::source)?
                .is_some()
            {
                return Err(failure("Definition material generation remains unsettled"));
            }
        }
        let generation = sdable_core::managed_storage::Revision::fresh()
            .map_err(ErrorInput::from)?
            .as_str()
            .to_owned();
        let source_path = source.canonicalize().map_err(ErrorInput::from)?;
        let common = git
            .git_common_directory(&source_path)
            .map_err(ErrorInput::source)?;
        let basis = sdable_core::session::DefinitionMaterialBasis {
            source: source_path,
            common,
            commit: commit.to_owned(),
        };
        repo.register_material_generation(owner, &generation, context.request_id, &basis)
            .map_err(ErrorInput::source)?;
        registered_generation = Some(generation.clone());
        let (scope, fresh, store) = repo.publish_material_generation(owner, &generation, |_| {
            (|| {
                let scope =
                    record::Scope::new(git, source, owner, context.request_id, &generation)?;
                let fresh = scope.fresh(owner, commit, source_ref)?;
                let store = scope.open(fresh.clone())?;
                Ok::<_, ErrorInput>((scope, fresh, store))
            })()
        })?;
        Ok::<_, ErrorInput>((
            Arc::new(Execution {
                scope,
                store,
                command_failure: Mutex::new(None),
                closing: AtomicBool::new(false),
                cancelled: Arc::new(AtomicBool::new(false)),
                database_path: context.database_path.to_owned(),
                project_id: context.project_id.clone(),
            }),
            fresh,
        ))
    })();
    let (execution, fresh) = match execution {
        Ok(value) => value,
        Err(error) => {
            let cleanup = match registered_generation {
                Some(generation) => {
                    recover_material_expected(git, source, context, Some(&generation))
                }
                None => Ok(()),
            };
            return MaterialOutcome {
                operation: Err(owner_failure(source, owner, error)),
                cleanup,
                execution_failure: None,
            };
        }
    };
    if let Some(on_started) = context.on_started {
        on_started();
    }
    let _registration = match cancellation::register(&execution, owner, &fresh.generation) {
        Ok(registration) => registration,
        Err(error) => {
            return MaterialOutcome {
                operation: Err(error),
                cleanup: settlement::finish(context, git, execution, &fresh.generation),
                execution_failure: None,
            };
        }
    };
    let executor = process::executor(Arc::clone(&execution));
    let material_git = git.with_executor(executor.clone());
    {
        let mut operation = crate::response::unwind::sync(
            "definitionMaterial",
            std::panic::AssertUnwindSafe(|| {
                let workspace = material_git
                    .ensure_workspace_at_commit(
                        &execution.scope.source,
                        &fresh.workspace_id,
                        commit,
                        Some(source_ref),
                    )
                    .map_err(ErrorInput::source)?;
                work(&material_git, &workspace.path, executor.as_ref())
            }),
        )
        .map_err(ErrorInput::from)
        .and_then(|result| result);
        if operation.is_ok() {
            if let Err(error) = steps.begin("finish") {
                operation = Err(error);
            }
        }
        execution.closing.store(true, Ordering::SeqCst);
        drop(material_git);
        drop(executor);
        let execution_failure = execution.take_command_failure();
        let cleanup = settlement::finish(context, git, execution, &fresh.generation);
        MaterialOutcome {
            operation,
            cleanup,
            execution_failure,
        }
    }
}

pub(crate) fn recover_material(
    git: &GitSession,
    source: &Path,
    context: &MaterialContext<'_>,
) -> Result<(), ErrorInput> {
    recover_material_expected(git, source, context, None)
}

fn recover_material_expected(
    git: &GitSession,
    source: &Path,
    context: &MaterialContext<'_>,
    expected: Option<&str>,
) -> Result<(), ErrorInput> {
    let owner = context.owner;
    let repo = sdable_core::session::DefinitionPlanRepository::open(
        context.database_path,
        context.project_id,
    )
    .map_err(ErrorInput::source)?;
    let Some(generation) = repo
        .material_generation(owner)
        .map_err(ErrorInput::source)?
    else {
        return Ok(());
    };
    if expected.is_some_and(|id| {
        id != generation.generation || generation.request_id != context.request_id
    }) {
        return Err(failure(
            "Definition material generation changed during setup; retaining it",
        ));
    }
    let scoped_git = git
        .with_business_scope(context.project_id.clone(), context.change_id.cloned())
        .with_receipt_owner(crate::git::ReceiptOwner {
            project_id: context.project_id.clone(),
            command_id: generation.request_id.clone(),
        });
    let git = &scoped_git;
    let root = source
        .join(".sdable/runtime/definition")
        .join(&generation.generation);
    if !root.join("owner.json").exists() {
        return settlement::finish_missing(context, git, source, &generation);
    }
    if !root.is_dir() {
        return Err(failure(
            "Registered Definition generation has no verifiable runtime record; retaining original reference",
        ));
    }
    let scope = record::Scope::new(
        git,
        source,
        owner,
        &generation.request_id,
        &generation.generation,
    )
    .map_err(|error| owner_failure(source, owner, error))?;
    let Some(store) = scope
        .existing(owner)
        .map_err(|error| owner_failure(source, owner, error))?
    else {
        return Err(failure(
            "Registered Definition generation has no runtime record; retaining original reference",
        ));
    };
    let execution = Arc::new(Execution {
        scope,
        store,
        command_failure: Mutex::new(None),
        closing: AtomicBool::new(true),
        cancelled: Arc::new(AtomicBool::new(false)),
        database_path: context.database_path.to_owned(),
        project_id: context.project_id.clone(),
    });
    settlement::finish(context, git, execution, &generation.generation)
}

struct Execution {
    scope: record::Scope,
    store: ManagedJson<record::Record>,
    command_failure: Mutex<Option<ErrorInput>>,
    closing: AtomicBool,
    cancelled: Arc<AtomicBool>,
    database_path: PathBuf,
    project_id: sdable_core::ProjectId,
}

impl Execution {
    fn resource_failure(&self, error: ErrorInput, phase: &str, purpose: &str) -> ErrorInput {
        let mut error = ErrorScope::named("defineChangeFailed").capture(error);
        error.context["ownerRecord"] = serde_json::json!(self.scope.record);
        error.context["materialPhase"] = serde_json::json!(phase);
        error.context["commandPurpose"] = serde_json::json!(purpose);
        error.context["lockHolder"] = serde_json::json!("unknown");
        error.context["retryable"] = serde_json::json!(true);
        match self.snapshot() {
            Ok(record) => {
                error.context["materialOwner"] = serde_json::json!(record.owner);
                error.context["materialGeneration"] = serde_json::json!(record.generation);
                error.context["materialWorkspace"] = serde_json::json!(record.workspace_id);
                error.context["registeredProcess"] = serde_json::json!(record.process);
                error.context["launchPending"] = serde_json::json!(record.launch_pending);
            }
            Err(diagnostic) => {
                error.handling_failed(ErrorScope::named("errorHandlingFailed").capture(diagnostic))
            }
        }
        error.into()
    }

    fn snapshot(&self) -> Result<record::Record, ErrorInput> {
        self.store
            .verified_snapshot()
            .map(|snapshot| snapshot.value)
            .map_err(ErrorInput::from)
    }

    fn replace(&self, next: record::Record) -> Result<(), ErrorInput> {
        let snapshot = self.store.verified_snapshot().map_err(ErrorInput::from)?;
        self.store
            .update(&snapshot.revision, |record| {
                *record = next;
                Ok(())
            })
            .map(|_| ())
            .map_err(ErrorInput::from)
    }

    fn retain_command_failure(&self, error: ErrorInput) {
        if let Ok(mut failure) = self.command_failure.lock() {
            if failure.is_none() {
                *failure = Some(error);
            }
        }
    }

    fn take_command_failure(&self) -> Option<ErrorInput> {
        self.command_failure
            .lock()
            .ok()
            .and_then(|mut failure| failure.take())
    }
}

fn failure(message: impl Into<String>) -> ErrorInput {
    ErrorScope::named("defineChangeFailed")
        .message(message)
        .into()
}

fn owner_failure(source: &Path, owner: &str, error: ErrorInput) -> ErrorInput {
    let mut error = ErrorScope::named("defineChangeFailed").capture(error);
    error.context["materialOwner"] = serde_json::json!(owner);
    error.context["source"] = serde_json::json!(source);
    error.into()
}

fn with_cleanup(primary: ErrorInput, cleanup: ErrorInput) -> ErrorInput {
    ErrorInput::combined(
        "Definition material operation has an additional resource failure",
        vec![primary, cleanup],
    )
}

#[cfg(test)]
mod tests;
