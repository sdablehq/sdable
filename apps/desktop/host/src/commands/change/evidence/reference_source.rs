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
