//! Construct commands for a caller-owned Git runtime and process supervisor.
use std::{path::Path, process::Command};

pub fn prepare<'a>(command: &mut Command, path: &Path, args: &[&'a str], writing: bool) -> &'a str {
    for key in [
        "GIT_DIR",
        "GIT_COMMON_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_COUNT",
        "GIT_EXTERNAL_DIFF",
        "GIT_DIFF_OPTS",
    ] {
        command.env_remove(key);
    }
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["--no-pager", "--no-lazy-fetch", "-C"])
        .arg(path);
    let mut iter = args.iter().copied();
    let verb = loop {
        match iter.next() {
            Some("-c") => {
                iter.next();
            }
            Some(s) if s.starts_with('-') => continue,
            other => break other.unwrap_or_default(),
        }
    };
    if matches!(
        verb,
        "status" | "diff" | "log" | "show" | "ls-files" | "rev-list" | "hash-object" | "write-tree"
    ) {
        command.env("GIT_OPTIONAL_LOCKS", "0").args([
            "-c",
            "diff.autoRefreshIndex=false",
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
        ]);
    }
    if matches!(verb, "log" | "show") {
        command.args(["-c", "log.showSignature=false"]);
    }
    if !writing && verb != "config" {
        // Discovery/observation does not grant permission to launch fsmonitor.
        command.args(["-c", "core.fsmonitor=false"]);
    }

    verb
}

pub fn append(command: &mut Command, args: &[&str]) {
    let mut options = args.iter();
    while let Some(argument) = options.next() {
        command.arg(argument);
        if matches!(*argument, "diff" | "show" | "log") {
            command.args(["--no-ext-diff", "--no-textconv"]);
            command.args(options);
            break;
        }
    }
}
