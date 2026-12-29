use super::*;
use reqwest::{
    Client, RequestBuilder, Response, Url,
    header::{ACCEPT, AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, HeaderMap, HeaderValue},
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::io::AsyncWriteExt;

const MEDIA: &str = "application/vnd.git-lfs+json";
const MAX_REPLY: usize = 1024 * 1024;

type ResultOf<T> = Result<T, GitMaterialError>;

fn failure(message: &str) -> GitMaterialError {
    GitMaterialError::CommandFailed(message.to_owned())
}
fn invalid_reply() -> GitMaterialError {
    failure("The file server did not confirm the selected object. Check the source and retry.")
}
fn denied() -> GitMaterialError {
    failure("Access denied. Verify access to this repository or select a local copy.")
}
fn network() -> GitMaterialError {
    failure("File transfer interrupted. Check the connection and retry.")
}
fn status(code: u16) -> GitMaterialError {
    match code {
        301..=399 => unavailable(
            "The file server redirected the request. Confirm the repository address or use a local copy.",
        ),
        401 | 403 => denied(),
        404 | 410 => failure("File unavailable on this remote. Select a matching local copy."),
        429 | 509 => {
            failure("The remote transfer limit was reached. Retry later or use a local copy.")
        }
        _ => network(),
    }
}

fn checked(response: Response) -> ResultOf<Response> {
    if !response.status().is_success() {
        return Err(status(response.status().as_u16()));
    }
    Ok(response)
}

async fn reply(response: Response) -> ResultOf<Value> {
    let mut response = checked(response)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| network())? {
        if bytes.len().saturating_add(chunk.len()) > MAX_REPLY {
            return Err(invalid_reply());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| invalid_reply())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Discovery,
    Download,
    Upload,
    Verify,
}

// GitHub.com issues short-lived URLs for separate services. This does not
// authorize arbitrary S3 buckets, redirects, GitHub Enterprise or other ports.
fn github_service(origin: &Url, url: &Url, kind: Action) -> bool {
    if origin.scheme() != "https"
        || origin.host_str() != Some("github.com")
        || origin.port().is_some()
        || url.port().is_some()
    {
        return false;
    }
    let signed = url.query().is_some_and(|q| !q.is_empty());
    match kind {
        Action::Download => signed && url.host_str() == Some("github-cloud.githubusercontent.com"),
        Action::Upload => signed && url.host_str() == Some("github-cloud.s3.amazonaws.com"),
        Action::Verify => url.host_str() == Some("lfs.github.com"),
        Action::Discovery => false,
    }
}

// Treat action URLs, SSH discovery and redirects as separate trust boundaries.
// Never replay repository credentials, cookies or arbitrary server-supplied
// headers at a storage address. A signed query never enters a diagnostic.
fn destination(origin: &Url, action: &Value, kind: Action) -> ResultOf<(Url, HeaderMap)> {
    let url = Url::parse(action["href"].as_str().ok_or_else(invalid_reply)?)
        .map_err(|_| invalid_reply())?;
    if url.scheme() != "https"
        || (url.origin() != origin.origin() && !github_service(origin, &url, kind))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(unavailable(
            "The storage address is outside the approved remote. Choose a verified local copy or check repository settings.",
        ));
    }
    let mut headers = HeaderMap::new();
    if let Some(values) = action.get("header").filter(|v| !v.is_null()) {
        for (k, v) in values.as_object().ok_or_else(invalid_reply)? {
            let key = reqwest::header::HeaderName::from_bytes(k.as_bytes())
                .map_err(|_| invalid_reply())?;
            if !matches!(
                key.as_str(),
                "authorization" | "content-type" | "accept" | "content-md5"
            ) && !key.as_str().starts_with("x-")
            {
                return Err(invalid_reply());
            }
            if url.origin() != origin.origin() && kind != Action::Verify && key == AUTHORIZATION {
                return Err(invalid_reply());
            }
            let mut value = HeaderValue::from_str(v.as_str().ok_or_else(invalid_reply)?)
                .map_err(|_| invalid_reply())?;
            value.set_sensitive(true);
            headers.insert(key, value);
        }
    }
    Ok((url, headers))
}

pub(super) fn batch_origin(remote: &Url) -> ResultOf<Url> {
    let mut origin = remote.clone();
    if origin.scheme() == "ssh" {
        origin = Url::parse(&format!(
            "https://{}{}",
            remote.host().ok_or_else(denied)?,
            remote.path()
        ))
        .map_err(|_| denied())?;
    }
    if origin.scheme() != "https" {
        return Err(denied());
    }
    let path = origin.path().trim_end_matches('/');
    let suffix = if path.ends_with(".git") {
        "/info/lfs"
    } else {
        ".git/info/lfs"
    };
    origin.set_path(&format!("{path}{suffix}"));
    Ok(origin)
}

fn batch_request(
    client: &Client,
    base: &Url,
    headers: &HeaderMap,
    ptr: &Pointer,
    upload: bool,
) -> RequestBuilder {
    let mut url = base.clone();
    url.set_path(&format!(
        "{}/objects/batch",
        base.path().trim_end_matches('/')
    ));
    let data = json!({"operation":if upload{"upload"}else{"download"},"transfers":["basic"],"objects":[ptr],"hash_algo":"sha256"});
    client
        .post(url)
        .headers(headers.clone())
        .header(ACCEPT, MEDIA)
        .header(CONTENT_TYPE, MEDIA)
        .body(data.to_string())
}

#[cfg(test)]
async fn exchange(
    client: &Client,
    base: &Url,
    headers: &HeaderMap,
    ptr: &Pointer,
    stage: &Path,
    upload: bool,
) -> ResultOf<bool> {
    transfer(
        client,
        base,
        headers,
        ptr,
        stage,
        upload,
        Progress::default(),
    )
    .await
}

async fn transfer(
    client: &Client,
    base: &Url,
    headers: &HeaderMap,
    ptr: &Pointer,
    stage: &Path,
    upload: bool,
    progress: Progress,
) -> ResultOf<bool> {
    let response = batch_request(client, base, headers, ptr, upload)
        .send()
        .await
        .map_err(|_| network())?;
    if response.status().as_u16() == 401 {
        return Ok(false);
    }
    let data = reply(response).await?;
    if data.get("transfer").is_some_and(|v| v != "basic")
        || data.get("hash_algo").is_some_and(|v| v != "sha256")
    {
        return Err(invalid_reply());
    }
    let [item] = data["objects"]
        .as_array()
        .ok_or_else(invalid_reply)?
        .as_slice()
    else {
        return Err(invalid_reply());
    };
    if item["oid"] != ptr.oid || item["size"] != ptr.size {
        return Err(invalid_reply());
    }
    if let Some(error) = item.get("error") {
        return Err(status(
            error["code"]
                .as_u64()
                .and_then(|c| u16::try_from(c).ok())
                .unwrap_or(500),
        ));
    }
    let actions = &item["actions"];
    // An upload batch response for this exact object with no actions is the
    // server's presence confirmation. This makes lost-reply retries idempotent.
    if upload && (actions.is_null() || actions.as_object().is_some_and(|a| a.is_empty())) {
        return Ok(true);
    }
    let (url, auth) = destination(
        base,
        &actions[if upload { "upload" } else { "download" }],
        if upload {
            Action::Upload
        } else {
            Action::Download
        },
    )?;
    if upload {
        let verify = actions
            .get("verify")
            .map(|v| destination(base, v, Action::Verify))
            .transpose()?;
        let file = ptr.verified(stage).map_err(cleanup_read_failure)?;
        let body = futures_util::stream::try_unfold(
            (tokio::fs::File::from_std(file), 0u64, progress),
            |(mut file, sent, progress)| async move {
                use tokio::io::AsyncReadExt;
                let mut buf = vec![0u8; 64 * 1024];
                let read = file.read(&mut buf).await?;
                if read == 0 {
                    return Ok::<_, std::io::Error>(None);
                }
                buf.truncate(read);
                let sent = sent + read as u64;
                progress.report(sent);
                Ok(Some((buf, (file, sent, progress))))
            },
        );
        let req = client
            .put(url)
            .headers(auth)
            .header(CONTENT_LENGTH, ptr.size)
            .body(reqwest::Body::wrap_stream(body));
        checked(req.send().await.map_err(|_| network())?)?;
        if let Some((url, auth)) = verify {
            let data = serde_json::to_vec(ptr).map_err(|_| invalid_reply())?;
            checked(
                client
                    .post(url)
                    .headers(auth)
                    .header(CONTENT_TYPE, MEDIA)
                    .body(data)
                    .send()
                    .await
                    .map_err(|_| network())?,
            )?;
        }
    } else {
        let mut response = checked(
            client
                .get(url)
                .headers(auth)
                .send()
                .await
                .map_err(|_| network())?,
        )?;
        if response
            .content_length()
            .is_some_and(|size| size != ptr.size)
        {
            return Err(invalid_reply());
        }
        let path = ptr.object(stage, true).map_err(cleanup_read_failure)?;
        let mut output = tokio::fs::File::create_new(&path)
            .await
            .map_err(cleanup_read_failure)?;
        let mut remaining = ptr.size;
        let mut hash = Sha256::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| network())? {
            remaining = remaining
                .checked_sub(chunk.len() as u64)
                .ok_or_else(invalid_reply)?;
            hash.update(&chunk);
            progress.report(ptr.size - remaining);
            output
                .write_all(&chunk)
                .await
                .map_err(cleanup_read_failure)?;
        }
        output.flush().await.map_err(cleanup_read_failure)?;
        if remaining != 0 || format!("{:x}", hash.finalize()) != ptr.oid {
            return Err(invalid_reply());
        }
    }
    Ok(true)
}

fn client(builder: reqwest::ClientBuilder) -> ResultOf<Client> {
    crate::application_http::client_with_redirects(builder, |_| false)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| network())
}

async fn controlled<T>(
    work: impl std::future::Future<Output = ResultOf<T>>,
    stop: &AtomicBool,
    deadline: Instant,
    check: &CheckRequest,
) -> ResultOf<T> {
    tokio::pin!(work);
    loop {
        (check)().map_err(execution::owner_failure)?;
        if stop.load(Ordering::Acquire) {
            return Err(failure("Transfer cancelled"));
        }
        if Instant::now() >= deadline {
            return Err(GitMaterialError::TimedOut("file transfer"));
        }
        tokio::select! {result=&mut work=>return result,_=tokio::time::sleep(Duration::from_millis(40))=>{}}
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Git blocking worker drives the existing Host HTTP client with the same deadline and cancellation owner."
)]
pub(super) fn run(
    op: &Operation,
    source: &Path,
    remote: &str,
    ptr: &Pointer,
    stage: &Path,
    upload: bool,
    stop: Arc<AtomicBool>,
    progress: Progress,
) -> ResultOf<()> {
    let remote = Url::parse(remote).map_err(|_| denied())?;
    let mut base = if remote.scheme() == "https" {
        remote.clone()
    } else {
        batch_origin(&remote)?
    };
    let mut headers = HeaderMap::new();
    if remote.scheme() == "ssh" {
        let action = auth::ssh(op, &remote, upload, stop.clone())?;
        (base, headers) = destination(&base, &action, Action::Discovery)?;
        if base.query().is_some() {
            return Err(denied());
        }
    }
    let runtime = tauri::async_runtime::handle();
    let client = client(Client::builder())?;
    let attempt = |headers: &HeaderMap| {
        runtime.inner().block_on(controlled(
            transfer(
                &client,
                &base,
                headers,
                ptr,
                stage,
                upload,
                progress.clone(),
            ),
            &stop,
            op.deadline,
            &op.check,
        ))
    };
    if attempt(&headers)? {
        return Ok(());
    }
    if remote.scheme() == "https" {
        headers.insert(
            AUTHORIZATION,
            auth::https(op, source, &remote, stop.clone())?,
        );
        if attempt(&headers)? {
            return Ok(());
        }
    }
    Err(denied())
}

mod auth;
#[cfg(test)]
mod tests;
