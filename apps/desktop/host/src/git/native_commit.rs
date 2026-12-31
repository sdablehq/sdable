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
        worktree_git::DirectoryIdentity::require().map_err(cleanup_read_failure)?;
        if !worktree_git::query::exact_tree(&worktree::Runner(self), path, tree)? {
            return Err(invalid("Accept requires an exact tree"));
        }
        self.verify_exact_commit(path, parent)?;
        self.check_checkout_filters(path, tree)?;
        let signers = plumbing::signers(self, path)?;
        let checkout = self.observe_settled_checkout(path)?;
        let intent = Intent {
            source: path.canonicalize().map_err(cleanup_read_failure)?,
            reference: checkout.branch.clone().unwrap_or_default(),
            previous: checkout.head,
            parent: parent.into(),
            tree: tree.into(),
            message: message.into(),
            author: signers.author.clone(),
            committer: signers.committer.clone(),
            signing: signers.signing,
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
        let branch = format!("sdable-accept/{key}");
        let prep = plumbing::Preparation {
            source: path,
            checkout: &work,
            branch: &branch,
            parent: commit_parent(parent),
            tree,
        };
        let reader = worktree::Runner(self);
        let ownership = root.join("ownership");
        let finish = || -> Result<String, GitMaterialError> {
            let owner = if fresh {
                record(&plan, &bytes)?;
                let owner =
                    prep.prepare(self, &reader, || self.verify_lfs_checkout(&work, tree))?;
                let encoded = serde_json::to_vec(&owner).map_err(|e| invalid(&e.to_string()))?;
                record(&ownership, &encoded)?;
                record(&root.join("dispatched"), &bytes)?;
                prep.require_owner(&reader, &owner, prep.parent)?;
                let mut options = worktree_git::edit::Commit::staged(message);
                options.allow_empty = true;
                plumbing::commit_index(&options, Some(intent.signing), |args, input| {
                    self.git_input(&work, &args, input.to_vec())
                })?;
                Some(owner)
            } else {
                if fs::read(&plan).map_err(cleanup_read_failure)? != bytes
                    || fs::read(root.join("dispatched")).map_err(cleanup_read_failure)? != bytes
                {
                    return Err(invalid("Incomplete Accept preparation requires inspection"));
                }
                match fs::symlink_metadata(&ownership) {
                    Ok(meta) if meta.is_file() => Some(
                        serde_json::from_slice(
                            &fs::read(&ownership).map_err(cleanup_read_failure)?,
                        )
                        .map_err(|_| invalid("Invalid preparation identity"))?,
                    ),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    _ => return Err(invalid("Cannot verify preparation identity")),
                }
            };
            let recorded = result.try_exists().map_err(cleanup_read_failure)?;
            let oid = if recorded {
                fs::read_to_string(&result).map_err(cleanup_read_failure)?
            } else {
                prep.result(&reader, owner.as_ref())?
            };
            prep.verify(self, &oid, message, &signers, invalid)?;
            if !recorded {
                if self.observe_settled_checkout(&work)?.dirty() {
                    return Err(invalid("Commit hook changed preparation material"));
                }
                self.verify_lfs_checkout(&work, tree)?;
                record(&result, oid.as_bytes())?;
                if let Some(owner) = owner {
                    prep.release(self, &reader, &owner, &oid)?;
                }
            }
            Ok(oid)
        };
        finish().map_err(|primary| {
            primary.with_handling_failure(ErrorInput::source(prep.inspect(&reader)))
        })
    }
}
