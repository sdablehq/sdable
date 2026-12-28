use super::{GitMaterialError, Operation};
use std::{collections::BTreeMap, fs, path::Path, process::Output};

impl Operation {
    pub(super) fn check_extensions(
        &self,
        path: &Path,
        args: &[&str],
    ) -> Result<bool, GitMaterialError> {
        let invocation = Invocation::parse(args)?;
        check(path, &invocation, |query| {
            let mut arguments = invocation.overrides.clone();
            arguments.extend_from_slice(query);
            self.git_output_unchecked(path, &arguments)
        })
    }
}

struct Invocation<'a> {
    command: &'a str,
    arguments: &'a [&'a str],
    overrides: Vec<&'a str>,
}

impl<'a> Invocation<'a> {
    fn parse(args: &'a [&'a str]) -> Result<Self, GitMaterialError> {
        let mut position = 0;
        let mut overrides = Vec::new();
        while let Some(argument) = args.get(position) {
            match *argument {
                "-c" => {
                    let value = args.get(position + 1).ok_or_else(|| {
                        GitMaterialError::ReadFailed(
                            "Git configuration override is incomplete".into(),
                        )
                    })?;
                    overrides.extend(["-c", *value]);
                    position += 2;
                }
                "--no-pager" | "--no-optional-locks" | "--literal-pathspecs" => position += 1,
                argument if !argument.starts_with('-') => break,
                _ => {
                    return Err(unsupported(
                        "invocation",
                        "unsupported Git execution option",
                    ));
                }
            }
        }
        let command = args
            .get(position)
            .ok_or_else(|| GitMaterialError::ReadFailed("Git operation has no command".into()))?;
        Ok(Self {
            command,
            arguments: &args[position + 1..],
            overrides,
        })
    }

    fn has(&self, option: &str) -> bool {
        self.arguments.contains(&option)
    }

    fn creates_commit(&self) -> bool {
        !self.has("--abort")
            && !self.has("--quit")
            && !self.has("--no-commit")
            && !(self.command == "merge" && self.has("--ff-only"))
            && matches!(
                self.command,
                "commit" | "commit-tree" | "merge" | "rebase" | "cherry-pick" | "revert" | "am"
            )
    }

    fn signs_from_configuration(&self) -> bool {
        self.creates_commit() && self.command != "commit-tree"
    }

    fn merges(&self) -> bool {
        matches!(
            self.command,
            "merge" | "merge-tree" | "rebase" | "cherry-pick" | "revert" | "am"
        )
    }

    fn changes_checkout(&self) -> bool {
        matches!(
            self.command,
            "checkout" | "switch" | "rebase" | "merge" | "cherry-pick" | "revert" | "am"
        ) || (self.command == "reset" && !self.has("--soft"))
            || (self.command == "read-tree" && self.has("-u"))
            || (self.command == "worktree" && self.arguments.first() == Some(&"add"))
    }

    fn checks_worktree(&self) -> bool {
        matches!(self.command, "add" | "status" | "commit")
            || (self.command == "diff" && !self.has("--cached") && !self.has("--staged"))
            || (self.command == "hash-object"
                && self
                    .arguments
                    .iter()
                    .any(|argument| *argument == "--path" || argument.starts_with("--path=")))
    }
}

fn check(
    path: &Path,
    operation: &Invocation<'_>,
    query: impl Fn(&[&str]) -> Result<Output, GitMaterialError>,
) -> Result<bool, GitMaterialError> {
    if matches!(
        operation.command,
        "init"
            | "config"
            | "check-attr"
            | "ls-files"
            | "ls-tree"
            | "rev-parse"
            | "show-ref"
            | "for-each-ref"
            | "cat-file"
            | "var"
            | "merge-base"
    ) || operation.command == "symbolic-ref"
        && operation
            .arguments
            .iter()
            .filter(|argument| !argument.starts_with('-'))
            .count()
            <= 1
        || operation.command == "worktree"
            && matches!(operation.arguments.first(), Some(&"list" | &"prune"))
    {
        return Ok(false);
    }
    if operation.has("--no-verify")
        || (operation.command == "commit" && operation.has("-n"))
        || operation.has("--no-gpg-sign")
    {
        return Err(unsupported(
            operation.command,
            "bypassing an existing check is not supported",
        ));
    }
    let config = Configuration::read(&query)?;
    if operation.signs_from_configuration() && config.boolean("commit.gpgsign")?
        || operation.creates_commit()
            && operation.arguments.iter().any(|argument| {
                *argument == "-S"
                    || argument.starts_with("-S")
                    || argument.starts_with("--gpg-sign")
            })
    {
        return Err(unsupported(
            operation.command,
            "required commit signing cannot be isolated",
        ));
    }
    if operation.command == "merge"
        && (config.boolean("merge.verifysignatures")? || operation.has("--verify-signatures"))
    {
        return Err(unsupported(
            operation.command,
            "required signature verification cannot be isolated",
        ));
    }
    if matches!(operation.command, "verify-commit" | "verify-tag") {
        return Err(unsupported(
            operation.command,
            "signature verification executes an external program",
        ));
    }
    check_interactive(operation, &query)?;
    let isolated = check_hooks(path, operation, &config, &query)?;
    if operation.checks_worktree() || operation.changes_checkout() || operation.merges() {
        check_configured_drivers(operation, &config)?;
    }
    Ok(isolated)
}

#[derive(Default)]
struct Configuration(BTreeMap<String, String>);

impl Configuration {
    fn read(
        query: &impl Fn(&[&str]) -> Result<Output, GitMaterialError>,
    ) -> Result<Self, GitMaterialError> {
        let output = query(&[
            "config",
            "--null",
            "--get-regexp",
            "^(core\\.hookspath|commit\\.gpgsign|merge\\.|filter\\.)",
        ])?;
        if output.status.code() == Some(1) && output.stdout.is_empty() {
            return Ok(Self::default());
        }
        let bytes = successful(output)?;
        let mut values = BTreeMap::new();
        for entry in bytes
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
        {
            let text =
                std::str::from_utf8(entry).map_err(|error| read_failure(error.to_string()))?;
            let (key, value) = text
                .split_once('\n')
                .ok_or_else(|| read_failure("Invalid Git config record"))?;
            values.insert(key.to_owned(), value.to_owned());
        }
        Ok(Self(values))
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    fn boolean(&self, name: &str) -> Result<bool, GitMaterialError> {
        match self.get(name).map(str::to_ascii_lowercase).as_deref() {
            None | Some("false" | "no" | "off" | "0") => Ok(false),
            Some("" | "true" | "yes" | "on" | "1") => Ok(true),
            Some(_) => Err(read_failure(format!(
                "Invalid boolean Git configuration: {name}"
            ))),
        }
    }
}

fn check_hooks(
    path: &Path,
    operation: &Invocation<'_>,
    config: &Configuration,
    query: &impl Fn(&[&str]) -> Result<Output, GitMaterialError>,
) -> Result<bool, GitMaterialError> {
    let mut hooks = Vec::new();
    if operation.creates_commit() && operation.command != "commit-tree" {
        hooks.extend([
            "pre-commit",
            "prepare-commit-msg",
            "commit-msg",
            "post-commit",
        ]);
        if operation.command != "commit" || operation.has("--amend") {
            hooks.push("post-rewrite");
        }
    }
    if operation.changes_checkout()
        || matches!(
            operation.command,
            "add" | "update-index" | "read-tree" | "commit"
        )
    {
        hooks.push("post-index-change");
        if operation.changes_checkout() {
            hooks.push("reference-transaction");
        }
    }
    if operation.creates_commit() && operation.command != "commit-tree"
        || matches!(
            operation.command,
            "update-ref" | "branch" | "symbolic-ref" | "reset" | "checkout" | "switch"
        )
        || operation.command == "worktree" && operation.arguments.first() == Some(&"add")
    {
        hooks.push("reference-transaction");
    }
    match operation.command {
        "rebase" => hooks.extend(["pre-rebase", "post-checkout"]),
        "merge" => hooks.extend(["pre-merge-commit", "post-merge"]),
        "checkout" | "switch" => hooks.push("post-checkout"),
        "worktree" if operation.arguments.first() == Some(&"add") => hooks.push("post-checkout"),
        "am" | "apply" => hooks.extend(["applypatch-msg", "pre-applypatch", "post-applypatch"]),
        _ => {}
    }
    if hooks.is_empty() {
        return Ok(false);
    }
    let value = successful(query(&["rev-parse", "--git-common-dir"])?)?;
    let common = text_path(&value)?;
    let common = if common.is_absolute() {
        common
    } else {
        path.join(common)
    }
    .canonicalize()
    .map_err(|error| read_failure(format!("Cannot verify protected hook directory: {error}")))?;
    let default = common.join("hooks");
    if config.get("core.hookspath").is_some() {
        let value = successful(query(&["config", "--path", "--get", "core.hooksPath"])?)?;
        let configured = text_path(&value)?;
        let configured = if configured.is_absolute() {
            configured
        } else {
            let root = successful(query(&["rev-parse", "--show-toplevel"])?)?;
            text_path(&root)?.join(configured)
        };
        if configured != default {
            return Err(unsupported(
                operation.command,
                "core.hooksPath outside the protected default hook directory cannot be isolated",
            ));
        }
    }
    let directory = default;
    match fs::symlink_metadata(&directory) {
        Ok(_) => {
            if !directory
                .canonicalize()
                .map_err(|error| read_failure(format!("Cannot verify hook directory: {error}")))?
                .starts_with(&common)
            {
                return Err(unsupported(
                    operation.command,
                    "hook directory resolves outside protected Git metadata",
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(read_failure(format!(
                "Cannot inspect hook directory: {error}"
            )));
        }
    }
    let mut isolated = false;
    for hook in hooks {
        let candidate = directory.join(&hook);
        match fs::symlink_metadata(&candidate) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                if candidate
                    .canonicalize()
                    .ok()
                    .is_none_or(|target| !target.starts_with(&common))
                {
                    return Err(unsupported(
                        operation.command,
                        format!(
                            "hook target outside protected Git metadata: {}",
                            candidate.display()
                        ),
                    ));
                }
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(read_failure(format!(
                    "Cannot inspect Git hook {}: {error}",
                    candidate.display()
                )));
            }
        }
        let metadata = match fs::metadata(&candidate) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(read_failure(format!(
                    "Cannot inspect Git hook {}: {error}",
                    candidate.display()
                )));
            }
        };
        #[cfg(unix)]
        let executable = {
            use std::os::unix::fs::PermissionsExt;
            metadata.permissions().mode() & 0o111 != 0
        };
        #[cfg(not(unix))]
        let executable = metadata.is_file();
        // Only the unmodified Git LFS 3.8.1 forwarding scripts are
        // superseded by the offline filter and post-checkout verification.
        if executable && metadata.is_file() && metadata.len() < 1024 {
            let expected = match hook {
                "post-checkout" => "8d606e58cce98604696a4abcf3ae1ebde6f9f31ac72bb0d44e2444cc39f26030",
                "post-commit" => "f3eb4d1f62924c09d481a0563a84b158c66eb2feb3431cfdb3e6760aab4d661d",
                "post-merge" => "cecb594e8fa65831654fc95e96db9f1249e09c52810c6fbb2b428280aac22158",
                _ => "",
            };
            if !expected.is_empty() && fs::read(&candidate)
                .is_ok_and(|bytes| super::exact_material::digest(&bytes) == expected) {
                isolated = true;
                continue;
            }
        }
        if executable {
            return Err(unsupported(
                operation.command,
                format!("active hook cannot be isolated: {}", candidate.display()),
            ));
        }
    }
    Ok(isolated)
}

fn check_configured_drivers(
    operation: &Invocation<'_>,
    config: &Configuration,
) -> Result<(), GitMaterialError> {
    for (key, value) in &config.0 {
        if value.trim().is_empty() {
            continue;
        }
        if let Some(driver) = key.strip_prefix("filter.") {
            if driver.ends_with(".process")
                || driver.ends_with(".clean")
                || driver.ends_with(".smudge")
            {
                let name = driver
                    .rsplit_once('.')
                    .map(|(name, _)| name)
                    .unwrap_or(driver);
                return Err(unsupported(
                    operation.command,
                    format!(
                        "filter driver {name} cannot be isolated while source attributes remain editable"
                    ),
                ));
            }
        }
        if operation.merges() && key.starts_with("merge.") && key.ends_with(".driver") {
            let name = key
                .strip_prefix("merge.")
                .unwrap()
                .strip_suffix(".driver")
                .unwrap();
            return Err(unsupported(
                operation.command,
                format!(
                    "merge driver {name} cannot be isolated while source attributes remain editable"
                ),
            ));
        }
    }
    Ok(())
}

fn check_interactive(
    operation: &Invocation<'_>,
    query: &impl Fn(&[&str]) -> Result<Output, GitMaterialError>,
) -> Result<Vec<String>, GitMaterialError> {
    let mut sources = Vec::new();
    if operation.command == "rebase"
        && operation.arguments.iter().any(|argument| {
            matches!(*argument, "-i" | "--interactive" | "-x" | "--exec")
                || argument.starts_with("--exec=")
        })
    {
        return Err(unsupported(
            operation.command,
            "interactive or exec rebase is not supported",
        ));
    }
    if operation.has("--continue")
        && matches!(operation.command, "rebase" | "cherry-pick" | "revert")
    {
        for relative in ["rebase-merge/git-rebase-todo", "sequencer/todo"] {
            if let Some(todo) = operation_file(query, relative)? {
                for line in todo.lines() {
                    let mut words = line.split_whitespace();
                    let Some(step) = words.next().filter(|step| !step.starts_with('#')) else {
                        continue;
                    };
                    match step {
                        "drop" | "d" | "noop" => continue,
                        "pick" | "p" | "squash" | "s" | "fixup" | "f" | "revert" => {
                            let remaining = words.collect::<Vec<_>>();
                            if remaining.contains(&"-c") {
                                return Err(unsupported(
                                    operation.command,
                                    "the existing rebase plan requires a message editor",
                                ));
                            }
                            let oid = remaining
                                .into_iter()
                                .find(|word| !word.starts_with('-'))
                                .ok_or_else(|| {
                                    read_failure("Incomplete existing Git continuation plan")
                                })?;
                            if !oid.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                                return Err(unsupported(
                                    operation.command,
                                    "existing continuation plan has unresolved material",
                                ));
                            }
                            sources.push(oid.to_owned());
                        }
                        _ => {
                            return Err(unsupported(
                                operation.command,
                                "the existing rebase plan requires an external command, editor, or unsupported material transition",
                            ));
                        }
                    }
                }
            }
        }
    }
    if operation.has("--abort") && operation.changes_checkout() {
        let originals: &[&str] = match operation.command {
            "rebase" | "am" => &["rebase-merge/orig-head", "rebase-apply/orig-head"],
            "merge" => &["ORIG_HEAD"],
            "cherry-pick" | "revert" => &["sequencer/head"],
            _ => &[],
        };
        for relative in originals {
            if let Some(original) = operation_file(query, relative)? {
                let oid = original.trim();
                if !oid.is_empty() && oid.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    sources.push(oid.to_owned());
                } else {
                    return Err(read_failure("Invalid original Git continuation material"));
                }
            }
        }
    }
    Ok(sources)
}

fn operation_file(
    query: &impl Fn(&[&str]) -> Result<Output, GitMaterialError>,
    relative: &str,
) -> Result<Option<String>, GitMaterialError> {
    let path = successful(query(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        relative,
    ])?)?;
    match fs::read_to_string(text_path(&path)?) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(read_failure(format!(
            "Cannot inspect existing Git operation: {error}"
        ))),
    }
}

fn text_path(bytes: &[u8]) -> Result<std::path::PathBuf, GitMaterialError> {
    let path = std::str::from_utf8(bytes).map_err(|error| read_failure(error.to_string()))?;
    let path = path.strip_suffix('\n').unwrap_or(path);
    if path.is_empty() {
        return Err(read_failure("Git returned an empty extension path"));
    }
    Ok(path.into())
}

fn successful(output: Output) -> Result<Vec<u8>, GitMaterialError> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(read_failure(format!(
            "Cannot inspect effective Git extensions: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

fn read_failure(message: impl Into<String>) -> GitMaterialError {
    GitMaterialError::ReadFailed(message.into())
}

fn unsupported(operation: &str, extension: impl Into<String>) -> GitMaterialError {
    GitMaterialError::UnsupportedExtension {
        operation: operation.into(),
        extension: extension.into(),
    }
}

#[cfg(test)]
#[path = "extensions/tests.rs"]
mod tests;
