use super::*;

pub(crate) struct GitTreeEntry {
    pub mode: String,
    pub kind: String,
    pub object: String,
    pub path: PathBuf,
}

impl GitSession {
    pub(crate) fn retain_governance_pin(
        &self,
        source: &Path,
        pin: &str,
    ) -> Result<String, GitMaterialError> {
        self.with_operation("retain_governance_pin")
            .with_write(source, |git| {
                let blob = git.git_input(
                    source,
                    &["hash-object", "-w", "--stdin"],
                    pin.as_bytes().to_vec(),
                )?;
                let object = git_text(&blob)?.trim();
                let reference = format!(
                    "refs/sdable/governance/{}/{object}",
                    sdable_core::openspec::SDABLE_SCHEMA_NAME
                );
                git.run_git(source, &["update-ref", "--no-deref", &reference, object])?;
                Ok(object.to_owned())
            })
    }

    pub(crate) fn read_openspec_tree(
        &self,
        source: &Path,
        commit: &str,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        self.read()
            .read_openspec_tree(source, commit)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn read_blob(
        &self,
        source: &Path,
        object: &str,
    ) -> Result<Vec<u8>, GitMaterialError> {
        self.read()
            .read_blob(source, object)
            .map_err(GitMaterialError::classified)
    }
}

impl Operation {
    fn read_openspec_tree(
        &self,
        source: &Path,
        commit: &str,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        self.verify_exact_commit(source, commit)?;
        if commit == UNBORN_HEAD {
            return Ok(Vec::new());
        }
        self.read_openspec_entries(source, commit)
    }

    fn read_openspec_entries(
        &self,
        source: &Path,
        commit: &str,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        let Some(root) = self
            .list_tree(source, commit, false)?
            .into_iter()
            .find(|entry| entry.path == Path::new("openspec"))
        else {
            return Ok(Vec::new());
        };
        let mut entries = if root.mode == "040000" && root.kind == "tree" {
            self.list_tree(source, &root.object, true)?
                .into_iter()
                .map(|mut entry| {
                    entry.path = root.path.join(entry.path);
                    entry
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        entries.insert(0, root);
        Ok(entries)
    }

    pub(super) fn read_blob(
        &self,
        source: &Path,
        object: &str,
    ) -> Result<Vec<u8>, GitMaterialError> {
        if !valid_oid(object) {
            return Err(GitMaterialError::ReadFailed(
                "blob read requires an exact object identity".into(),
            ));
        }
        Ok(self.run_git(source, &["cat-file", "blob", object])?.stdout)
    }

    pub(super) fn entries_at_paths<'a>(
        &self,
        source: &Path,
        commit: &'a str,
        paths: impl IntoIterator<Item = &'a str>,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        let mut args = vec![
            "--literal-pathspecs",
            "ls-tree",
            "--full-tree",
            "-z",
            commit,
            "--",
        ];
        let fixed = args.len();
        let mut entries = Vec::new();
        let mut bytes = 0;
        for path in paths {
            if args.len() > fixed && (bytes + path.len() > 64 * 1024 || args.len() >= 2048) {
                entries.extend(parse_tree(&self.run_git(source, &args)?.stdout)?);
                args.truncate(fixed);
                bytes = 0;
            }
            bytes += path.len() + 1;
            args.push(path);
        }
        if args.len() > fixed {
            entries.extend(parse_tree(&self.run_git(source, &args)?.stdout)?);
        }
        Ok(entries)
    }

    pub(super) fn list_tree(
        &self,
        source: &Path,
        tree: &str,
        recursive: bool,
    ) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
        if !valid_oid(tree) {
            return Err(GitMaterialError::ReadFailed(
                "tree read requires an exact object identity".into(),
            ));
        }
        let mut args = vec!["ls-tree", "--full-tree", "-z"];
        if recursive {
            args.extend(["-r", "-t"]);
        }
        args.push(tree);
        let output = self.run_git(source, &args)?;
        parse_tree(&output.stdout)
    }
}

fn parse_tree(bytes: &[u8]) -> Result<Vec<GitTreeEntry>, GitMaterialError> {
    let invalid = || GitMaterialError::ReadFailed("invalid Git tree entry".into());
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = bytes.strip_suffix(b"\0").ok_or_else(invalid)?;
    bytes
        .split(|byte| *byte == 0)
        .map(|entry| {
            let tab = entry
                .iter()
                .position(|byte| *byte == b'\t')
                .ok_or_else(invalid)?;
            let mut fields = git_text(&entry[..tab])?.split_whitespace();
            let (Some(mode), Some(kind), Some(object), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                return Err(invalid());
            };
            if !valid_oid(object) {
                return Err(invalid());
            }
            let path = native_path(&entry[tab + 1..])?;
            safe_relative_path(&path)?;
            Ok(GitTreeEntry {
                mode: mode.into(),
                kind: kind.into(),
                object: object.into(),
                path,
            })
        })
        .collect()
}

fn native_path(bytes: &[u8]) -> Result<PathBuf, GitMaterialError> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Ok(PathBuf::from(std::ffi::OsString::from_vec(bytes.to_vec())))
    }
    #[cfg(not(unix))]
    {
        git_text(bytes).map(PathBuf::from)
    }
}
