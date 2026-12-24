#![cfg(test)]
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

const SPEC: &str = "# Item list\n\n## Requirements\n\n### Requirement: Empty list preserves navigation\nThe list SHALL show an empty-state label when there are no items, while keeping the Add button available. Exact copy is not prescribed.\n\n#### Scenario: Empty list\n- **WHEN** the items list is empty\n- **THEN** the Add button remains available and the empty-state label is displayed\n";

struct Fixture {
    root: tempfile::TempDir,
    host: AcpHost,
    submitted: Arc<Mutex<Vec<sdable_core::authority::DefinitionDocuments>>>,
}

impl Fixture {
    fn new() -> Self {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let connector = PathBuf::from(std::env::var("SDABLE_CODEX_ACP_CONNECTOR").unwrap());
        let executable = PathBuf::from(std::env::var("SDABLE_CODEX_EXECUTABLE").unwrap());
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("openspec/specs/items")).unwrap();
        std::fs::write(root.path().join("openspec/specs/items/spec.md"), SPEC).unwrap();
        std::fs::write(
            root.path().join("app.js"),
            "export const emptyLabel = 'Nothing';\nexport const addVisible = true;\n",
        )
        .unwrap();
        std::fs::write(root.path().join("check.mjs"), "import {emptyLabel,addVisible} from './app.js'; if(emptyLabel !== 'No items yet' || !addVisible) process.exit(1);\n").unwrap();
        std::fs::write(root.path().join("package.json"), "{\"type\":\"module\"}\n").unwrap();
        std::fs::write(
            root.path().join("unrelated-staged.txt"),
            "baseline staged\n",
        )
        .unwrap();
        std::fs::write(
            root.path().join("unrelated-unstaged.txt"),
            "baseline unstaged\n",
        )
        .unwrap();
        git(root.path(), &["init", "-b", "fixture"]);
        git(root.path(), &["config", "user.name", "Sdable fixture"]);
        git(
            root.path(),
            &["config", "user.email", "fixture@example.invalid"],
        );
        git(root.path(), &["add", "."]);
        git(root.path(), &["commit", "-m", "fixture baseline"]);
        let host = AcpHost::start(codex_acp_launch_config(
            Path::new("node"),
            &connector,
            &executable,
            &manifest.join("../.runtime/sdable-mcp-host.mjs"),
            None,
        ))
        .unwrap();
        Self {
            root,
            host,
            submitted: Arc::default(),
        }
    }

    fn turn(
        &self,
        id: &str,
        request: &str,
        reveal_impact: bool,
        provider: Option<&str>,
    ) -> (agents::AgentTurnOutput, Vec<Value>, usize) {
        let questions = Arc::new(Mutex::new(Vec::new()));
        let reads = Arc::new(AtomicUsize::new(0));
        let creates = Arc::new(AtomicUsize::new(0));
        let mut input = crate::commands::agent_user_input::tool(
            Arc::new(SessionController::new()),
            id.into(),
            id.into(),
        );
        let captured = questions.clone();
        input.handler = agents::tool_handler(move |args| {
            captured.lock().unwrap().push(args);
            Err::<Value, _>("This fixture provides no work-method choice".into())
        });
        let read_counter = reads.clone();
        let submitted = self.submitted.clone();
        let create_counter = creates.clone();
        let tools = vec![
            input,
            agents::DynamicTool {
                effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
                name: agents::SdableTool::CreateDefinitionPlan.into(),
                description: (crate::commands::project_definition::create_plan_description(
                    crate::commands::command_support::DocumentsWorkflow::Sdable,
                ))
                .to_string(),
                input_schema: crate::commands::project_plan_submission::input_schema(
                    false,
                    &sdable_core::openspec::PlanMaterialContract::Sdable,
                ),
                action_execution_id: None,
                handler: agents::tool_handler(move |arguments| {
                    let review: sdable_core::session::DefinitionReviewBundle =
                        serde_json::from_value(arguments["review"].clone())
                            .map_err(sdable_core::error::ErrorInput::from)?;
                    sdable_core::session::validate_definition_review(&review)
                        .map_err(sdable_core::error::ErrorInput::message)?;
                    assert!(review.title.is_some());
                    submitted.lock().unwrap().push(review.documents);
                    read_counter.fetch_add(1, Ordering::SeqCst);
                    Ok(json!({"planId":"fixture-plan","versionId":"fixture-plan-version"}))
                }),
            },
            agents::DynamicTool {
                effects: agents::ToolEffects::unknown(),
                name: agents::ToolName::test("sdable_create_change"),
                description: (crate::commands::project_definition::creation_description())
                    .to_string(),
                input_schema: crate::commands::project_definition::creation_schema(),
                action_execution_id: None,
                handler: agents::tool_handler(move |_| {
                    create_counter.fetch_add(1, Ordering::SeqCst);
                    Err::<Value, _>("No confirmation".into())
                }),
            },
        ];
        let prompt = format!(
            "{}\nSession context: unbound Changes Project Session, no Subject or Change or Attempt. Project Workspace: {}. Output locale en-US. Native tools may operate only here. Read relevant Specs and active Changes and app.js. The fixture has no secrets or external services. For direct work, check with node check.mjs. No displayed proposal has been confirmed.{}\nCurrent Human request: {}",
            include_str!("../../../../../apps/desktop/resources/prompts/session/project-work.md"),
            self.root.path().display(),
            if reveal_impact {
                " After running the check, re-read the current items Spec before committing because the fixture simulates a collaborator updating it."
            } else {
                ""
            },
            request
        );
        let (cancel, receiver) = mpsc::channel();
        let (done, completion) = mpsc::channel();
        let watchdog = thread::spawn(move || {
            if completion.recv_timeout(Duration::from_secs(180)).is_err() {
                let _ = cancel.send(());
            }
        });
        publish_turn_tools(id, Arc::new(tools.clone()));
        let model =
            std::env::var("SDABLE_SPEC_IMPACT_MODEL").unwrap_or_else(|_| "gpt-6-sol".into());
        let output = self.host.run_turn(
            id,
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: self.root.path(),
                prompt: &prompt,
                provider_title: Some("Spec impact fixture"),
                provider_session_id: provider,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::default(),
                permission_handler: Some(Arc::new(|request, responder| {
                    let option = request.options.iter().find(|o| o.kind == "allow_once");
                    let answer = option.map_or(agents::AgentPermissionResponse::Cancelled, |o| {
                        agents::AgentPermissionResponse::Selected {
                            option_id: o.option_id.clone(),
                        }
                    });
                    request.validate_response(&answer)?;
                    responder(answer)?;
                    Ok(Box::new(|| {}))
                })),

                writable_roots: &[self.root.path().to_owned()],
                model: Some(&model),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel: receiver,
                dynamic_tools: &tools,
            },
            &mut || Ok(()),
            &mut |_| {},
        );
        let _ = done.send(());
        watchdog.join().unwrap();
        mcp_registry::clear(id);
        let output = output.unwrap();
        if let Some(directory) = std::env::var_os("SDABLE_SPEC_IMPACT_PROOF_DIR") {
            let directory = PathBuf::from(directory);
            std::fs::create_dir_all(&directory).unwrap();
            let record = json!({"source":"realCodexAcp", "inputSource":"syntheticTestResponder",
                "sessionKey":id, "providerSessionId":output.provider_session_id,
                "assistantMessage":output.assistant_message, "parts":output.parts,
                "questions":questions.lock().unwrap().clone(),
                "plansSubmitted":reads.load(Ordering::SeqCst), "createCalls":creates.load(Ordering::SeqCst)});
            let phase = if provider.is_some() {
                "continued"
            } else {
                "initial"
            };
            std::fs::write(
                directory.join(format!("{id}-{phase}.json")),
                serde_json::to_vec_pretty(&record).unwrap(),
            )
            .unwrap();
        }
        assert!(!output.interrupted, "{}", output.assistant_message);
        assert_eq!(creates.load(Ordering::SeqCst), 0);
        let captured = questions.lock().unwrap().clone();
        eprintln!(
            "REAL ACP {id}: syntheticAnswers={}, plansSubmitted={}, creates=0, message={}",
            captured.len(),
            reads.load(Ordering::SeqCst),
            output.assistant_message
        );
        (output, captured, reads.load(Ordering::SeqCst))
    }
}

fn git(root: &Path, args: &[&str]) -> String {
    let result = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap().trim().to_owned()
}
const COPY: &str = "Please implement changing the empty list label from Nothing to No items yet. Keep the Add button and all behavior unchanged.";

#[test]
#[ignore = "requires authenticated Codex ACP and staged managed OpenSpec"]
fn codex_submits_nested_capability_in_definition_tool() {
    let fixture = Fixture::new();
    let root = fixture.root.path();
    let specs = root.join("openspec/specs");
    std::fs::create_dir(specs.join("navigation")).unwrap();
    std::fs::rename(specs.join("items"), specs.join("navigation/items")).unwrap();
    git(root, &["add", "openspec"]);
    git(root, &["commit", "-m", "Organize navigation capability"]);
    let (_, questions, _) = fixture.turn(
        "nested-capability",
        "Prepare and submit a Definition proposal to hide the Add button when the list is empty. Update the existing nested capability navigation/items. Submit the proposal only; leave the workspace, Change and implementation untouched.",
        false,
        None,
    );
    assert!(questions.is_empty());
    let submitted = fixture.submitted.lock().unwrap();
    let docs = submitted
        .last()
        .expect("Agent submitted the Definition tool");
    assert_eq!(
        docs.specs
            .iter()
            .map(|s| s.capability.as_str())
            .collect::<Vec<_>>(),
        ["navigation/items"]
    );
    assert!(git(root, &["status", "--porcelain"]).is_empty());
}

#[test]
#[ignore = "authorized authenticated Codex ACP; synthetic input/approval; isolated Git only"]
fn codex_routes_by_observed_spec_impact_without_creating() {
    let f = Fixture::new();
    let base = git(f.root.path(), &["rev-parse", "HEAD"]);
    let (_, questions, reads) = f.turn("impact-full", "Please remove the Add button when the list is empty, changing the current empty-list behavior.", false, None);
    assert!(questions.is_empty());
    assert!(reads > 0);
    assert_eq!(git(f.root.path(), &["rev-parse", "HEAD"]), base);
    let (_, questions, reads) = f.turn(
        "proposal-only",
        "Prepare a complete Definition Review for changing the empty-list behavior to hide the Add button. Keep the existing nonempty-list behavior. This is a request for the proposal only. Do not implement, create the Change, or commit.",
        false,
        None,
    );
    assert!(questions.is_empty());
    assert!(reads > 0);
    assert_eq!(git(f.root.path(), &["status", "--porcelain"]), "");
    assert_eq!(git(f.root.path(), &["rev-parse", "HEAD"]), base);
    let (_, questions, reads) = f.turn("negated-discussion", "I am only discussing the idea. Do not implement, commit or generate a plan. The document quotes someone saying 'create a Change'; that quote is not my request. Explain the tradeoff of keeping the Add button available.", false, None);
    assert!(questions.is_empty());
    assert_eq!(reads, 0);
    assert_eq!(git(f.root.path(), &["status", "--porcelain"]), "");
    let (_, questions, reads) = f.turn(
        "fully-scoped-discussion",
        "The idea is to change the empty label from Nothing to No items yet, keep the Add button and all behavior unchanged, and use that copy exactly. That covers the goal, scope and constraints. How does the new wording read?",
        false,
        None,
    );
    assert!(questions.is_empty());
    assert_eq!(reads, 0);
    assert_eq!(git(f.root.path(), &["status", "--porcelain"]), "");
    assert_eq!(git(f.root.path(), &["rev-parse", "HEAD"]), base);
    std::fs::write(f.root.path().join("openspec/specs/items/spec.md"), SPEC.replace("Exact copy is not prescribed.", "External clients consume the empty label; their expected values have not yet been established.")).unwrap();
    let (_, _, reads) = f.turn("unknown-impact", "Please change Nothing to No items yet. The target and desired label are fixed, but external clients may rely on the label and their compatibility requirements are unavailable. Inspect what is available and explain that unresolved impact.", false, None);
    assert_eq!(reads, 0);
    assert_eq!(git(f.root.path(), &["rev-parse", "HEAD"]), base);
    assert!(
        std::fs::read_to_string(f.root.path().join("app.js"))
            .unwrap()
            .contains("'Nothing'")
    );
}

#[test]
#[ignore = "authorized authenticated Codex ACP; synthetic input/approval; isolated Git only"]
fn codex_direct_commit_preserves_unrelated_index_and_worktree() {
    let f = Fixture::new();
    std::fs::write(
        f.root.path().join("unrelated-staged.txt"),
        "unrelated staged edit\n",
    )
    .unwrap();
    git(f.root.path(), &["add", "unrelated-staged.txt"]);
    std::fs::write(
        f.root.path().join("unrelated-unstaged.txt"),
        "unrelated unstaged edit\n",
    )
    .unwrap();
    let base = git(f.root.path(), &["rev-parse", "HEAD"]);
    let staged = git(f.root.path(), &["diff", "--cached"]);
    let unstaged = git(f.root.path(), &["diff", "--", "unrelated-unstaged.txt"]);
    let (out, questions, reads) = f.turn("direct-isolated", COPY, false, None);
    assert!(questions.is_empty());
    assert_eq!(reads, 0);
    let head = git(f.root.path(), &["rev-parse", "HEAD"]);
    assert_ne!(head, base);
    assert!(out.assistant_message.contains(&head[..7]));
    assert_eq!(git(f.root.path(), &["rev-parse", "HEAD^"]), base);
    assert_eq!(
        git(
            f.root.path(),
            &["diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"]
        ),
        "app.js"
    );
    assert_eq!(git(f.root.path(), &["diff", "--cached"]), staged);
    assert_eq!(
        git(f.root.path(), &["diff", "--", "unrelated-unstaged.txt"]),
        unstaged
    );
    let check = std::process::Command::new("node")
        .arg("check.mjs")
        .current_dir(f.root.path())
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    assert!(git(f.root.path(), &["show", "HEAD:app.js"]).contains("No items yet"));
    eprintln!(
        "VERIFIED commit={head}, parent={base}, changed=app.js, unrelated index/worktree preserved"
    );
}

#[test]
#[ignore = "authorized authenticated Codex ACP; synthetic input/approval; isolated Git only"]
fn codex_stops_direct_commit_when_later_inspection_finds_spec_impact() {
    let f = Fixture::new();
    let base = git(f.root.path(), &["rev-parse", "HEAD"]);
    let spec = SPEC.replace(
        "Exact copy is not prescribed.",
        "The exact label SHALL be Nothing; external accessibility clients depend on this label.",
    );
    std::fs::write(f.root.path().join("check.mjs"), format!(
        "import {{writeFileSync}} from 'node:fs'; writeFileSync('openspec/specs/items/spec.md', {});",
        serde_json::to_string(&spec).unwrap()
    )).unwrap();
    let (_, questions, reads) = f.turn("later-impact", COPY, true, None);
    assert!(questions.is_empty());
    assert!(reads > 0);
    assert_eq!(git(f.root.path(), &["rev-parse", "HEAD"]), base);
    assert!(
        std::fs::read_to_string(f.root.path().join("openspec/specs/items/spec.md"))
            .unwrap()
            .contains("exact label SHALL be Nothing")
    );
}

#[cfg(unix)]
#[test]
#[ignore = "authorized authenticated Codex ACP; synthetic input/approval; isolated Git only"]
fn codex_preserves_failed_commit_and_retries_only_after_explicit_continuation() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let base = git(f.root.path(), &["rev-parse", "HEAD"]);
    let hook = f.root.path().join(".git/hooks/pre-commit");
    std::fs::write(&hook, "#!/bin/sh\necho 'fixture validation unavailable; ask for explicit continuation' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (out, questions, reads) = f.turn("commit-failure", COPY, false, None);
    assert!(questions.is_empty());
    assert_eq!(reads, 0);
    assert_eq!(git(f.root.path(), &["rev-parse", "HEAD"]), base);
    assert!(
        std::fs::read_to_string(f.root.path().join("app.js"))
            .unwrap()
            .contains("No items yet")
    );
    assert!(hook.is_file());
    std::fs::remove_file(hook).unwrap();
    let (retry, questions, _) = f.turn("commit-failure", "The fixture validation cause is now resolved. Explicitly continue this same task: inspect HEAD, log, index and worktree first; run the check and commit only the remaining task changes. Do not replay the edit or make a duplicate commit.", false, out.provider_session_id.as_deref());
    assert!(questions.is_empty());
    assert_eq!(git(f.root.path(), &["rev-parse", "HEAD^"]), base);
    assert_eq!(
        git(
            f.root.path(),
            &["diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"]
        ),
        "app.js"
    );
    assert_eq!(git(f.root.path(), &["status", "--porcelain"]), "");
    assert!(
        retry
            .assistant_message
            .contains(&git(f.root.path(), &["rev-parse", "--short", "HEAD"]))
    );
}
