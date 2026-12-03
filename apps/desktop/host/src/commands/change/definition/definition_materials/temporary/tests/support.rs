#![cfg(test)]
use super::*;

pub(super) fn test_project(source: &Path) -> (sdable_core::ProjectId, PathBuf) {
    let project = sdable_core::ProjectId::from("definition-material-test".to_owned());
    let directory = source.join(".sdable");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("project-test.sqlite");
    if !path.exists() {
        sdable_core::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    }
    (project, path)
}

pub(super) fn with_material<T>(
    git: &GitSession,
    source: &Path,
    owner: &str,
    commit: &str,
    source_ref: &str,
    work: impl FnOnce(
        &GitSession,
        &Path,
        &dyn sdable_core::command_execution::CommandExecutor,
    ) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    with_material_outcome(git, source, owner, commit, source_ref, work).into_result()
}

pub(super) fn with_material_outcome<T>(
    git: &GitSession,
    source: &Path,
    owner: &str,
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
        owner,
        commit,
        source_ref,
        &super::super::super::DirectSteps,
        work,
    )
}

pub(super) fn with_material_and_steps<T>(
    git: &GitSession,
    source: &Path,
    owner: &str,
    commit: &str,
    source_ref: &str,
    steps: &impl super::super::super::DefinitionSteps,
    work: impl FnOnce(
        &GitSession,
        &Path,
        &dyn sdable_core::command_execution::CommandExecutor,
    ) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    with_material_outcome_and_steps(git, source, owner, commit, source_ref, steps, work)
        .into_result()
}

pub(super) fn with_material_outcome_and_steps<T>(
    git: &GitSession,
    source: &Path,
    owner: &str,
    commit: &str,
    source_ref: &str,
    steps: &impl super::super::super::DefinitionSteps,
    work: impl FnOnce(
        &GitSession,
        &Path,
        &dyn sdable_core::command_execution::CommandExecutor,
    ) -> Result<T, ErrorInput>,
) -> MaterialOutcome<T> {
    let (project, database) = test_project(source);
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner,
        request_id: "test-request",
    };
    super::super::with_material_outcome_and_steps(
        git, source, &context, commit, source_ref, steps, work,
    )
}

pub(super) fn recover_material(
    git: &GitSession,
    source: &Path,
    owner: &str,
) -> Result<(), ErrorInput> {
    let (project, database) = test_project(source);
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner,
        request_id: "test-request",
    };
    super::super::recover_material(git, source, &context)
}

pub(super) fn active_scope(git: &GitSession, source: &Path, owner: &str) -> record::Scope {
    let (project, database) = test_project(source);
    let generation = sdable_core::session::DefinitionPlanRepository::open(&database, &project)
        .unwrap()
        .material_generation(owner)
        .unwrap()
        .expect("the original generation must be registered");
    record::Scope::new(
        git,
        source,
        owner,
        &generation.request_id,
        &generation.generation,
    )
    .unwrap()
}

pub(super) fn registered_scope(
    git: &GitSession,
    source: &Path,
    owner: &str,
    commit: &str,
) -> record::Scope {
    let (project, database) = test_project(source);
    let generation = sdable_core::managed_storage::Revision::fresh()
        .unwrap()
        .as_str()
        .to_owned();
    let source = source.canonicalize().unwrap();
    let basis = sdable_core::session::DefinitionMaterialBasis {
        source: source.clone(),
        common: git.git_common_directory(&source).unwrap(),
        commit: commit.to_owned(),
    };
    sdable_core::session::DefinitionPlanRepository::open(&database, &project)
        .unwrap()
        .register_material_generation(owner, &generation, "test-request", &basis)
        .unwrap();
    record::Scope::new(git, &source, owner, "test-request", &generation).unwrap()
}

pub(super) fn seeded(
    git: &GitSession,
    source: &Path,
    owner: &str,
    commit: &str,
) -> (record::Scope, record::Record, ManagedJson<record::Record>) {
    let scope = registered_scope(git, source, owner, commit);
    let fresh = scope.fresh(owner, commit, "HEAD").unwrap();
    let (project, database) = test_project(source);
    let store: Result<_, ErrorInput> =
        sdable_core::session::DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .publish_material_generation(owner, &fresh.generation, |_| scope.open(fresh.clone()));
    (scope, fresh, store.unwrap())
}
