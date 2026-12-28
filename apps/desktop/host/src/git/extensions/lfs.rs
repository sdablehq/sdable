use super::{GitMaterialError, Invocation, Operation, Path, unsupported};

impl<'a> Invocation<'a> {
    pub(super) fn checkout_target(&self) -> Option<&'a str> {
        match (self.command, self.arguments) {
            // Accept installs the ref before resetting the checkout.
            ("update-ref", [reference, target, ..]) if reference.starts_with("refs/heads/") => {
                Some(*target)
            }
            ("worktree", ["add", .., target]) if !self.has("--orphan") => Some(*target),
            ("rebase" | "merge" | "reset" | "checkout" | "switch", [.., target])
                if !target.starts_with('-') && !self.has("--") =>
            {
                Some(*target)
            }
            _ => None,
        }
    }
}

impl Operation {
    pub(super) fn check_lfs_checkout(
        &self,
        path: &Path,
        target: &str,
        command: &str,
    ) -> Result<(), GitMaterialError> {
        if !cfg!(windows) || !self.configuration(path)?.requires_lfs() {
            return Ok(());
        }
        // Ask Git to resolve nested attributes and macros. Check the incoming
        // tree before worktree add can create a branch or update-ref can move it.
        let mut paths = self
            .run_git(
                path,
                &["ls-tree", "-r", "-z", "--name-only", "--full-tree", target],
            )?
            .stdout;
        paths.extend(self.run_git(path, &["ls-files", "--cached", "-z"])?.stdout);
        let mut scopes = vec![format!("--source={target}"), "--cached".to_owned()];
        if command == "rebase" {
            // Replayed files can match a rule present only upstream. Include
            // files added and removed between the endpoints, and each
            // intermediate revision that changes attributes.
            let range = format!("{target}..HEAD");
            paths.extend(
                self.run_git(
                    path,
                    &[
                        "log",
                        "--format=",
                        "-z",
                        "--name-only",
                        "--no-renames",
                        "--no-merges",
                        &range,
                        "--",
                    ],
                )?
                .stdout,
            );
            let commits = self.run_git(
                path,
                &[
                    "log",
                    "--format=%H",
                    &range,
                    "--",
                    ":(glob)**/.gitattributes",
                ],
            )?;
            for revision in crate::git::git_text(&commits.stdout)?.lines() {
                scopes.push(format!("--source={revision}"));
            }
        }
        let unique: std::collections::BTreeSet<_> = paths
            .split(|b| *b == 0)
            .filter(|name| !name.is_empty())
            .collect();
        let mut names = Vec::with_capacity(paths.len());
        for name in unique {
            names.extend_from_slice(name);
            names.push(0);
        }
        if names.is_empty() {
            return Ok(());
        }
        for scope in scopes {
            let result = self.git_input(
                path,
                &["check-attr", &scope, "-z", "--stdin", "filter"],
                names.clone(),
            )?;
            let mut fields = result.split(|byte| *byte == 0);
            for name in names
                .split(|byte| *byte == 0)
                .filter(|name| !name.is_empty())
            {
                if fields.next() != Some(name) || fields.next() != Some(b"filter".as_slice()) {
                    return Err(unsupported(
                        command,
                        "Invalid Git filter attribute response",
                    ));
                }
                match fields.next() {
                    Some(b"lfs") => {
                        return Err(unsupported(
                            command,
                            "Required Git LFS conversion cannot be isolated",
                        ));
                    }
                    Some(_) => {}
                    None => return Err(unsupported(command, "Missing Git filter attribute")),
                }
            }
            if fields.next() != Some(b"".as_slice()) || fields.next().is_some() {
                return Err(unsupported(
                    command,
                    "Invalid Git filter attribute boundary",
                ));
            }
        }
        Ok(())
    }
}
