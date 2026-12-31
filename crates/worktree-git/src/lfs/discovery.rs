//! Resolve LFS configuration without granting access to any endpoint.
use crate::{Error, plumbing::Executor, refs, remote};
use std::{
    path::{Path, PathBuf},
    process::Output,
};

pub fn client_store<X: Executor>(
    git: &X,
    source: &Path,
    unavailable: impl FnOnce(&'static str) -> X::Error,
) -> Result<PathBuf, X::Error> {
    let bytes = git.checked(source, &["lfs", "env"], None)?;
    std::str::from_utf8(&bytes).map_err(|_| X::invalid("Git returned unreadable text"))?;
    super::filters::media_store(&bytes).map_err(unavailable)
}

pub fn configured_store<E>(
    common: &Path,
    execute: impl FnOnce(&[&str]) -> Result<Output, E>,
    failed: impl FnOnce(Output) -> E,
) -> Result<PathBuf, Error<E>> {
    Ok(common.join(
        refs::config_value("lfs.storage", execute, failed)?
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "lfs".into()),
    ))
}

/// Treat these as secrets until the caller applies its endpoint policy.
/// A Git URL still needs LFS path derivation. An explicit LFS URL does not.
pub enum Endpoint {
    Git(String),
    Lfs(String),
}

pub struct Destination {
    pub name: String,
    pub download: Option<Endpoint>,
    pub upload: Option<Endpoint>,
}

pub fn destinations<X: Executor>(
    git: &X,
    path: &Path,
) -> Result<Vec<Destination>, Error<X::Error>> {
    let mut names = remote::names(|args| git.checked(path, args, None))?;
    names.sort_by_key(|s| s != "origin");
    let setting = |key: &str| -> Result<Option<String>, Error<X::Error>> {
        if let Some(value) = refs::config_value(
            key,
            |args| git.execute(path, args, None, None),
            |out| X::failed("config", out),
        )? {
            return Ok(Some(value));
        }
        // Restrict project-file fallback to endpoint keys. Never read includes or helpers.
        if !std::fs::symlink_metadata(path.join(".lfsconfig")).is_ok_and(|m| m.is_file()) {
            return Ok(None);
        }
        let out = git
            .execute(
                path,
                &[
                    "config",
                    "--no-includes",
                    "--file",
                    ".lfsconfig",
                    "--null",
                    "--get",
                    key,
                ],
                None,
                None,
            )
            .map_err(Error::Command)?;
        Ok(out.status.success().then(|| {
            String::from_utf8_lossy(&out.stdout)
                .trim_end_matches('\0')
                .to_owned()
        }))
    };
    let common = setting("lfs.url")?;
    let push = setting("lfs.pushurl")?;
    if names.is_empty() && (common.is_some() || push.is_some()) {
        names.push("origin".into());
    }
    names
        .into_iter()
        .map(|name| {
            let url = common
                .clone()
                .or(setting(&format!("remote.{name}.lfsurl"))?);
            let publish = push
                .clone()
                .or(common.clone())
                .or(setting(&format!("remote.{name}.lfspushurl"))?)
                .or(url.clone());
            let resolve =
                |explicit: Option<String>, upload| -> Result<Option<Endpoint>, Error<X::Error>> {
                    if let Some(url) = explicit {
                        return Ok(Some(Endpoint::Lfs(url)));
                    }
                    let urls =
                        remote::urls(&name, upload, false, |args| -> Result<Vec<u8>, X::Error> {
                            let out = git.execute(path, args, None, None)?;
                            Ok(if out.status.success() {
                                out.stdout
                            } else {
                                Vec::new()
                            })
                        })?;
                    Ok(urls.into_iter().next().map(Endpoint::Git))
                };
            Ok(Destination {
                download: resolve(url, false)?,
                upload: resolve(publish, true)?,
                name,
            })
        })
        .collect()
}

pub fn batch_path(repository: &str) -> String {
    let path = repository.trim_end_matches('/');
    if path.ends_with(".git") {
        format!("{path}/info/lfs")
    } else {
        format!("{path}.git/info/lfs")
    }
}
