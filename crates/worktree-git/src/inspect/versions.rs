use super::*;
use crate::objects::TreeEntry;
use std::io::Read;

#[derive(Clone, Copy, Debug)]
pub enum Version<'a> {
    Revision(&'a str),
    Index(u8),
    Worktree,
    Object(&'a str),
    Buffer(&'a [u8]),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Missing,
    Directory,
    Gitlink(String),
    TooLarge(u64),
    Bytes(Vec<u8>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileVersion {
    pub mode: Option<String>,
    pub object: Option<String>,
    pub content: Content,
    pub from_sparse_index: bool,
}
impl FileVersion {
    pub(super) fn missing() -> Self {
        Self {
            mode: None,
            object: None,
            content: Content::Missing,
            from_sparse_index: false,
        }
    }
    fn indexed(mode: String, object: String) -> Self {
        let content = match mode.as_str() {
            "160000" => Content::Gitlink(object.clone()),
            "040000" => Content::Directory,
            _ => Content::Missing,
        };
        Self {
            mode: Some(mode),
            object: Some(object),
            content,
            from_sparse_index: false,
        }
    }
    pub fn preview(&self) -> Preview {
        match &self.content {
            Content::Bytes(b) => preview(b),
            Content::Gitlink(id) => Preview::Text(format!("Subproject commit {id}\n")),
            Content::Missing => Preview::Missing,
            Content::Directory => Preview::Directory,
            Content::TooLarge(n) => Preview::TooLarge(*n),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preview {
    Missing,
    Directory,
    TooLarge(u64),
    Text(String),
    Utf16 { little_endian: bool, text: String },
    Binary,
}
pub(super) fn preview(bytes: &[u8]) -> Preview {
    let le = bytes.starts_with(&[0xff, 0xfe]) && !bytes.starts_with(&[0xff, 0xfe, 0, 0]);
    if (le || bytes.starts_with(&[0xfe, 0xff])) && bytes.len() % 2 == 0 {
        let units: Vec<_> = bytes[2..]
            .chunks_exact(2)
            .map(|v| {
                if le {
                    u16::from_le_bytes([v[0], v[1]])
                } else {
                    u16::from_be_bytes([v[0], v[1]])
                }
            })
            .collect();
        if let Ok(text) = String::from_utf16(&units)
            && !text.contains('\0')
        {
            return Preview::Utf16 {
                little_endian: le,
                text,
            };
        }
    }
    if !bytes.contains(&0)
        && let Ok(text) = std::str::from_utf8(bytes)
    {
        return Preview::Text(text.into());
    }
    Preview::Binary
}
#[derive(Debug, Clone, Copy)]
pub enum Conversion {
    Textconv,
    Checkout,
    CheckoutWithTransport,
}

fn bounded(path: &Path, limit: u64) -> Result<Content> {
    let Some(meta) = regular(path)? else {
        return Ok(Content::Missing);
    };
    if meta.len() > limit {
        return Ok(Content::TooLarge(meta.len()));
    }
    let f = crate::query::open_regular(path).map_err(crate::query::native_error)?;
    let mut bytes = Vec::new();
    f.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(invalid());
    }
    Ok(Content::Bytes(bytes))
}

pub use crate::lfs::Pointer as LfsPointer;
impl LfsPointer {
    pub fn parse_preview(bytes: &[u8]) -> Option<Self> {
        let mut fields = std::str::from_utf8(bytes).ok()?.lines();
        if !matches!(
            fields.next()?,
            "version https://git-lfs.github.com/spec/v1"
                | "version https://hawser.github.com/spec/v1"
        ) {
            return None;
        }
        let mut hash = None;
        let mut size = None;
        for field in fields {
            if let Some(s) = field.strip_prefix("oid sha256:")
                && hash.is_none()
            {
                hash = Some(s);
            } else if let Some(s) = field.strip_prefix("size ")
                && size.is_none()
            {
                size = Some(s.parse().ok()?);
            } else if !field.starts_with("ext-") {
                return None;
            }
        }
        let oid = hash?;
        if oid.len() != 64 || !oid.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        Some(Self {
            oid: oid.to_lowercase(),
            size: size?,
        })
    }
}

impl Repository {
    pub fn tree_entries(
        &self,
        revision: &str,
        recursive: bool,
        paths: &[&str],
    ) -> Result<Vec<TreeEntry>> {
        let rev = if crate::valid_oid(revision) {
            revision.to_owned()
        } else {
            self.resolve(revision)?
        };
        let mut args = vec!["ls-tree", "--full-tree", "-z"];
        if recursive {
            args.extend(["-r", "-t"]);
        }
        args.push(&rev);
        path_args(&mut args, paths)?;
        crate::objects::parse_tree::<std::convert::Infallible>(&self.run(
            Access::Read,
            &args,
            None,
        )?)
        .map_err(|e| Failure::Invalid(e.to_string()))
    }
    pub fn attributes(&self, path: &str, cached: bool) -> Result<BTreeMap<String, String>> {
        relative(path)?;
        let mut args = vec!["check-attr", "-z", "--all"];
        if cached {
            args.push("--cached");
        }
        args.extend(["--", path]);
        let bytes = self.run(Access::Read, &args, None)?;
        let mut fields = records(&bytes)?;
        let mut values = BTreeMap::new();
        while fields.next().is_some() {
            let name = fields.next().ok_or_else(invalid)?;
            values.insert(name.into(), fields.next().ok_or_else(invalid)?.into());
        }
        Ok(values)
    }

    /// Conversion may run configured processes. A caller requests it separately
    /// from raw object reads and decides whether to authorize downloads.
    pub fn convert_blob(
        &self,
        object: &str,
        path: &str,
        conversion: Conversion,
    ) -> Result<Vec<u8>> {
        relative(path)?;
        oid(object)?;
        let _guard = self.lock()?;
        let mode = if matches!(conversion, Conversion::Textconv) {
            "--textconv"
        } else {
            "--filters"
        };
        let access = if matches!(conversion, Conversion::CheckoutWithTransport) {
            Access::Network
        } else {
            Access::Write
        };
        self.run(
            access,
            &["cat-file", mode, &format!("--path={path}"), object],
            None,
        )
    }

    pub fn lfs_storage(&self) -> Result<PathBuf> {
        let out = self.output(
            Access::Read,
            &["config", "--path", "-z", "--get", "lfs.storage"],
            None,
        )?;
        match out.status.code() {
            Some(1) => Ok(self.common().join("lfs")),
            Some(0) => Ok(self
                .common()
                .join(records(&out.stdout)?.next().ok_or_else(invalid)?)),
            _ => Err(Failure::exit("config", out)),
        }
    }
    /// Passing an external store authorizes that exact directory. Read only the
    /// verified local object. Never run LFS or a smudge filter.
    pub fn read_lfs(
        &self,
        pointer: &LfsPointer,
        external_store: Option<&Path>,
        limit: u64,
    ) -> Result<Content> {
        let hash = &pointer.oid;
        if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        if pointer.size > limit {
            return Ok(Content::TooLarge(pointer.size));
        }
        let storage = self.lfs_storage()?;
        if !storage.try_exists()? {
            return Ok(Content::Missing);
        }
        let root = storage.canonicalize()?;
        if !root.starts_with(self.common())
            && external_store
                .map(Path::canonicalize)
                .transpose()?
                .as_deref()
                != Some(root.as_path())
        {
            return Err(Failure::Invalid(
                "External LFS storage needs authorization".into(),
            ));
        }
        let mut bytes = Vec::new();
        match pointer.verified(&root) {
            Ok(f) => f.take(limit.saturating_add(1)).read_to_end(&mut bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Content::Missing),
            Err(e) => return Err(e.into()),
        };
        if bytes.len() as u64 != pointer.size || digest(&bytes) != *hash {
            return Err(invalid());
        }
        Ok(Content::Bytes(bytes))
    }

    fn disk_version(&self, name: &str, limit: u64) -> Result<FileVersion> {
        if self.is_bare() {
            return Err(invalid());
        }
        let path = location(self.root(), name)?;
        let mut result = FileVersion::missing();
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if let Some(item) = self
                    .index_entries(&[name])?
                    .into_iter()
                    .find(|i| i.path == name && i.skip_worktree && i.stage == 0)
                {
                    result = FileVersion::indexed(item.mode, item.object);
                    result.from_sparse_index = true;
                }
                return Ok(result);
            }
            Err(e) => return Err(e.into()),
        };
        if meta.is_symlink() {
            result.mode = Some("120000".into());
            let bytes = crate::query::working_bytes(
                &path,
                &meta,
                usize::try_from(limit).unwrap_or(usize::MAX),
            )
            .map_err(crate::query::native_error)?
            .bytes
            .ok_or_else(invalid)?;
            result.content = if bytes.len() as u64 > limit {
                Content::TooLarge(bytes.len() as u64)
            } else {
                Content::Bytes(bytes)
            };
        } else if meta.is_dir() {
            result.content = Content::Directory;
            if path.join(".git").try_exists()? {
                let nested = self.at(&path)?;
                if nested.root() == path
                    && let Some(id) = nested.head()?
                {
                    result = FileVersion::indexed("160000".into(), id);
                }
            }
        } else {
            let executable = crate::query::executable(&meta);
            result.mode = Some(if executable { "100755" } else { "100644" }.into());
            result.content = bounded(&path, limit)?;
        }
        Ok(result)
    }

    /// Resolve modes first so gitlinks are never dereferenced as blobs. Read
    /// content in a binary-safe batch only after checking each size.
    pub fn read_versions(
        &self,
        requests: &[(Version<'_>, &str)],
        limit: u64,
    ) -> Result<Vec<FileVersion>> {
        let mut values = Vec::with_capacity(requests.len());
        let mut revisions = BTreeMap::new();
        for &(side, path) in requests {
            relative(path)?;
            let mut value = FileVersion::missing();
            match side {
                Version::Worktree => value = self.disk_version(path, limit)?,
                Version::Buffer(bytes) => {
                    value.mode = Some("100644".into());
                    value.content = if bytes.len() as u64 > limit {
                        Content::TooLarge(bytes.len() as u64)
                    } else {
                        Content::Bytes(bytes.to_vec())
                    };
                }
                Version::Object(id) => value.object = Some(oid(id)?.into()),
                Version::Revision(r) => {
                    if !revisions.contains_key(r) {
                        revisions.insert(r, self.resolve(r)?);
                    }
                    if let Some(entry) = self
                        .tree_entries(revisions.get(r).ok_or_else(invalid)?, false, &[path])?
                        .into_iter()
                        .find(|e| e.path == Path::new(path))
                    {
                        value = FileVersion::indexed(entry.mode, entry.object);
                    }
                }
                Version::Index(stage) => {
                    if stage > 3 {
                        return Err(invalid());
                    }
                    if let Some(entry) = self
                        .index_entries(&[path])?
                        .into_iter()
                        .find(|e| e.path == path && e.stage == stage)
                    {
                        value = FileVersion::indexed(entry.mode, entry.object);
                    }
                }
            }
            values.push(value);
        }
        let mut check = String::new();
        let mut pending = Vec::new();
        for (i, value) in values.iter().enumerate() {
            if let Some(id) = &value.object
                && value.content == Content::Missing
            {
                pending.push(i);
                check.push_str(id);
                check.push('\n');
            }
        }
        if pending.is_empty() {
            return Ok(values);
        }
        let out = self.run(
            Access::Read,
            &["cat-file", "--batch-check"],
            Some(check.as_bytes()),
        )?;
        let mut lines = std::str::from_utf8(&out)?.lines();
        let mut read = String::new();
        let mut sizes = Vec::new();
        for i in pending {
            let item = &mut values[i];
            let header = lines.next().ok_or_else(invalid)?;
            let fields: Vec<_> = header.split_ascii_whitespace().collect();
            if let [_, "missing"] = fields.as_slice() {
                if item.mode.is_some() {
                    return Err(Failure::Invalid("Referenced blob is unavailable".into()));
                }
                continue;
            }
            let [id, "blob", len] = fields.as_slice() else {
                return Err(invalid());
            };
            if !item
                .object
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(id))
            {
                return Err(invalid());
            }
            let size = number::<u64>(len)?;
            if size > limit {
                item.content = Content::TooLarge(size);
            } else {
                read.push_str(id);
                read.push('\n');
                sizes.push((i, header, usize::try_from(size).map_err(|_| invalid())?));
            }
        }
        if lines.next().is_some() {
            return Err(invalid());
        }
        if sizes.is_empty() {
            return Ok(values);
        }
        let bytes = self.run(
            Access::Read,
            &["cat-file", "--batch"],
            Some(read.as_bytes()),
        )?;
        let mut rest = bytes.as_slice();
        for (i, header, n) in sizes {
            rest = rest
                .strip_prefix(header.as_bytes())
                .and_then(|v| v.strip_prefix(b"\n"))
                .ok_or_else(invalid)?;
            let (body, tail) = rest.split_at_checked(n).ok_or_else(invalid)?;
            rest = tail.strip_prefix(b"\n").ok_or_else(invalid)?;
            values[i].content = Content::Bytes(body.to_vec());
        }
        if !rest.is_empty() {
            return Err(invalid());
        }
        Ok(values)
    }
}
