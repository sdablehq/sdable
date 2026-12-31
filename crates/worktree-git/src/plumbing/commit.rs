use super::*;
use crate::edit::Commit;

fn identity(value: &str) -> &str {
    value.rsplit_once('>').map_or(value, |(name, _)| name)
}

pub fn identities<E>(
    mut read: impl FnMut(&[&str]) -> Result<String, E>,
) -> Result<(String, String), E> {
    Ok((
        read(&["var", "GIT_AUTHOR_IDENT"])?,
        read(&["var", "GIT_COMMITTER_IDENT"])?,
    ))
}

pub struct Signers {
    pub author: String,
    pub committer: String,
    pub signing: bool,
}

pub fn signers<X: Executor>(git: &X, path: &Path) -> Result<Signers, X::Error> {
    let sign = git.execute(
        path,
        &["config", "--bool", "--get", "commit.gpgSign"],
        None,
        None,
    )?;
    if !matches!(sign.status.code(), Some(0 | 1)) {
        return Err(X::failed("config", sign));
    }
    let (author, committer) = identities(|args| {
        let out = git.checked(path, args, None)?;
        let value = std::str::from_utf8(&out).unwrap_or_default().trim();
        if value.is_empty() {
            return Err(X::invalid("Git identity unavailable"));
        }
        Ok(identity(value).to_owned())
    })?;
    Ok(Signers {
        author,
        committer,
        signing: sign.stdout == b"true\n",
    })
}

pub fn message_bytes(message: &str) -> Vec<u8> {
    let mut bytes = message.as_bytes().to_vec();
    if !bytes.ends_with(b"\n") {
        bytes.push(b'\n')
    }
    bytes
}

/// A native commit runs project hooks. In exact mode preserve the supplied
/// message, request the previously observed signing choice and verify the object
/// separately, including when the command response is lost.
pub fn commit_index<'a, T, E>(
    options: &Commit<'a>,
    exact_signing: Option<bool>,
    dispatch: impl FnOnce(Vec<&'a str>, &[u8]) -> Result<T, E>,
) -> Result<T, E> {
    let mut args = vec!["commit"];
    for (enabled, flag) in [
        (options.signoff, "--signoff"),
        (options.amend, "--amend"),
        (options.allow_empty, "--allow-empty"),
        (options.no_verify, "--no-verify"),
    ] {
        if enabled {
            args.push(flag)
        }
    }
    if let Some(author) = options.author {
        args.extend(["--author", author]);
    }
    if exact_signing.is_some() {
        args.push("--cleanup=verbatim")
    }
    args.extend(["-F", "-"]);
    if exact_signing == Some(true) {
        args.push("--gpg-sign")
    }
    if exact_signing.is_some() {
        dispatch(args, &message_bytes(options.message))
    } else {
        dispatch(args, options.message.as_bytes())
    }
}

pub struct CommitObject<'a> {
    pub tree: &'a str,
    pub parents: Vec<&'a str>,
    author: &'a str,
    committer: &'a str,
    signed: bool,
    message: &'a [u8],
}

impl<'a> CommitObject<'a> {
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        let at = bytes.windows(2).position(|pair| pair == b"\n\n")?;
        let header = std::str::from_utf8(&bytes[..at]).ok()?;
        let field = |prefix: &str| {
            let mut values = header.lines().filter_map(|l| l.strip_prefix(prefix));
            let first = values.next()?;
            values.next().is_none().then_some(first)
        };
        let tree = field("tree ")?;
        let parents: Vec<_> = header
            .lines()
            .filter_map(|l| l.strip_prefix("parent "))
            .collect();
        if !valid_oid(tree) || parents.iter().any(|p| !valid_oid(p)) {
            return None;
        }
        Some(Self {
            tree,
            parents,
            author: identity(field("author ")?),
            committer: identity(field("committer ")?),
            signed: header
                .lines()
                .any(|s| s.starts_with("gpgsig ") || s.starts_with("gpgsig-sha256 ")),
            message: &bytes[at + 2..],
        })
    }
    pub fn matches_lineage(&self, tree: Option<&str>, parents: &[&str]) -> bool {
        tree.is_none_or(|id| id == self.tree) && self.parents == parents
    }
    pub fn matches(&self, tree: &str, parents: &[&str], message: &str) -> bool {
        self.matches_lineage(Some(tree), parents) && self.message == message_bytes(message)
    }
    pub fn signed_as(&self, expected: &Signers) -> bool {
        self.author == expected.author
            && self.committer == expected.committer
            && (!expected.signing || self.signed)
    }
}

pub fn raw_commit<X: Executor>(git: &X, path: &Path, id: &str) -> Result<Vec<u8>, X::Error> {
    if !valid_oid(id) {
        return Err(X::invalid("expected exact commit id"));
    }
    git.checked(path, &["cat-file", "commit", id], None)
}

pub fn verify_lineage<X: Executor>(
    git: &X,
    path: &Path,
    id: &str,
    tree: Option<&str>,
    parents: &[&str],
) -> Result<(), X::Error> {
    let raw = raw_commit(git, path, id)?;
    if !CommitObject::parse(&raw).is_some_and(|object| object.matches_lineage(tree, parents)) {
        return Err(X::invalid("commit differs from its exact parents or tree"));
    }
    Ok(())
}

pub fn commit_tree<X: Executor>(
    git: &X,
    path: &Path,
    tree: &str,
    parents: &[&str],
    message: &str,
) -> Result<String, X::Error> {
    if !valid_oid(tree) || parents.iter().any(|p| !valid_oid(p)) {
        return Err(X::invalid("invalid tree or parents"));
    }
    let mut args = vec!["commit-tree", tree];
    for p in parents {
        args.extend(["-p", p]);
    }
    args.extend(["-F", "-"]);
    let id = oid::<X>(&git.checked(path, &args, Some(&message_bytes(message)))?)?;
    let raw = raw_commit(git, path, &id)?;
    if !CommitObject::parse(&raw).is_some_and(|c| c.matches(tree, parents, message)) {
        return Err(X::invalid(
            "commit differs from requested tree, parents or message",
        ));
    }
    Ok(id)
}

/// Checking the content before inspecting the checkout also prevents any
/// insertion of unverified bytes. Restoration consumes this proof.
pub struct VerifiedCommit<'a> {
    id: &'a str,
    raw: &'a [u8],
}

pub fn verify_record<'a, X: Executor>(
    git: &X,
    path: &Path,
    id: &'a str,
    raw: &'a [u8],
) -> Result<VerifiedCommit<'a>, X::Error> {
    let calculated =
        oid::<X>(&git.checked(path, &["hash-object", "-t", "commit", "--stdin"], Some(raw))?)?;
    if calculated != id {
        return Err(X::invalid(
            "recorded commit bytes do not match their identity",
        ));
    }
    Ok(VerifiedCommit { id, raw })
}

/// Recreate a missing object from its exact bytes. Never invoke hooks or a signer.
pub fn restore_record<X: Executor>(
    git: &X,
    path: &Path,
    proof: VerifiedCommit<'_>,
) -> Result<(), X::Error> {
    let VerifiedCommit { id, raw } = proof;
    let bytes = git.checked(
        path,
        &["cat-file", "--batch-check"],
        Some(format!("{id}\n").as_bytes()),
    )?;
    let query = std::str::from_utf8(&bytes).unwrap_or_default().trim();
    if query == format!("{id} missing") {
        let written = oid::<X>(&git.checked(
            path,
            &["hash-object", "-t", "commit", "-w", "--stdin"],
            Some(raw),
        )?)?;
        if written != id {
            return Err(X::invalid("written commit differs from recorded identity"));
        }
    } else if !query.starts_with(&format!("{id} commit ")) {
        return Err(X::invalid("recorded object is not a commit"));
    }
    Ok(())
}
