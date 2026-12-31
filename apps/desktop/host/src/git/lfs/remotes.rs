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
        let store = self.lfs_store(source)?;
        let mut remotes = Vec::new();
        for remote in discovery::destinations(self, source)? {
            let resolve = |endpoint: Option<discovery::Endpoint>| -> Result<Option<String>,GitMaterialError> {
                let url = match endpoint {
                    Some(discovery::Endpoint::Lfs(explicit))=>return Ok(super::transfer::endpoint(&explicit)),
                    Some(discovery::Endpoint::Git(url))=>url,
                    None=>return Ok(None),
                };
                let Some(url) = super::transfer::endpoint(&url) else {return Ok(None)};
                if url.starts_with("https://") {
                    let remote = tauri::Url::parse(&url).map_err(|_| unavailable("Invalid Git endpoint"))?;
                    return Ok(Some(super::network::batch_origin(&remote)?.to_string()));
                }
                Ok(Some(url))
            };
            let download = resolve(remote.download)?;
            let upload = resolve(remote.upload)?;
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
                name: remote.name,
                download,
                upload,
                uploads,
            });
        }
        Ok(remotes)
    }
}
