use super::*;
use crate::query::{self, native_error};
use std::io::{Read, Write};

#[derive(Clone, Copy, Debug)]
pub enum FileClass {
    Tracked,
    Untracked,
    Ignored,
    TrackedAndUntracked,
}
#[derive(Clone, Copy, Debug)]
pub enum IgnoreFile {
    Shared,
    Local,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexItem {
    pub path: String,
    pub mode: String,
    pub object: String,
    pub stage: u8,
    pub skip_worktree: bool,
}
#[derive(Debug)]
pub struct Gitlink {
    pub path: String,
    pub head: Option<String>,
    pub index: Option<String>,
    pub conflicted: bool,
    pub restore_recurses: bool,
}
#[derive(Debug)]
pub struct SubmoduleView {
    pub link: Gitlink,
    pub checkout: Option<String>,
    pub status: Result<WorkStatus>,
    pub range: Result<Option<Comparison>>,
}

impl Repository {
    pub fn files(&self, which: FileClass, paths: &[&str]) -> Result<Vec<String>> {
        query::files(&self.runner(), self.root(), which, paths).map_err(native_error)
    }

    pub fn index_entries(&self, paths: &[&str]) -> Result<Vec<IndexItem>> {
        Ok(query::index_flags(&self.runner(), self.root(), paths)
            .map_err(native_error)?
            .into_iter()
            .map(|entry| IndexItem {
                path: entry.path,
                mode: entry.mode,
                object: entry.object,
                stage: entry.stage,
                skip_worktree: entry.skip_worktree,
            })
            .collect())
    }

    /// Rules only also checks paths that are already in the index.
    pub fn ignored(&self, paths: &[&str], rules_only: bool) -> Result<Vec<String>> {
        query::ignored(
            paths,
            rules_only,
            |args, input| self.output(Access::Read, args, Some(&input)),
            |out| Failure::exit("check-ignore", out),
        )
        .map_err(native_error)
    }

    pub fn suggest_ignores(&self) -> Result<Vec<String>> {
        let mut candidates = Vec::new();
        for name in [
            "node_modules",
            ".next",
            "dist",
            "build",
            "target",
            "vendor",
            ".dart_tool",
            ".gradle",
            ".turbo",
            "Pods",
        ] {
            if fs::symlink_metadata(self.root().join(name)).is_ok_and(|m| m.is_dir()) {
                candidates.push(format!("{name}/"));
            }
        }
        let skipped = self.ignored(
            &candidates.iter().map(String::as_str).collect::<Vec<_>>(),
            true,
        )?;
        candidates.retain(|s| !skipped.contains(s));
        Ok(candidates)
    }

    /// Appends a caller-approved Git pattern. Returns false for an existing rule.
    pub fn append_ignore(&self, file: IgnoreFile, pattern: &str) -> Result<bool> {
        if pattern.trim().is_empty() || pattern.contains(['\n', '\r', '\0']) {
            return Err(invalid());
        }
        let _guard = self.lock()?;
        let path = match file {
            IgnoreFile::Shared if self.is_bare() => return Err(invalid()),
            IgnoreFile::Shared => self.root().join(".gitignore"),
            IgnoreFile::Local => location(self.common(), "info/exclude")?,
        };
        let parent = path.parent().ok_or_else(invalid)?;
        if !parent.try_exists()? {
            fs::create_dir(parent)?;
        }
        let meta = regular(&path)?;
        let mut original = Vec::new();
        if meta.is_some() {
            let mut options = fs::OpenOptions::new();
            options.read(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
            }
            let mut f = options.open(&path)?;
            if !f.metadata()?.is_file() {
                return Err(invalid());
            }
            f.read_to_end(&mut original)?;
        }
        let mut data = original.clone();
        if !query::append_rule(&mut data, pattern).map_err(native_error)? {
            return Ok(false);
        }
        let mut next = tempfile::NamedTempFile::new_in(parent)?;
        next.write_all(&data)?;
        if let Some(m) = meta {
            if m.permissions().readonly()
                || regular(&path)?.is_none()
                || fs::read(&path)? != original
            {
                return Err(Failure::Invalid(
                    "Ignore file changed or is read-only".into(),
                ));
            }
            next.as_file().set_permissions(m.permissions())?;
            next.persist(&path).map_err(|e| e.error)?;
        } else {
            next.persist_noclobber(&path).map_err(|e| e.error)?;
        }
        let verify = || -> Result<()> {
            if regular(&path)?.is_none()
                || !fs::read(&path)?.ends_with(format!("{pattern}\n").as_bytes())
            {
                return Err(invalid());
            }
            Ok(())
        };
        verify().map_err(|e| Failure::Partial {
            stage: "verify ignore file".into(),
            cause: Box::new(e),
            head: None,
        })?;
        Ok(true)
    }

    /// Include deleted and unmerged links. A child checkout has a separate
    /// repository binding and may be unavailable even when the link exists.
    pub fn gitlinks(&self, paths: &[&str]) -> Result<Vec<Gitlink>> {
        let recurse = self.output(
            Access::Read,
            &["config", "--bool", "--get", "submodule.recurse"],
            None,
        )?;
        let restore_recurses = recurse.status.success() && recurse.stdout == b"true\n";
        let mut links = BTreeMap::new();
        let empty = |path: String| Gitlink {
            path,
            head: None,
            index: None,
            conflicted: false,
            restore_recurses,
        };
        if let Some(head) = self.head()? {
            for entry in self.tree_entries(&head, true, paths)? {
                if entry.mode != "160000" {
                    continue;
                }
                let path = utf(&entry.path)?.to_owned();
                let mut link = empty(path.clone());
                link.head = Some(entry.object);
                links.insert(path, link);
            }
        }
        for item in self.index_entries(paths)? {
            if item.mode != "160000" {
                continue;
            }
            let link = links
                .entry(item.path.clone())
                .or_insert_with(|| empty(item.path));
            if item.stage == 0 {
                link.index = Some(item.object);
            } else {
                link.conflicted = true;
            }
        }
        Ok(links.into_values().collect())
    }

    pub fn submodule_view(
        &self,
        path: &str,
        child: &Repository,
        staged: bool,
        q: DiffQuery<'_>,
    ) -> Result<SubmoduleView> {
        let link = self
            .gitlinks(&[path])?
            .into_iter()
            .find(|v| v.path == path)
            .ok_or_else(invalid)?;
        if child.root() != location(self.root(), path)?
            || child.common() == self.common()
            || child.is_bare()
        {
            return Err(Failure::Invalid(
                "Submodule checkout does not match the gitlink".into(),
            ));
        }
        let checkout = child.head()?;
        let status = child.inspect_status(StatusQuery::default());
        let range = if link.conflicted {
            Err(Failure::Invalid("Unmerged gitlink".into()))
        } else if staged {
            match (&link.head, &link.index) {
                (Some(a), Some(b)) => child.compare(Against::Commits(a, b), q).map(Some),
                _ => Ok(None),
            }
        } else if let Some(base) = link.index.as_deref().or(link.head.as_deref()) {
            child.compare(Against::Worktree(base), q).map(Some)
        } else {
            Ok(None)
        };
        Ok(SubmoduleView {
            link,
            checkout,
            status,
            range,
        })
    }
}
