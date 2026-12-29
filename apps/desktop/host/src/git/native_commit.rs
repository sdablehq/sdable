use super::*;
use std::io::Write;

// Persist the exact inputs before dispatch. A retry may only inspect the
// dedicated ref or the recorded object. It must never repeat a signature.
#[derive(Serialize, Deserialize, PartialEq)]
struct Intent {
    source: PathBuf,
    reference: String,
    previous: Option<String>,
    parent: String,
    tree: String,
    message: String,
    author: String,
    committer: String,
    signing: bool,
}

fn record(path: &Path, bytes: &[u8]) -> Result<(), GitMaterialError> {
    let mut f = fs::File::create_new(path).map_err(cleanup_read_failure)?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(cleanup_read_failure)
}

fn identity(value: &str) -> &str {
    value.rsplit_once('>').map_or(value, |(name, _)| name)
}

fn invalid(reason: &str) -> GitMaterialError {
    GitMaterialError::BasisChanged(reason.into())
}

impl Operation {
    pub(super) fn commit_accept_tree(
        &self,
        path: &Path,
        tree: &str,
        parent: &str,
        message: &str,
    ) -> Result<String, GitMaterialError> {
        if !valid_oid(tree) || self.resolve_ref(path, &format!("{tree}^{{tree}}"))? != tree {
            return Err(invalid("Accept requires an exact tree"));
        }
        self.verify_exact_commit(path, parent)?;
        self.check_checkout_filters(path, tree)?;
        let ident = |var: &str| {
            self.git_value(path, &["var", var])?
                .map(|v| identity(&v).to_owned())
                .ok_or_else(|| invalid("Git identity unavailable"))
        };
        let sign = self.git_output(path, &["config", "--bool", "--get", "commit.gpgSign"])?;
        if !matches!(sign.status.code(), Some(0 | 1)) {
            return Err(command_failure(&sign));
        }
        let checkout = self.observe_settled_checkout(path)?;
        let intent = Intent {
            source: path.canonicalize().map_err(cleanup_read_failure)?,
            reference: checkout.branch.clone().unwrap_or_default(),
            previous: checkout.head,
            parent: parent.into(),
            tree: tree.into(),
            message: message.into(),
            author: ident("GIT_AUTHOR_IDENT")?,
            committer: ident("GIT_COMMITTER_IDENT")?,
            signing: sign.stdout == b"true\n",
        };
        let bytes = serde_json::to_vec(&intent).map_err(|e| invalid(&e.to_string()))?;
        let key = format!("{:x}", Sha256::digest(&bytes));
        let root = self
            .git_common_directory(path)?
            .join(format!("sdable-accept-{key}"));
        let fresh = match fs::create_dir(&root) {
            Ok(()) => true,
            Err(e)
                if e.kind() == std::io::ErrorKind::AlreadyExists
                    && fs::symlink_metadata(&root).is_ok_and(|m| m.is_dir()) =>
            {
                false
            }
            Err(e) => return Err(cleanup_read_failure(e)),
        };
        let plan = root.join("intent");
        let result = root.join("result");
        let work = root.join("checkout");
        let target = work
            .to_str()
            .ok_or_else(|| GitMaterialError::UnsafeMaterialPath(work.clone()))?;
        let branch = format!("sdable-accept/{key}");
        let reference = format!("refs/heads/{branch}");
        if fresh {
            record(&plan, &bytes)?;
            if parent == UNBORN_HEAD {
                self.run_git(
                    path,
                    &["worktree", "add", "--orphan", "-b", &branch, target],
                )?;
            } else {
                self.run_git(
                    path,
                    &[
                        "worktree",
                        "add",
                        "--no-checkout",
                        "-b",
                        &branch,
                        target,
                        parent,
                    ],
                )?;
            }
            self.run_git(&work, &["read-tree", "--reset", "-u", tree])?;
            self.verify_lfs_checkout(&work, tree)?;
            if self.git_value(&work, &["write-tree"])?.as_deref() != Some(tree) {
                return Err(invalid("Prepared index differs from accepted tree"));
            }
            record(&root.join("dispatched"), &bytes)?;
            let mut args = vec!["commit", "--allow-empty", "--cleanup=verbatim", "-F", "-"];
            if intent.signing {
                args.push("--gpg-sign");
            }
            self.git_input(&work, &args, Self::commit_tree_message(message))?;
        } else if fs::read(&plan).map_err(cleanup_read_failure)? != bytes
            || fs::read(root.join("dispatched")).map_err(cleanup_read_failure)? != bytes
        {
            return Err(invalid("Incomplete Accept preparation requires inspection"));
        }
        let recorded = result.try_exists().map_err(cleanup_read_failure)?;
        let oid = if recorded {
            fs::read_to_string(&result).map_err(cleanup_read_failure)?
        } else {
            if !fs::symlink_metadata(&work).is_ok_and(|m| m.is_dir())
                || self.git_common_directory(&work)? != self.git_common_directory(path)?
                || self.git_value(&work, &["symbolic-ref", "HEAD"])?.as_deref() != Some(&reference)
            {
                return Err(invalid("Accept preparation changed ownership"));
            }
            self.resolve_ref(path, &reference)?
        };
        if !valid_oid(&oid) || oid == parent {
            return Err(invalid(
                "Native commit outcome unknown. Inspect the preparation before retrying",
            ));
        }
        self.verify_host_commit(path, &oid, tree, parent, message)?;
        let raw = self.run_git(path, &["cat-file", "commit", &oid])?.stdout;
        let header = git_text(&raw)?
            .split_once("\n\n")
            .ok_or_else(|| invalid("Missing commit header"))?
            .0;
        for (prefix, expected) in [
            ("author ", &intent.author),
            ("committer ", &intent.committer),
        ] {
            if header
                .lines()
                .find_map(|l| l.strip_prefix(prefix))
                .map(identity)
                != Some(expected.as_str())
            {
                return Err(invalid(
                    "Prepared commit identity differs from the accepted identity",
                ));
            }
        }
        if intent.signing
            && !header
                .lines()
                .any(|s| s.starts_with("gpgsig ") || s.starts_with("gpgsig-sha256 "))
        {
            return Err(invalid("Git did not sign the accepted commit"));
        }
        if !recorded {
            if self.observe_settled_checkout(&work)?.dirty() {
                return Err(invalid("Commit hook changed preparation material"));
            }
            self.verify_lfs_checkout(&work, tree)?;
            record(&result, oid.as_bytes())?;
            if self
                .run_git(&work, &["ls-files", "--others", "-z"])?
                .stdout
                .is_empty()
            {
                self.run_git(path, &["worktree", "remove", target])?;
                self.run_git(path, &["update-ref", "-d", &reference, &oid])?;
            }
        }
        Ok(oid)
    }
}
