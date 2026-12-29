use super::material::{GitWorkingFile, working_file};
use super::*;
use std::{collections::BTreeMap, io::Write};

const RECORD: &str = "sdable-checkout-outputs-v1";

// This record belongs to one registration. Git removes it with that
// registration. It contains no commands and is never written on reuse.
pub(super) fn record(checkout: &worktree_git::Checkout) -> Result<(), GitMaterialError> {
    let files = checkout
        .untracked
        .iter()
        .map(|path| working_file(&checkout.path, path))
        .collect::<Result<Vec<_>, _>>()?;
    let data = serde_json::to_vec(&files).map_err(|_| exact_material::changed())?;
    let mut file =
        fs::File::create_new(checkout.git_dir.join(RECORD)).map_err(cleanup_read_failure)?;
    file.write_all(&data)
        .and_then(|_| file.sync_all())
        .map_err(cleanup_read_failure)
}

impl Operation {
    // Only subtract exact, still-untracked outputs. A later edit, mode
    // change or explicit git add makes that path ordinary project input.
    pub(super) fn checkout_outputs(
        &self,
        path: &Path,
        untracked: &[PathBuf],
    ) -> Result<Vec<PathBuf>, GitMaterialError> {
        if untracked.is_empty() || !path.join(".git").is_file() {
            return Ok(vec![]);
        }
        let admin = self.required_git_path(path, &["rev-parse", "--absolute-git-dir"])?;
        let record = admin.join(RECORD);
        match fs::symlink_metadata(&record) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Ok(meta) if meta.is_file() => {}
            Err(e) => return Err(cleanup_read_failure(e)),
            _ => return Err(exact_material::changed()),
        }
        let files: Vec<GitWorkingFile> =
            serde_json::from_slice(&fs::read(record).map_err(cleanup_read_failure)?)
                .map_err(|_| exact_material::changed())?;
        let saved: BTreeMap<_, _> = files.iter().map(|f| (&f.path, f)).collect();
        let mut outputs = Vec::new();
        for name in untracked {
            if let Some(file) = saved.get(name)
                && &working_file(path, name)? == *file
            {
                outputs.push(name.clone());
            }
        }
        Ok(outputs)
    }

    pub(super) fn untracked_outputs(&self, path: &Path) -> Result<Vec<PathBuf>, GitMaterialError> {
        if !path.join(".git").is_file() {
            return Ok(vec![]);
        }
        let names = self.run_git(path, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        let untracked = names
            .stdout
            .split(|b| *b == 0)
            .filter(|n| !n.is_empty())
            .map(|name| git_text(name).map(PathBuf::from))
            .collect::<Result<Vec<_>, _>>()?;
        self.checkout_outputs(path, &untracked)
    }

    pub(super) fn stage_candidate(
        &self,
        path: &Path,
        index: Option<&Path>,
    ) -> Result<(), GitMaterialError> {
        let outputs = self.untracked_outputs(path)?;
        let (args, input): (&[&str], _) = if outputs.is_empty() {
            (&["add", "--all", "--", ".", ":(exclude).sdable"], None)
        } else {
            let mut paths = b".\0:(exclude).sdable\0".to_vec();
            for output in outputs {
                paths.extend_from_slice(b":(top,exclude,literal)");
                paths.extend_from_slice(output.as_os_str().as_encoded_bytes());
                paths.push(0);
            }
            (
                &[
                    "add",
                    "--all",
                    "--pathspec-from-file=-",
                    "--pathspec-file-nul",
                ],
                Some(paths),
            )
        };
        let out = self.execute_git(path, args, index, input, None, || {})?;
        if !out.status.success() {
            return Err(command_failure(&out));
        }
        Ok(())
    }
}
