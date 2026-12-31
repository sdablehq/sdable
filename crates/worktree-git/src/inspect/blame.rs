use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub enum BlameSource<'a> {
    Revision(&'a str),
    Buffer(&'a [u8]),
    Disk,
}
#[derive(Clone, Copy, Debug)]
pub struct BlameQuery<'a> {
    pub source: BlameSource<'a>,
    /// One-based, inclusive source lines.
    pub lines: Option<(usize, usize)>,
    pub ignore: &'a [&'a str],
    pub ignore_file: Option<&'a str>,
    pub reset_configured_ignore: bool,
    pub known_token: Option<&'a str>,
}
impl Default for BlameQuery<'_> {
    fn default() -> Self {
        Self {
            source: BlameSource::Revision("HEAD"),
            lines: None,
            ignore: &[],
            ignore_file: None,
            reset_configured_ignore: false,
            known_token: None,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Attribution {
    pub line: usize,
    pub original_line: usize,
    pub path: String,
    pub commit: Option<String>,
    pub previous: Option<(String, String)>,
    pub boundary: bool,
    pub ignored: bool,
    pub unblamable: bool,
    pub author: Option<String>,
    pub email: Option<String>,
}
#[derive(Debug)]
pub enum Blame {
    Unborn,
    Untracked,
    Unchanged,
    Loaded {
        base: String,
        token: String,
        lines: Vec<Attribution>,
        commits: Vec<CommitDetail>,
    },
}

fn path_name(s: &str) -> Result<String> {
    if !s.starts_with('"') {
        return Ok(s.into());
    }
    let quoted = s
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .ok_or_else(invalid)?;
    let mut bytes = quoted.bytes();
    let mut out = Vec::new();
    while let Some(c) = bytes.next() {
        if c != b'\\' {
            out.push(c);
            continue;
        }
        let escaped = bytes.next().ok_or_else(invalid)?;
        out.push(match escaped {
            b'a' => 7,
            b'b' => 8,
            b't' => 9,
            b'n' => 10,
            b'v' => 11,
            b'f' => 12,
            b'r' => 13,
            b'\\' | b'"' => escaped,
            b'0'..=b'3' => {
                let mut value = escaped - b'0';
                for _ in 0..2 {
                    let digit = bytes
                        .next()
                        .filter(|d| matches!(d, b'0'..=b'7'))
                        .ok_or_else(invalid)?;
                    value = value * 8 + (digit - b'0');
                }
                value
            }
            _ => return Err(invalid()),
        });
    }
    Ok(String::from_utf8(out)?)
}

fn parse_lines(data: &[u8]) -> Result<Vec<Attribution>> {
    let mut rows = data.split(|c| *c == b'\n').peekable();
    let mut lines = vec![];
    while let Some(row) = rows.next() {
        if row.is_empty() && rows.peek().is_none() {
            break;
        }
        let mut header = std::str::from_utf8(row)?.split_whitespace();
        let hash = header.next().ok_or_else(invalid)?;
        let commit = if hash.bytes().all(|b| b == b'0') {
            None
        } else {
            Some(oid(hash)?.into())
        };
        let mut item = Attribution {
            commit,
            original_line: number(header.next().ok_or_else(invalid)?)?,
            line: number(header.next().ok_or_else(invalid)?)?,
            path: String::new(),
            previous: None,
            boundary: false,
            ignored: false,
            unblamable: false,
            author: None,
            email: None,
        };
        loop {
            let field = rows.next().ok_or_else(invalid)?;
            if field.starts_with(b"\t") {
                break;
            }
            let s = std::str::from_utf8(field)?;
            let (key, value) = s.split_once(' ').unwrap_or((s, ""));
            match key {
                "filename" => item.path = path_name(value)?,
                "previous" => {
                    let (id, name) = value.split_once(' ').ok_or_else(invalid)?;
                    item.previous = Some((oid(id)?.into(), path_name(name)?));
                }
                "author" => item.author = Some(value.into()),
                "author-mail" => item.email = Some(value.trim_matches(['<', '>']).into()),
                "boundary" => item.boundary = true,
                "ignored" => item.ignored = true,
                "unblamable" => item.unblamable = true,
                _ => (),
            }
        }
        if item.path.is_empty() {
            return Err(invalid());
        }
        lines.push(item);
    }
    Ok(lines)
}

impl Repository {
    pub fn blame_lines(&self, path: &str, q: BlameQuery<'_>) -> Result<Blame> {
        relative(path)?;
        let mut args = vec!["blame", "--line-porcelain", "--encoding=UTF-8"];
        let range;
        if let Some((a, b)) = q.lines {
            if a == 0 || b < a {
                return Err(invalid());
            }
            range = format!("{a},{b}");
            args.extend(["-L", &range]);
        }
        if q.reset_configured_ignore {
            args.extend(["--ignore-revs-file", ""]);
        }
        if let Some(name) = q.ignore_file {
            if regular(&location(self.root(), name)?)?.is_none() {
                return Err(invalid());
            }
            args.extend(["--ignore-revs-file", name]);
        }
        let ignored = q
            .ignore
            .iter()
            .map(|r| self.resolve(r))
            .collect::<Result<Vec<_>>>()?;
        for id in &ignored {
            args.extend(["--ignore-rev", id]);
        }
        let mut input = None;
        let base = match q.source {
            BlameSource::Revision(r) => {
                if r == "HEAD" {
                    self.head()?
                } else {
                    Some(self.resolve(r)?)
                }
            }
            _ => self.head()?,
        };
        let Some(base) = base else {
            return Ok(Blame::Unborn);
        };
        let tracked = self
            .tree_entries(&base, false, &[path])?
            .into_iter()
            .any(|entry| entry.path == Path::new(path) && entry.kind == "blob");
        if !tracked
            && (matches!(q.source, BlameSource::Revision(_))
                || !self.index_entries(&[path])?.iter().any(|i| i.path == path))
        {
            return Ok(Blame::Untracked);
        }
        match q.source {
            BlameSource::Revision(_) => args.push(&base),
            BlameSource::Buffer(bytes) => {
                args.extend(["--contents", "-"]);
                input = Some(bytes);
            }
            BlameSource::Disk => {
                location(self.root(), path)?;
            }
        }
        args.extend(["--", path]);
        let bytes = self.run(Access::Read, &args, input)?;
        if !matches!(q.source, BlameSource::Revision(_)) && self.head()?.as_ref() != Some(&base) {
            return Err(Failure::Invalid("HEAD moved during blame".into()));
        }
        let lines = parse_lines(&bytes)?;
        let ids = lines
            .iter()
            .filter_map(|line| line.commit.as_deref())
            .collect::<BTreeSet<_>>();
        let commits = self.commit_details(&ids.into_iter().collect::<Vec<_>>())?;
        let token = digest(format!("{base} {path:?} {} {commits:?}", digest(&bytes)).as_bytes());
        if q.known_token == Some(&token) {
            return Ok(Blame::Unchanged);
        }
        Ok(Blame::Loaded {
            base,
            token,
            lines,
            commits,
        })
    }
}
