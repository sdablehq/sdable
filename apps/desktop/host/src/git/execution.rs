use super::*;
use sdable_core::command_execution::CommandObserver;
use std::sync::Mutex;

// Drain stdout through the existing process owner. Keep one extra byte so
// read_material can distinguish an exact-size preview from a truncated one.
enum DiffOutput {
    Fingerprint(Sha256),
    Preview(Vec<u8>),
}

struct DiffStream(Mutex<DiffOutput>);

impl CommandObserver for DiffStream {
    fn observe(&self, chunk: &[u8]) -> Result<(), ErrorInput> {
        let mut output = self
            .0
            .lock()
            .map_err(|_| ErrorInput::message("Diff stream unavailable"))?;
        match &mut *output {
            DiffOutput::Fingerprint(hash) => hash.update(chunk),
            DiffOutput::Preview(bytes) => {
                let remaining = (256 * 1024 + 1) - bytes.len();
                bytes.extend_from_slice(&chunk[..remaining.min(chunk.len())]);
            }
        }
        Ok(())
    }
    fn check(&self) -> Result<(), ErrorInput> {
        Ok(())
    }
}

pub(super) fn owner_failure(error: ErrorInput) -> GitMaterialError {
    GitMaterialError::CommandFailed(error.as_error().to_string()).with_cause(error)
}

impl Operation {
    pub(super) fn commit_tree_message(message: &str) -> Vec<u8> {
        let mut bytes = message.as_bytes().to_vec();
        if !bytes.ends_with(b"\n") {
            bytes.push(b'\n');
        }
        bytes
    }
    pub(super) fn git_input(
        &self,
        path: &Path,
        args: &[&str],
        input: Vec<u8>,
    ) -> Result<Vec<u8>, GitMaterialError> {
        let output = self.execute_git(path, args, None, Some(input), None, || {})?;
        if !output.status.success() {
            return Err(command_failure(&output));
        }
        Ok(output.stdout)
    }
    pub(super) fn git_output(
        &self,
        path: &Path,
        args: &[&str],
    ) -> Result<Output, GitMaterialError> {
        self.execute_git(path, args, None, None, None, || {})
    }

    pub(super) fn git_output_unchecked(
        &self,
        path: &Path,
        args: &[&str],
    ) -> Result<Output, GitMaterialError> {
        let configuration = self.configuration(path)?;
        self.execute_configured_git(path, args, None, None, Some(&configuration), None, || {})
    }

    pub(super) fn git_output_index(
        &self,
        path: &Path,
        index: &Path,
        args: &[&str],
        input: Option<Vec<u8>>,
    ) -> Result<Output, GitMaterialError> {
        self.execute_git(path, args, Some(index), input, None, || {})
    }

    fn execute_git(
        &self,
        path: &Path,
        args: &[&str],
        index: Option<&Path>,
        input: Option<Vec<u8>>,
        observer: Option<Arc<dyn CommandObserver>>,
        on_dispatch: impl FnOnce(),
    ) -> Result<Output, GitMaterialError> {
        let configuration = self.configuration(path)?;
        // Override hooks only when every active hook was checked and at least
        // one exact, bundled LFS forwarding hook would otherwise execute.
        let mut checked = Vec::new();
        let args = if self.check_extensions(path, args)? {
            checked.extend(["-c", "core.hooksPath=/dev/null"]);
            checked.extend_from_slice(args);
            checked.as_slice()
        } else {
            args
        };
        self.execute_configured_git(
            path,
            args,
            index,
            input,
            Some(&configuration),
            observer,
            on_dispatch,
        )
    }

    pub(super) fn git_configuration_output(
        &self,
        path: &Path,
        args: &[&str],
    ) -> Result<Output, GitMaterialError> {
        self.execute_configured_git(path, args, None, None, None, None, || {})
    }

    fn execute_configured_git(
        &self,
        path: &Path,
        args: &[&str],
        index: Option<&Path>,
        input: Option<Vec<u8>>,
        configuration: Option<&configuration::Configuration>,
        observer: Option<Arc<dyn CommandObserver>>,
        on_dispatch: impl FnOnce(),
    ) -> Result<Output, GitMaterialError> {
        if let Some(progress) = &self.cleanup_progress {
            progress.check().map_err(owner_failure)?;
        }
        (self.check)().map_err(owner_failure)?;
        let timeout = self
            .deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(|| GitMaterialError::TimedOut("operation"))?;
        let timeout = self.command_cap.map_or(timeout, |cap| timeout.min(cap));
        let runtime = self.runtime()?;
        let mut command = Command::new(runtime.program());
        runtime.bind(&mut command);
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
        if let Some(configuration) = configuration {
            configuration.apply(&mut command);
        }
        command
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_EDITOR", ":")
            .env("GIT_SEQUENCE_EDITOR", ":")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_PAGER", "cat")
            .arg("--no-pager")
            .arg("--no-lazy-fetch")
            .arg("-C")
            .arg(path)
            .args([
                "-c",
                "core.fsmonitor=false",
                "-c",
                "diff.autoRefreshIndex=false",
                "-c",
                "log.showSignature=false",
                "-c",
                "maintenance.auto=false",
                "-c",
                "gc.auto=0",
            ]);
        if configuration.is_some() {
            self.bind_lfs(&mut command, path, args)?;
        }
        if let Some(index) = index {
            command
                .env("GIT_INDEX_FILE", index)
                .args(["-c", "core.splitIndex=false"]);
        }
        let mut options = args.iter();
        while let Some(argument) = options.next() {
            command.arg(argument);
            if matches!(*argument, "diff" | "show" | "log") {
                command.args(["--no-ext-diff", "--no-textconv"]);
                command.args(options);
                break;
            }
        }
        let lease = Box::new((self.permit.clone(), self.workspace_write.clone()));
        on_dispatch();
        let result = if let Some(progress) = &self.cleanup_progress {
            self.executor
                .output_cleanup(command, input, timeout, lease, progress.clone())
        } else if let Some(observer) = observer {
            self.executor
                .output_observed(command, input, timeout, lease, observer)
        } else {
            self.executor.output(command, input, timeout, lease)
        }
        .map_err(|error| {
            let error = if runtime.managed() && error.find_source::<std::io::Error>().is_some() {
                crate::managed_git::startup_failure(runtime.program(), error)
            } else {
                error
            };
            owner_failure(
                self.cleanup_progress
                    .as_ref()
                    .map_or(error.clone(), |progress| progress.stop(error)),
            )
        });
        if result.is_ok() {
            if let Some(progress) = &self.cleanup_progress {
                progress.check().map_err(owner_failure)?;
            }
        }
        result
    }

    fn collect_diff(
        &self,
        path: &Path,
        args: &[&str],
        initial: DiffOutput,
    ) -> Result<DiffOutput, GitMaterialError> {
        let stream = Arc::new(DiffStream(Mutex::new(initial)));
        let observer = if self.runtime()?.managed() && self.cleanup_progress.is_none() {
            Some(stream.clone() as Arc<dyn CommandObserver>)
        } else {
            None
        };
        let output = self.execute_git(path, args, None, None, observer, || {})?;
        if !output.status.success() {
            return Err(command_failure(&output));
        }
        // The cleanup owner and external test executors return captured output.
        // The streaming owner returns empty stdout after draining it.
        stream.observe(&output.stdout).map_err(owner_failure)?;
        let mut state = stream
            .0
            .lock()
            .map_err(|_| GitMaterialError::ReadFailed("Diff stream unavailable".into()))?;
        Ok(std::mem::replace(
            &mut *state,
            DiffOutput::Preview(Vec::new()),
        ))
    }

    pub(super) fn preview_diff(
        &self,
        path: &Path,
        args: &[&str],
    ) -> Result<Vec<u8>, GitMaterialError> {
        match self.collect_diff(path, args, DiffOutput::Preview(Vec::new()))? {
            DiffOutput::Preview(bytes) => Ok(bytes),
            _ => unreachable!(),
        }
    }

    pub(super) fn hash_diff(
        &self,
        path: &Path,
        args: &[&str],
        hash: Sha256,
    ) -> Result<Sha256, GitMaterialError> {
        match self.collect_diff(path, args, DiffOutput::Fingerprint(hash))? {
            DiffOutput::Fingerprint(hash) => Ok(hash),
            _ => unreachable!(),
        }
    }

    pub(super) fn run_git(
        &self,
        path: &Path,
        args: &[&str],
    ) -> Result<GitOutput, GitMaterialError> {
        self.run_git_on_dispatch(path, args, || {})
    }

    pub(super) fn run_git_on_dispatch(
        &self,
        path: &Path,
        args: &[&str],
        on_dispatch: impl FnOnce(),
    ) -> Result<GitOutput, GitMaterialError> {
        let output = self.execute_git(path, args, None, None, None, on_dispatch)?;
        if !output.status.success() {
            return Err(command_failure(&output));
        }
        Ok(GitOutput {
            stdout: output.stdout,
        })
    }

    pub(super) fn git_value(
        &self,
        path: &Path,
        args: &[&str],
    ) -> Result<Option<String>, GitMaterialError> {
        let output = self.run_git(path, args)?;
        let value = git_text(&output.stdout)?.trim();
        Ok((!value.is_empty()).then(|| value.to_owned()))
    }

    #[cfg(test)]
    pub(super) fn commit_message(
        &self,
        path: &Path,
        commit: &str,
    ) -> Result<String, GitMaterialError> {
        let raw = self.run_git(path, &["cat-file", "commit", commit])?.stdout;
        let boundary = raw
            .windows(2)
            .position(|part| part == b"\n\n")
            .ok_or_else(|| GitMaterialError::ReadFailed("Commit has no message boundary".into()))?;
        Ok(git_text(&raw[boundary + 2..])?.to_owned())
    }

    pub(super) fn matches_host_commit(
        &self,
        path: &Path,
        commit: &str,
        tree: &str,
        parent: &str,
        message: &str,
    ) -> Result<bool, GitMaterialError> {
        let raw = self.run_git(path, &["cat-file", "commit", commit])?.stdout;
        let boundary = raw
            .windows(2)
            .position(|part| part == b"\n\n")
            .ok_or_else(|| GitMaterialError::ReadFailed("Commit has no message boundary".into()))?;
        let headers = git_text(&raw[..boundary])?;
        let lines: Vec<&str> = headers.lines().collect();
        let trees: Vec<&str> = lines
            .iter()
            .filter_map(|s| s.strip_prefix("tree "))
            .collect();
        let parents: Vec<&str> = lines
            .iter()
            .filter_map(|s| s.strip_prefix("parent "))
            .collect();
        let expected: Vec<&str> = if parent == UNBORN_HEAD {
            vec![]
        } else {
            vec![parent]
        };
        let author: Vec<&str> = lines
            .iter()
            .filter_map(|s| s.strip_prefix("author "))
            .collect();
        let committer: Vec<&str> = lines
            .iter()
            .filter_map(|s| s.strip_prefix("committer "))
            .collect();
        Ok(trees == [tree]
            && parents == expected
            && author.len() == 1
            && committer.len() == 1
            && raw[boundary + 2..] == Self::commit_tree_message(message))
    }

    pub(super) fn verify_host_commit(
        &self,
        path: &Path,
        commit: &str,
        tree: &str,
        parent: &str,
        message: &str,
    ) -> Result<(), GitMaterialError> {
        if !self.matches_host_commit(path, commit, tree, parent, message)? {
            return Err(GitMaterialError::ReadFailed(
                "Host commit differs from its exact tree, parent or message".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
