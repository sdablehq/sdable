use super::*;
use std::collections::BTreeMap;

#[derive(Serialize, Debug, PartialEq, Eq)]
pub(crate) struct Remote {
    pub name: String,
    pub download: Option<String>,
    pub upload: Option<String>,
    pub uploads: BTreeMap<String, String>,
}

impl Operation {
    pub(super) fn remotes(
        &self,
        source: &Path,
        files: &[Resource],
    ) -> Result<Vec<Remote>, GitMaterialError> {
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let list = self.run_git(source, &["remote"])?;
        let mut names: Vec<_> = git_text(&list.stdout)?.lines().collect();
        names.sort_by_key(|name| *name != "origin");
        let store = self.lfs_store(source)?;
        let setting = |key: &str| -> Result<Option<String>, GitMaterialError> {
            if let Some(value) = self.config_value(source, key)? {
                return Ok(Some(value));
            }
            // Only LFS endpoint keys from the project file, never includes or helpers.
            if !fs::symlink_metadata(source.join(".lfsconfig")).is_ok_and(|m| m.is_file()) {
                return Ok(None);
            }
            let r = self.git_output(
                source,
                &[
                    "config",
                    "--no-includes",
                    "--file",
                    ".lfsconfig",
                    "--null",
                    "--get",
                    key,
                ],
            )?;
            Ok(r.status.success().then(|| {
                String::from_utf8_lossy(&r.stdout)
                    .trim_end_matches('\0')
                    .to_owned()
            }))
        };
        let common = setting("lfs.url")?;
        let push = setting("lfs.pushurl")?;
        if names.is_empty() && (common.is_some() || push.is_some()) {
            names.push("origin");
        }
        let mut remotes = Vec::new();
        for name in names {
            let url = common
                .clone()
                .or(setting(&format!("remote.{name}.lfsurl"))?);
            let publish = push
                .clone()
                .or(common.clone())
                .or(setting(&format!("remote.{name}.lfspushurl"))?)
                .or(url.clone());
            let resolve = |explicit: Option<String>,
                           upload: bool|
             -> Result<Option<String>, GitMaterialError> {
                if let Some(url) = explicit {
                    return Ok(super::transfer::endpoint(&url));
                }
                let mut args = vec!["remote", "get-url"];
                if upload {
                    args.push("--push");
                }
                args.extend(["--", name]);
                let r = self.git_output(source, &args)?;
                if !r.status.success() {
                    return Ok(None);
                }
                let Some(url) = super::transfer::endpoint(git_text(&r.stdout)?.trim()) else {
                    return Ok(None);
                };
                if url.starts_with("https://") {
                    let remote =
                        tauri::Url::parse(&url).map_err(|_| unavailable("Invalid Git endpoint"))?;
                    return Ok(Some(super::network::batch_origin(&remote)?.to_string()));
                }
                Ok(Some(url))
            };
            let download = resolve(url, false)?;
            let upload = resolve(publish, true)?;
            if download.is_none() && upload.is_none() {
                continue;
            }
            let mut uploads = BTreeMap::new();
            if let Some(remote) = &upload {
                for item in files {
                    if let Some(state) = super::receipts::last(&store, remote, &item.pointer()) {
                        uploads.insert(item.oid.clone(), state.to_owned());
                    }
                }
            }
            remotes.push(Remote {
                name: name.to_owned(),
                download,
                upload,
                uploads,
            });
        }
        Ok(remotes)
    }
}
