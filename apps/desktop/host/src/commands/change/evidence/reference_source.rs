use super::*;
use sdable_core::authority::AttemptId;
use sdable_core::error::ErrorInput;
use sdable_core::evidence::{EvidenceOrigin, EvidenceRange, EvidenceReference};
use sha2::{Digest, Sha256};
use std::path::{Component, Path};

pub(super) struct ReferenceContext<'a> {
    pub(super) state: &'a RegistryState,
    pub(super) project: &'a ProjectId,
    pub(super) attempt: &'a AttemptId,
    pub(super) source: &'a Path,
    pub(super) workspace: &'a Path,
    pub(super) workspace_id: &'a str,
    pub(super) head: Option<&'a str>,
}

pub(super) fn resolve(
    context: &ReferenceContext<'_>,
    reference: &EvidenceReference,
) -> Result<(String, EvidenceOrigin), ErrorInput> {
    resolve_with(
        reference,
        context.head,
        |path, commit| {
            context
                .state
                .git
                .execute_sync(|git| read_commit_file(git, context.source, path, commit))
        },
        |path| read_worktree_file(context.workspace, path),
        |capture_id| {
            super::terminal_capture::read(
                context.state,
                context.project,
                context.attempt,
                context.workspace,
                context.workspace_id,
                capture_id,
            )
        },
    )
}

fn read_commit_file(
    git: &crate::git::GitSession,
    source: &Path,
    path: &str,
    commit: &str,
) -> Result<Vec<u8>, ErrorInput> {
    let selected = path.to_owned();
    let files = git
        .read_selected_commit_files(source, commit, std::slice::from_ref(&selected))
        .map_err(|error| match error.inexact_commit_identity() {
            Some((supplied, resolved)) => {
                crate::commands::capture_evidence::abbreviated_commit_rejection(
                    &supplied, &resolved,
                )
            }
            None => ErrorInput::source(error),
        })?;
    files
        .into_iter()
        .find(|(candidate, _)| candidate == Path::new(path))
        .map(|(_, bytes)| bytes)
        .ok_or_else(|| {
            agents::tool_rejection(format!(
                "Source file is unavailable at commit {commit}: {path}"
            ))
        })
}

fn resolve_with(
    reference: &EvidenceReference,
    head: Option<&str>,
    read_commit: impl FnOnce(&str, &str) -> Result<Vec<u8>, ErrorInput>,
    read_worktree: impl FnOnce(&str) -> Result<(Vec<u8>, String), ErrorInput>,
    read_terminal: impl FnOnce(&str) -> Result<Vec<u8>, ErrorInput>,
) -> Result<(String, EvidenceOrigin), ErrorInput> {
    match reference {
        EvidenceReference::CommitFile {
            path,
            commit,
            range,
        } => {
            checked_relative(path)?;
            let bytes = read_commit(path, commit)?;
            let requested_range = *range;
            let (content, range) = extract(&bytes, requested_range)?;
            Ok((
                content,
                EvidenceOrigin::CommitFile {
                    path: path.clone(),
                    commit: commit.clone(),
                    range,
                    requested_range,
                },
            ))
        }
        EvidenceReference::WorktreeFile { path, range } => {
            let (bytes, file_hash) = read_worktree(path)?;
            let requested_range = *range;
            let (content, range) = extract(&bytes, requested_range)?;
            Ok((
                content,
                EvidenceOrigin::WorktreeFile {
                    path: path.clone(),
                    file_hash,
                    head: head.map(str::to_owned),
                    range,
                    requested_range,
                },
            ))
        }
        EvidenceReference::TerminalCapture { capture_id, range } => {
            let bytes = read_terminal(capture_id)?;
            let requested_range = *range;
            let (content, range) = extract(&bytes, requested_range)?;
            Ok((
                content,
                EvidenceOrigin::TerminalCapture {
                    capture_id: capture_id.clone(),
                    range,
                    requested_range,
                },
            ))
        }
    }
}

fn read_worktree_file(root: &Path, relative: &str) -> Result<(Vec<u8>, String), ErrorInput> {
    checked_relative(relative)?;
    let root = std::fs::canonicalize(root)
        .map_err(|error| ErrorInput::from(error).context("Workspace is unavailable"))?;
    let target = root.join(relative);
    let metadata = std::fs::symlink_metadata(&target).map_err(|error| {
        ErrorInput::from(error).context(format!("Source file is unavailable: {relative}"))
    })?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(agents::tool_rejection(format!(
            "Source path is not a regular file: {relative}"
        )));
    }
    let target = std::fs::canonicalize(&target)
        .map_err(|error| ErrorInput::from(error).context("Source file is unavailable"))?;
    if !target.starts_with(&root) {
        return Err(agents::tool_rejection(format!(
            "Source path escapes the current Workspace: {relative}"
        )));
    }
    let bytes = std::fs::read(&target)
        .map_err(|error| ErrorInput::from(error).context("Could not read source file"))?;
    let file_hash = format!("sha256:{:x}", Sha256::digest(&bytes));
    Ok((bytes, file_hash))
}

fn checked_relative(path: &str) -> Result<(), ErrorInput> {
    let candidate = Path::new(path);
    if candidate.is_absolute()
        || candidate.as_os_str().is_empty()
        || candidate.components().any(|component| match component {
            Component::Normal(name) => name
                .to_str()
                .is_none_or(|name| name.eq_ignore_ascii_case(".git")),
            _ => true,
        })
    {
        return Err(agents::tool_rejection(
            "Source path must be a repository-relative file path",
        ));
    }
    Ok(())
}

fn extract(
    bytes: &[u8],
    requested: Option<EvidenceRange>,
) -> Result<(String, EvidenceRange), ErrorInput> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| agents::tool_rejection("Source is not UTF-8 text"))?;
    let starts = line_starts(text);
    if starts.is_empty() {
        return Err(agents::tool_rejection("Source is empty"));
    }
    let line_count = u32::try_from(starts.len())
        .map_err(|_| agents::tool_rejection("Source has too many lines to select"))?;
    let range = match requested {
        None => EvidenceRange {
            start_line: 1,
            end_line: line_count,
        },
        Some(range) => {
            if range.start_line == 0 || range.end_line < range.start_line {
                return Err(agents::tool_rejection(
                    "Range must be a 1-based inclusive line interval",
                ));
            }
            if range.end_line > line_count {
                return Err(agents::tool_rejection(format!(
                    "Range exceeds the source line count ({line_count})"
                )));
            }
            range
        }
    };
    let start = starts[(range.start_line - 1) as usize];
    let end = starts
        .get(range.end_line as usize)
        .copied()
        .unwrap_or(text.len());
    if start >= end {
        return Err(agents::tool_rejection("Selected range is empty"));
    }
    Ok((text[start..end].to_owned(), range))
}

fn line_starts(text: &str) -> Vec<usize> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut starts = vec![0];
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' && index + 1 < text.len() {
            starts.push(index + 1);
        }
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_source_preserves_every_byte() {
        let text = "first\tline\nsecond line\n";
        let (content, range) = extract(text.as_bytes(), None).unwrap();
        assert_eq!(content, text);
        assert_eq!(
            range,
            EvidenceRange {
                start_line: 1,
                end_line: 2
            }
        );
    }

    #[test]
    fn closed_range_keeps_line_breaks_and_reports_actual_bounds() {
        let text = "one\ntwo\nthree";
        let (content, range) = extract(
            text.as_bytes(),
            Some(EvidenceRange {
                start_line: 2,
                end_line: 3,
            }),
        )
        .unwrap();
        assert_eq!(content, "two\nthree");
        assert_eq!(range.end_line, 3);

        let (middle, _) = extract(
            text.as_bytes(),
            Some(EvidenceRange {
                start_line: 1,
                end_line: 2,
            }),
        )
        .unwrap();
        assert_eq!(middle, "one\ntwo\n");
    }

    #[test]
    fn unavailable_empty_and_out_of_range_sources_are_rejected() {
        assert!(extract(b"", None).is_err());
        assert!(
            extract(
                b"line",
                Some(EvidenceRange {
                    start_line: 0,
                    end_line: 1
                })
            )
            .is_err()
        );
        assert!(
            extract(
                b"line",
                Some(EvidenceRange {
                    start_line: 2,
                    end_line: 1
                })
            )
            .is_err()
        );
        assert!(
            extract(
                b"line",
                Some(EvidenceRange {
                    start_line: 1,
                    end_line: 2
                })
            )
            .is_err()
        );
        assert!(extract(&[0xff, 0xfe], None).is_err());
        assert!(checked_relative("../escape").is_err());
        assert!(checked_relative("/absolute").is_err());
        assert!(checked_relative(".git/config").is_err());
    }

    #[test]
    fn worktree_reading_rejects_missing_and_symlinked_sources() {
        let root = tempfile::tempdir().unwrap();
        let workspace = root.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        std::fs::write(workspace.join("source.txt"), "line one\nline two\n").unwrap();
        let (bytes, hash) = read_worktree_file(&workspace, "source.txt").unwrap();
        assert_eq!(bytes, b"line one\nline two\n");
        assert_eq!(hash, format!("sha256:{:x}", Sha256::digest(&bytes)));

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(workspace.join("source.txt"), workspace.join("link.txt"))
                .unwrap();
            assert!(read_worktree_file(&workspace, "link.txt").is_err());
        }
        assert!(read_worktree_file(&workspace, "missing.txt").is_err());
        assert!(read_worktree_file(&workspace, "../escape.txt").is_err());
    }
}

#[cfg(test)]
mod pipeline_tests {
    use super::*;
    use sdable_core::authority::CreateChangeInput;
    use sdable_core::authority_storage::AuthorityRepository;
    use sdable_core::evidence::{
        EvidenceKind, EvidenceOrigin, EvidenceProvenance, EvidenceReference, EvidenceSnapshot,
        EvidenceSource,
    };
    use std::process::Command;

    fn git(path: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn fixture() -> (
        tempfile::TempDir,
        AuthorityRepository,
        sdable_core::authority::ChangeRecord,
        String,
        PathBuf,
        PathBuf,
    ) {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let workspace = root.path().join("workspace");
        std::fs::create_dir(&source).unwrap();
        std::fs::create_dir(&workspace).unwrap();
        std::fs::create_dir_all(workspace.join("src")).unwrap();
        std::fs::write(workspace.join("src/lib.rs"), "alpha\nbeta\n").unwrap();
        git(&source, &["init", "--initial-branch=main"]);
        std::fs::create_dir(source.join("src")).unwrap();
        std::fs::write(source.join("src/lib.rs"), "one\ntwo\nthree\n").unwrap();
        git(&source, &["add", "--all"]);
        git(&source, &["commit", "-m", "fixture"]);
        let commit = git(&source, &["rev-parse", "HEAD"]);

        let project = ProjectId::from("reference-pipeline".to_owned());
        let mut repository =
            AuthorityRepository::create_project(&root.path().join("project.sqlite3"), &project)
                .unwrap();
        let draft = repository
            .create_change(
                &project,
                "create".to_string().into(),
                CreateChangeInput {
                    title: "Reference pipeline".into(),
                    description: "Saved source".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let running = repository
            .begin_running_with_basis(
                &project,
                &draft.id,
                "run".to_string().into(),
                draft.revision,
                "attempt".to_string().into(),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                "head".into(),
                "catalog".into(),
                vec![],
            )
            .unwrap();
        (root, repository, running, commit, source, workspace)
    }

    fn submit(
        repository: &mut AuthorityRepository,
        change: &sdable_core::authority::ChangeRecord,
        kind: EvidenceKind,
        summary: &str,
        content: &str,
        origin: EvidenceOrigin,
        command: &str,
    ) -> sdable_core::evidence::EvidenceSubmissionResult {
        repository
            .submit_snapshot(
                &change.project_id,
                &change.id,
                change.attempt_id.as_ref().unwrap(),
                None,
                EvidenceSnapshot {
                    kind,
                    summary: summary.into(),
                    content: content.into(),
                    origin: Some(origin),
                },
                vec![],
                "basis".into(),
                EvidenceProvenance {
                    source: EvidenceSource::AgentReport,
                    source_action_execution: None,
                },
                command.into(),
                None,
            )
            .unwrap()
    }

    #[test]
    fn commit_worktree_and_terminal_sources_are_read_and_replay_after_cleanup() {
        let (root, mut repository, change, commit, source, workspace) = fixture();
        let project = change.project_id.clone();
        let change_id = change.id.clone();
        let attempt = change.attempt_id.clone().unwrap();

        let commit_reference = EvidenceReference::CommitFile {
            path: "src/lib.rs".into(),
            commit: commit.clone(),
            range: Some(sdable_core::evidence::EvidenceRange {
                start_line: 2,
                end_line: 2,
            }),
        };
        let git = crate::git::Git::new(crate::control_plane::process::command_executor());
        let git = git.session();
        let (commit_content, commit_origin) = resolve_with(
            &commit_reference,
            None,
            |path, commit| {
                let selected = path.to_owned();
                let files = git
                    .read_selected_commit_files(&source, commit, std::slice::from_ref(&selected))
                    .map_err(ErrorInput::source)?;
                files
                    .into_iter()
                    .find(|(candidate, _)| candidate == Path::new(path))
                    .map(|(_, bytes)| bytes)
                    .ok_or_else(|| ErrorInput::message("missing commit source"))
            },
            |_| Err(ErrorInput::message("worktree reader is not used")),
            |_| Err(ErrorInput::message("terminal reader is not used")),
        )
        .unwrap();
        assert_eq!(commit_content, "two\n");
        assert!(matches!(
            commit_origin,
            EvidenceOrigin::CommitFile {
                requested_range: Some(_),
                ..
            }
        ));
        let commit_receipt = submit(
            &mut repository,
            &change,
            EvidenceKind::Code,
            "Committed line",
            &commit_content,
            commit_origin.clone(),
            "commit-command",
        );
        let commit_replay = repository
            .replay_referenced_evidence(
                &project,
                &change_id,
                EvidenceKind::Code,
                &commit_reference,
                "Committed line",
                &[],
                "commit-command",
            )
            .unwrap()
            .expect("commit snapshot replays");
        assert_eq!(commit_replay.evidence.id, commit_receipt.evidence.id);

        let worktree_reference = EvidenceReference::WorktreeFile {
            path: "src/lib.rs".into(),
            range: Some(sdable_core::evidence::EvidenceRange {
                start_line: 1,
                end_line: 2,
            }),
        };
        let (worktree_content, worktree_origin) = resolve_with(
            &worktree_reference,
            Some("head"),
            |_, _| Err(ErrorInput::message("commit reader is not used")),
            |path| read_worktree_file(&workspace, path),
            |_| Err(ErrorInput::message("terminal reader is not used")),
        )
        .unwrap();
        assert_eq!(worktree_content, "alpha\nbeta\n");
        let worktree_receipt = submit(
            &mut repository,
            &change,
            EvidenceKind::Code,
            "Worktree lines",
            &worktree_content,
            worktree_origin.clone(),
            "worktree-command",
        );
        std::fs::write(workspace.join("src/lib.rs"), "rewritten\n").unwrap();
        std::fs::remove_file(workspace.join("src/lib.rs")).unwrap();
        let worktree_replay = repository
            .replay_referenced_evidence(
                &project,
                &change_id,
                EvidenceKind::Code,
                &worktree_reference,
                "Worktree lines",
                &[],
                "worktree-command",
            )
            .unwrap()
            .expect("worktree snapshot replays after the source is cleaned");
        assert_eq!(worktree_replay.evidence.id, worktree_receipt.evidence.id);
        assert_eq!(worktree_replay.evidence.content, worktree_content);
        assert_eq!(
            worktree_replay.evidence.origin.as_ref(),
            Some(&worktree_origin)
        );

        let workspace_id = change.workspace.id.as_ref().unwrap().as_str();
        let terminal_workspace = crate::git::workspace_path(&source, workspace_id).unwrap();
        std::fs::create_dir_all(&terminal_workspace).unwrap();
        let prepared = crate::commands::terminal_capture::prepare_registered(
            &mut repository,
            &project,
            &attempt,
            "terminal-request",
            &terminal_workspace,
            workspace_id,
        )
        .unwrap();
        std::fs::write(&prepared.output_path, b"failed command output\n").unwrap();
        let terminal_reference = EvidenceReference::TerminalCapture {
            capture_id: prepared.capture_id.clone(),
            range: None,
        };
        let terminal_bytes = crate::commands::terminal_capture::read_registered(
            &repository,
            &project,
            &attempt,
            &terminal_workspace,
            workspace_id,
            &prepared.capture_id,
        )
        .unwrap();
        let (terminal_content, terminal_origin) = resolve_with(
            &terminal_reference,
            None,
            |_, _| Err(ErrorInput::message("commit reader is not used")),
            |_| Err(ErrorInput::message("worktree reader is not used")),
            |_| Ok(terminal_bytes.clone()),
        )
        .unwrap();
        assert_eq!(terminal_content, "failed command output\n");
        let terminal_receipt = submit(
            &mut repository,
            &change,
            EvidenceKind::Terminal,
            "Failed command",
            &terminal_content,
            terminal_origin,
            "terminal-command",
        );
        std::fs::remove_file(&prepared.output_path).unwrap();
        let terminal_replay = repository
            .replay_referenced_evidence(
                &project,
                &change_id,
                EvidenceKind::Terminal,
                &terminal_reference,
                "Failed command",
                &[],
                "terminal-command",
            )
            .unwrap()
            .expect("terminal snapshot replays after the log is removed");
        assert_eq!(terminal_replay.evidence.id, terminal_receipt.evidence.id);

        let stored = repository
            .evidence_for_change(&project, &change_id)
            .unwrap()
            .evidence_for_change(&project, &change_id);
        assert_eq!(
            stored
                .iter()
                .find(|record| record.id == worktree_receipt.evidence.id)
                .unwrap()
                .content,
            "alpha\nbeta\n"
        );
        assert_eq!(
            stored
                .iter()
                .find(|record| record.id == terminal_receipt.evidence.id)
                .unwrap()
                .content,
            "failed command output\n"
        );
        let _ = root;
    }

    #[test]
    fn rejected_binding_does_not_persist_the_referenced_snapshot() {
        let (_root, mut repository, change, _commit, source, workspace) = fixture();
        let project = change.project_id.clone();
        let change_id = change.id.clone();
        let reference = EvidenceReference::WorktreeFile {
            path: "src/lib.rs".into(),
            range: None,
        };
        let (content, origin) = resolve_with(
            &reference,
            None,
            |_, _| Err(ErrorInput::message("commit reader is not used")),
            |path| read_worktree_file(&workspace, path),
            |_| Err(ErrorInput::message("terminal reader is not used")),
        )
        .unwrap();
        let before = repository
            .evidence_for_change(&project, &change_id)
            .unwrap()
            .evidence_for_change(&project, &change_id)
            .len();
        let error = repository
            .submit_snapshot(
                &project,
                &change_id,
                change.attempt_id.as_ref().unwrap(),
                None,
                EvidenceSnapshot {
                    kind: EvidenceKind::Code,
                    summary: "Rejected".into(),
                    content,
                    origin: Some(origin),
                },
                vec![sdable_core::evidence::EvidenceBindingInput {
                    requirement_key: "requirement:not-in-this-change".into(),
                    applicability_rationale: "Mismatched binding".into(),
                    limitations: vec![],
                }],
                "basis".into(),
                EvidenceProvenance {
                    source: EvidenceSource::AgentReport,
                    source_action_execution: None,
                },
                "rejected-command".into(),
                None,
            )
            .unwrap_err();
        assert!(!error.as_error().to_string().is_empty());
        assert_eq!(
            repository
                .evidence_for_change(&project, &change_id)
                .unwrap()
                .evidence_for_change(&project, &change_id)
                .len(),
            before,
            "the whole submission is rejected without evidence or bindings"
        );
        assert!(
            repository
                .replay_referenced_evidence(
                    &project,
                    &change_id,
                    EvidenceKind::Code,
                    &reference,
                    "Rejected",
                    &[],
                    "rejected-command",
                )
                .unwrap()
                .is_none()
        );
        let _ = source;
    }

    fn assert_commit_rejection(error: &ErrorInput, resolved: &str) {
        let rejection = error
            .operation_rejection()
            .expect("an abbreviated commit identity is a pure input rejection");
        assert_eq!(
            rejection.data.as_ref().unwrap()["issues"][0]["path"],
            "evidence.commit"
        );
        assert!(rejection.message.contains(resolved), "{}", rejection.message);
    }

    #[test]
    fn abbreviated_commit_identities_are_rejected_as_input_and_the_uppercase_identity_reads() {
        let (_root, _repository, _change, commit, source, _workspace) = fixture();
        let git = crate::git::test_session();
        assert_eq!(
            read_commit_file(&git, &source, "src/lib.rs", &commit).unwrap(),
            b"one\ntwo\nthree\n"
        );

        let uppercase = commit.to_ascii_uppercase();
        let normalized = crate::commands::capture_evidence::normalize_commit(&uppercase);
        assert_eq!(normalized, commit);
        assert_eq!(
            read_commit_file(&git, &source, "src/lib.rs", &normalized).unwrap(),
            b"one\ntwo\nthree\n"
        );

        let abbreviated = &commit[..9];
        let error = read_commit_file(&git, &source, "src/lib.rs", abbreviated).unwrap_err();
        assert_commit_rejection(&error, &commit);
    }

    #[test]
    fn a_resolved_sha256_prefix_is_rejected_and_the_full_identity_reads() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        std::fs::create_dir(&source).unwrap();
        git(&source, &["init", "--object-format=sha256", "--initial-branch=main"]);
        std::fs::create_dir(source.join("src")).unwrap();
        std::fs::write(source.join("src/lib.rs"), "sha256 source\n").unwrap();
        git(&source, &["add", "--all"]);
        git(&source, &["commit", "-m", "sha256 fixture"]);
        let commit = git(&source, &["rev-parse", "HEAD"]);
        assert_eq!(commit.len(), 64);

        let git = crate::git::test_session();
        let abbreviated = &commit[..40];
        assert!(crate::git::valid_oid(abbreviated));
        let error = read_commit_file(&git, &source, "src/lib.rs", abbreviated).unwrap_err();
        assert_commit_rejection(&error, &commit);

        assert_eq!(
            read_commit_file(&git, &source, "src/lib.rs", &commit).unwrap(),
            b"sha256 source\n"
        );

        let uppercase = commit.to_ascii_uppercase();
        let normalized = crate::commands::capture_evidence::normalize_commit(&uppercase);
        assert_eq!(normalized, commit);
        assert_eq!(
            read_commit_file(&git, &source, "src/lib.rs", &normalized).unwrap(),
            b"sha256 source\n"
        );
    }

    #[test]
    fn an_unresolvable_complete_identity_remains_a_git_failure() {
        let (_root, _repository, _change, _commit, source, _workspace) = fixture();
        let git = crate::git::test_session();
        let error = read_commit_file(&git, &source, "src/lib.rs", &"a".repeat(40)).unwrap_err();
        assert!(
            error.operation_rejection().is_none(),
            "a real Git read failure must keep its original reporting path"
        );
        assert!(error.as_error().to_string().contains("Git command failed"));
    }
}
