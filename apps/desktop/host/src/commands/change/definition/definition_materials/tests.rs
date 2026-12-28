#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use std::{fs, path::PathBuf, process::Command};

fn git(root: &Path, args: &[&str]) -> String {
    let result = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap().trim().into()
}

fn source() -> (tempfile::TempDir, String, sdable_core::ProjectId, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    git(root.path(), &["init", "-b", "target"]);
    git(
        root.path(),
        &["config", "user.email", "definition-test@example.invalid"],
    );
    git(
        root.path(),
        &["config", "user.name", "Definition material test"],
    );
    fs::write(root.path().join(".gitignore"), ".sdable/\n").unwrap();
    fs::create_dir_all(root.path().join("openspec/specs/material")).unwrap();
    fs::write(
        root.path().join("openspec/config.yaml"),
        "schema: spec-driven\n",
    )
    .unwrap();
    fs::write(root.path().join("openspec/specs/material/spec.md"), "# Material\n\n## Purpose\nCommitted target material for isolated Definition validation.\n\n## Requirements\n\n### Requirement: Target promise\nThe system SHALL display the target marker.\n\n#### Scenario: Target marker\n- **WHEN** the user opens the target\n- **THEN** the target marker is displayed\n").unwrap();
    git(root.path(), &["add", "openspec", ".gitignore"]);
    git(root.path(), &["commit", "-m", "target material"]);
    let commit = git(root.path(), &["rev-parse", "HEAD"]);
    fs::create_dir_all(root.path().join(".sdable/data")).unwrap();
    let database = root.path().join(".sdable/data/project.sqlite3");
    let project = sdable_core::ProjectId::from("definition-material-test".to_owned());
    sdable_core::project_storage::ProjectDatabase::create(&database, &project).unwrap();
    (root, commit, project, database)
}

fn review() -> DefinitionReviewBundle {
    DefinitionReviewBundle {
        version: 1, locale: "en-US".into(), title: None, destination_ref: None,
        description: "Refine the target marker".into(),
        documents: DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
            contexts: Vec::new(),
            proposal: "## Why\n\nClarify the marker.\n\n## What Changes\n\n- Refine the target marker.\n\n## Capabilities\n\n### Modified Capabilities\n- `material`: target marker.\n\n## Impact\n\nThe target material.\n".into(),
            design: "## Context\n\nKeep the fixed target material.\n".into(),
            tasks: "## Tasks\n\n- [ ] Refine the target marker.\n".into(),
            specs: vec![sdable_core::authority::DefinitionSpecDocument {
                capability: "material".into(),
                content: "## MODIFIED Requirements\n\n### Requirement: Target promise\nThe system SHALL display the refined target marker.\n\n#### Scenario: Target marker\n- **WHEN** the user opens the target\n- **THEN** the refined target marker is displayed\n".into(),
            }],
        },
        schema_binding: None,
    }
}

#[test]
fn committed_specs_exclude_source_edits_and_survive_branch_advance() {
    let (root, commit, project, database) = source();
    let context = temporary::MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner: "test-change",
        request_id: "test-request",
    };
    git(root.path(), &["switch", "-c", "execution"]);
    let spec = root.path().join("openspec/specs/material/spec.md");
    fs::write(&spec, "# Different execution material\n").unwrap();
    git(root.path(), &["add", "openspec"]);
    git(root.path(), &["commit", "-m", "execution material"]);
    fs::write(&spec, "dirty tracked input").unwrap();
    fs::write(
        root.path().join("openspec/specs/untracked.md"),
        "untracked input",
    )
    .unwrap();
    let before = git(root.path(), &["status", "--porcelain"]);
    let mut observed = None;
    let specs = temporary::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "target",
        |_git, path, _executor| {
            observed = Some(path.to_path_buf());
            current_specs(path, &commit)
        },
    )
    .unwrap();
    assert_eq!(specs.len(), 1);
    assert!(specs[0].content.contains("Target promise"));
    assert!(specs[0].path.starts_with(&format!("git:{commit}:")));
    assert!(!observed.unwrap().exists());
    assert_eq!(git(root.path(), &["status", "--porcelain"]), before);
    assert_eq!(fs::read_to_string(spec).unwrap(), "dirty tracked input");
    git(root.path(), &["branch", "-f", "target", "execution"]);
    let reread = temporary::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "target",
        |_git, path, _executor| current_specs(path, &commit),
    )
    .unwrap();
    assert_eq!(reread[0].content, specs[0].content);
}

#[cfg(unix)]
#[test]
fn committed_symlinks_do_not_import_live_external_spec_contents() {
    let (root, _, project, database) = source();
    let context = temporary::MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner: "test-change",
        request_id: "test-request",
    };
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("spec.md"), "live external input").unwrap();
    let spec = root.path().join("openspec/specs/material/spec.md");
    fs::remove_file(&spec).unwrap();
    std::os::unix::fs::symlink(outside.path().join("spec.md"), &spec).unwrap();
    git(root.path(), &["add", "openspec"]);
    git(root.path(), &["commit", "-m", "symlink input"]);
    let commit = git(root.path(), &["rev-parse", "HEAD"]);
    let error = temporary::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "target",
        |_git, path, _executor| current_specs(path, &commit),
    )
    .unwrap_err();
    assert!(error.as_error().to_string().contains("symlinks"));
    assert_eq!(
        fs::read_to_string(outside.path().join("spec.md")).unwrap(),
        "live external input"
    );
}

#[cfg(unix)]
#[test]
fn material_parent_and_plan_symlinks_cannot_escape_the_prepared_commit() {
    let (root, _, project, database) = source();
    let context = temporary::MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner: "test-change",
        request_id: "test-request",
    };
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(outside.path().join("specs/material")).unwrap();
    fs::write(
        outside.path().join("specs/material/spec.md"),
        "external Current",
    )
    .unwrap();
    fs::remove_dir_all(root.path().join("openspec")).unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("openspec")).unwrap();
    git(root.path(), &["add", "-A", "openspec"]);
    git(root.path(), &["commit", "-m", "external material parent"]);
    let commit = git(root.path(), &["rev-parse", "HEAD"]);
    let error = temporary::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "target",
        |_git, path, _executor| current_specs(path, &commit),
    )
    .unwrap_err();
    assert!(error.as_error().to_string().contains("symlinks"));
    fs::remove_file(root.path().join("openspec")).unwrap();
    fs::create_dir_all(root.path().join("openspec/changes")).unwrap();
    fs::write(outside.path().join("proposal.md"), "external proposal").unwrap();
    std::os::unix::fs::symlink(
        outside.path(),
        root.path().join("openspec/changes/material-review"),
    )
    .unwrap();
    git(root.path(), &["add", "-A", "openspec"]);
    git(root.path(), &["commit", "-m", "external plan directory"]);
    let commit = git(root.path(), &["rev-parse", "HEAD"]);
    let error = temporary::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "target",
        |_git, path, executor| {
            super::super::definition_documents::write_named_documents(
                executor,
                path,
                Path::new("unavailable-runtime"),
                None,
                "material-review",
                "Refine marker",
                "Marker",
                &review().documents,
            )
        },
    )
    .unwrap_err();
    assert!(error.as_error().to_string().contains("symlinks"));
    assert_eq!(
        fs::read_to_string(outside.path().join("proposal.md")).unwrap(),
        "external proposal"
    );
    assert_eq!(
        fs::read_to_string(outside.path().join("specs/material/spec.md")).unwrap(),
        "external Current"
    );
}

struct CountSpecCommands<'a> {
    inner: &'a dyn CommandExecutor,
    lists: std::sync::atomic::AtomicUsize,
    shows: std::sync::atomic::AtomicUsize,
}

impl CommandExecutor for CountSpecCommands<'_> {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: std::time::Duration,
        lease: Box<dyn Send>,
    ) -> Result<std::process::Output, ErrorInput> {
        use std::sync::atomic::Ordering::Relaxed;
        let args: Vec<_> = command.get_args().collect();
        if args.windows(2).any(|args| args == ["list", "--specs"]) {
            self.lists.fetch_add(1, Relaxed);
        }
        if args.windows(2).any(|args| args == ["--type", "spec"]) {
            self.shows.fetch_add(1, Relaxed);
        }
        self.inner.output(command, input, timeout, lease)
    }
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn prepared_instructions_rejection_and_corrected_validation_share_exact_commit() {
    let resources =
        PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES"));
    let node = PathBuf::from(std::env::var("SDABLE_TEST_NODE").expect("SDABLE_TEST_NODE"));
    let (root, _, project, database) = source();
    let specs = root.path().join("openspec/specs");
    for index in 0..101 {
        let dir = specs.join(format!("other/capability-{index}"));
        fs::create_dir_all(&dir).unwrap();
        fs::copy(specs.join("material/spec.md"), dir.join("spec.md")).unwrap();
    }
    git(root.path(), &["add", "openspec/specs"]);
    git(
        root.path(),
        &["commit", "-m", "include unrelated Current Specs"],
    );
    let commit = git(root.path(), &["rev-parse", "HEAD"]);
    let context = temporary::MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner: "test-change",
        request_id: "test-request",
    };
    let prepared = temporary::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "target",
        |_git, path, executor| {
            let instructions = instructions(
                executor,
                path,
                &resources,
                Some(&node),
                "material-review",
                "Refine the target marker",
                "Marker",
                None,
                None,
            )?;
            assert!(instructions["instructions"].is_object());
            current_specs(path, &commit)
        },
    )
    .unwrap();
    fs::write(
        root.path().join("openspec/specs/material/spec.md"),
        "# Later material\n",
    )
    .unwrap();
    git(root.path(), &["add", "openspec"]);
    git(root.path(), &["commit", "-m", "advance target"]);
    let input = review();
    let mut invalid = input.clone();
    invalid.documents.specs[0].content = "## MODIFIED Requirements\n\n### Requirement: Target promise\nThe system SHALL display a marker.\n".into();
    let mut rejected_path = None;
    let error = temporary::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "target",
        |_git, path, executor| {
            rejected_path = Some(path.to_path_buf());
            validate(
                executor,
                path,
                &resources,
                Some(&node),
                "material-review",
                "Marker",
                &invalid,
            )
        },
    )
    .unwrap_err();
    assert!(error.is_rejection(), "{error:?}");
    let rejection = error
        .find_source::<sdable_core::error::OperationRejection>()
        .unwrap();
    assert!(
        rejection.data.as_ref().unwrap()["issues"]
            .as_array()
            .is_some_and(|issues| !issues.is_empty())
    );
    assert!(!rejected_path.unwrap().exists());
    let mut validated_path = None;
    let validated = temporary::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "target",
        |_git, path, executor| {
            validated_path = Some(path.to_path_buf());
            assert_eq!(
                current_specs(path, &commit)?[0].content,
                prepared[0].content
            );
            let observed = CountSpecCommands {
                inner: executor,
                lists: Default::default(),
                shows: Default::default(),
            };
            let result = validate(
                &observed,
                path,
                &resources,
                Some(&node),
                "material-review",
                "Marker",
                &input,
            )?;
            // Spec impacts look up the affected document directly in OpenSpecCatalog.
            assert_eq!(observed.lists.into_inner(), 0);
            assert_eq!(observed.shows.into_inner(), 0);
            Ok(result)
        },
    )
    .unwrap();
    assert_eq!(validated.spec_impacts[0].title, "Material");
    assert_eq!(validated.documents, input.documents);
    assert_eq!(validated.requirements.len(), 1);
    assert!(
        validated.requirements[0]
            .content
            .contains("refined target marker")
    );
    assert!(matches!(
        validated.spec_impacts[0].kind,
        sdable_core::authority::SpecImpactKind::Modified
    ));
    assert!(!validated_path.unwrap().exists());
    assert!(
        !root
            .path()
            .join("openspec/changes/material-review")
            .exists()
    );
}

// Inject CLI faults after the real packaged runtime has passed integrity checks.
struct FaultExecutor {
    operation: &'static str,
    script: String,
}

impl CommandExecutor for FaultExecutor {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: std::time::Duration,
        lease: Box<dyn Send>,
    ) -> Result<std::process::Output, ErrorInput> {
        let mut args = command.get_args();
        let command = if args
            .next()
            .is_some_and(|path| Path::new(path).ends_with("bin/openspec.js"))
            && args.next() == Some(std::ffi::OsStr::new(self.operation))
        {
            let mut fault = Command::new(command.get_program());
            fault
                .current_dir(command.get_current_dir().unwrap())
                .args(["--eval", &self.script, "--"])
                .args(command.get_args());
            fault
        } else {
            command
        };
        crate::control_plane::process::command_executor().output(command, input, timeout, lease)
    }
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn proposal_format_feedback() {
    let resources = PathBuf::from(std::env::var_os("SDABLE_TEST_RESOURCES").unwrap());
    let node = PathBuf::from(std::env::var_os("SDABLE_TEST_NODE").unwrap());
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("openspec/specs")).unwrap();
    fs::write(
        root.path().join("openspec/config.yaml"),
        "schema: spec-driven\n",
    )
    .unwrap();
    let name = "proposal-format";
    let tool = |resources: PathBuf, fault: Option<FaultExecutor>| {
        let path = root.path().to_owned();
        let node = node.clone();
        crate::agents::tool_handler(move |arguments| {
            let input = serde_json::from_value(arguments).map_err(ErrorInput::source)?;
            let executor = crate::control_plane::process::command_executor();
            let checked = validate(
                fault.as_ref().map_or(executor.as_ref(), |fault| fault),
                &path,
                &resources,
                Some(&node),
                name,
                "Marker",
                &input,
            )?;
            Ok(serde_json::json!(checked.requirements.len()))
        })
    };
    let submit = tool(resources.clone(), None);
    let mut input = review();
    input.documents.specs.clear();
    input.documents.proposal = "## 目的\n\n说明目的。\n\n## 范围\n\n说明改动。".into();
    let session = "plan-proposal-feedback";
    let reports = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let invoke = |handler: &crate::agents::ToolHandler, input: &DefinitionReviewBundle| {
        let tool = crate::agents::DynamicTool {
            name: crate::agents::ToolName::test("submit"),
            description: "Submit a proposal for validation".into(),
            input_schema: serde_json::json!({"type":"object"}),
            effects: crate::agents::ToolEffects::unknown(),
            action_execution_id: None,
            handler: handler.clone(),
        };
        let reports = reports.clone();
        crate::agent_runtime::publish_turn_surface_with_delivery(
            session,
            None,
            std::sync::Arc::new(vec![tool]),
            None,
            Some(std::sync::Arc::new(move |error| {
                reports.lock().unwrap().push(error.diagnostic_data());
                error
            })),
        );
        let result = crate::agent_runtime::bridge_response(
            session,
            &serde_json::json!({"name":"submit","arguments":input}),
        );
        crate::agent_runtime::clear_turn_tools(session);
        result
    };
    let rejected = invoke(&submit, &input);
    let reason = "Change must have a Why section";
    assert_eq!(rejected["isError"], true);
    assert!(
        rejected["message"].as_str().unwrap().contains(reason),
        "{rejected}"
    );
    assert_eq!(rejected["data"]["issues"][0]["message"], reason);
    input.documents.proposal = "## Why\n\n说明目的。\n\n## What Changes\n\n说明改动。".into();
    let accepted = invoke(&submit, &input);
    assert_eq!(accepted["isError"], false, "{accepted}");
    assert_eq!(accepted["data"], 0);

    let mut invalid_delta = review();
    invalid_delta.documents.specs[0].content =
        "## MODIFIED Requirements\n\n### Requirement: Target promise\nThe system SHALL display a marker.\n".into();
    let feedback = invoke(&submit, &invalid_delta);
    let issue = feedback["data"]["issues"][0]["message"].as_str().unwrap();
    assert_eq!(feedback["isError"], true);
    assert!(!issue.is_empty() && feedback["message"].as_str().unwrap().contains(issue));
    assert!(reports.lock().unwrap().is_empty());

    let missing = invoke(&tool(root.path().join("absent-runtime"), None), &input);
    assert_eq!(missing["isError"], true);
    assert!(
        missing["message"].as_str().unwrap().contains("OpenSpec"),
        "{missing}"
    );
    {
        let reports = reports.lock().unwrap();
        assert_eq!(reports.len(), 1);
        assert!(reports[0]["errorId"].is_string());
        assert_eq!(missing["data"]["errorId"], reports[0]["errorId"]);
    }

    let issue = serde_json::json!({"code":"show_error","path":"proposal.md","severity":"error",
        "message":"dependency failed","fix":"Restore readable resources"});
    let cases = [
        (
            "show",
            format!(
                "console.log({}); process.exit(1)",
                serde_json::to_string(&serde_json::json!({"status":[issue]}).to_string()).unwrap()
            ),
            "dependency failed",
        ),
        (
            "show",
            "console.log('malformed output')".to_owned(),
            "invalid JSON",
        ),
        ("show", "process.exit(1)".to_owned(), "exited"),
        (
            "validate",
            "console.log(JSON.stringify({root:{path:process.cwd()},items:[{id:process.argv[3],type:'change',valid:false}]}))"
                .to_owned(),
            "without a reason",
        ),
    ];
    for (index, (command, output, reason)) in cases.into_iter().enumerate() {
        let fault = FaultExecutor {
            operation: command,
            script: output,
        };
        let failed = invoke(&tool(resources.clone(), Some(fault)), &input);
        assert_eq!(failed["isError"], true, "{failed}");
        assert!(
            failed["message"].as_str().unwrap().contains(reason),
            "case {index}: {failed}"
        );
        let observed = reports.lock().unwrap();
        assert_eq!(observed.len(), index + 2);
        assert_eq!(
            failed["data"]["errorId"],
            observed.last().unwrap()["errorId"]
        );
        if index == 0 {
            assert_eq!(failed["data"]["context"]["issues"][0], issue);
        }
    }
    let malformed = instructions(
        &FaultExecutor {
            operation: "instructions",
            script: "console.log(JSON.stringify({root:{path:process.cwd()}}))".into(),
        },
        root.path(),
        &resources,
        Some(&node),
        name,
        "Description",
        "Marker",
        None,
        None,
    )
    .unwrap_err();
    assert!(malformed.operation_rejection().is_none());
    assert!(
        malformed
            .as_error()
            .to_string()
            .contains("unexpected artifact")
    );

    input.documents.proposal = "## What Changes\\n\\nMissing purpose".into();
    let root_path = root.path().to_owned();
    let failed_cleanup = crate::agents::tool_handler(move |args| {
        let review = serde_json::from_value(args).map_err(ErrorInput::source)?;
        temporary::MaterialOutcome {
            operation: validate(
                crate::control_plane::process::command_executor().as_ref(),
                &root_path,
                &resources,
                Some(&node),
                name,
                "Marker",
                &review,
            )
            .map(|_| serde_json::Value::Null),
            cleanup: Err("cannot release test material".into()),
            execution_failure: None,
        }
        .into_result()
    });
    let compound = invoke(&failed_cleanup, &input);
    assert!(
        compound["message"].as_str().unwrap().contains(reason),
        "{compound}"
    );
    let observed = reports.lock().unwrap();
    assert_eq!(observed.len(), 6);
    let diagnostic = observed.last().unwrap();
    assert_eq!(compound["data"]["errorId"], diagnostic["errorId"]);
    assert_eq!(diagnostic["handlingErrors"].as_array().unwrap().len(), 1);
    assert!(
        compound["data"]["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source["context"]["issues"][0]["code"] == "invalid_proposal")
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn saved_selection_owns_the_workflow_on_isolated_material() {
    let resources = PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").unwrap());
    let node = PathBuf::from(std::env::var("SDABLE_TEST_NODE").unwrap());
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("openspec/specs")).unwrap();
    fs::write(
        root.path().join("openspec/config.yaml"),
        "schema: sdable-schema-v1\n",
    )
    .unwrap();
    let resolution = sdable_core::openspec::select_project_schema(
        crate::control_plane::process::command_executor().as_ref(),
        root.path(),
        &resources,
        Some(&node),
        "spec-driven",
    )
    .unwrap();
    assert_eq!(resolution.schema(), "spec-driven");
    assert_eq!(resolution.identity().source, "package");
    assert_eq!(
        fs::read_to_string(root.path().join("openspec/config.yaml")).unwrap(),
        "schema: spec-driven\n"
    );
    let missing = sdable_core::openspec::select_project_schema(
        crate::control_plane::process::command_executor().as_ref(),
        root.path(),
        &resources,
        Some(&node),
        "missing-project-workflow",
    )
    .unwrap_err();
    assert!(!missing.to_string().is_empty());
}
