#![cfg(test)]
use super::*;
use crate::application_http::test_support::{Response as Fixture, Server};
use std::sync::{Mutex, atomic::AtomicUsize};

fn files() -> (tempfile::TempDir, Pointer) {
    let temp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let ptr = copy_digest(&b"hello"[..], std::io::sink()).unwrap();
    (temp, ptr)
}

fn batch(ptr: &Pointer, actions: Value) -> Fixture {
    Fixture::body(
        json!({"transfer":"basic","objects":[{"oid":ptr.oid,"size":ptr.size,"actions":actions}]})
            .to_string(),
    )
}

fn setup() -> (
    Server,
    Arc<Mutex<String>>,
    Arc<AtomicUsize>,
    tempfile::TempDir,
    Pointer,
) {
    let (temp, ptr) = files();
    let origin = Arc::new(Mutex::new(String::new()));
    let address = origin.clone();
    let mode = Arc::new(AtomicUsize::new(0));
    let state = mode.clone();
    let selected = ptr.clone();
    let server = Server::serve(true, true, move |path, body| {
        let origin = address.lock().unwrap().clone();
        let mode = state.load(Ordering::Acquire);
        if path == "/file" {
            if matches!(mode, 6 | 15) {
                assert_eq!(body, b"hello");
            }
            return match mode {
                1 => Fixture::body(b"wrong".to_vec()),
                2 => Fixture::redirect(format!("{origin}/unapproved")),
                3 => Fixture::body("hello").delayed(Duration::from_millis(450)),
                4 => Fixture::body("far too large").chunked(),
                _ => Fixture::body("hello"),
            };
        }
        if path == "/verify" {
            let value: Value = serde_json::from_slice(body).unwrap();
            assert_eq!(value["oid"], selected.oid);
            assert_eq!(value["size"], selected.size);
            if mode == 15 {
                return Fixture::status(403);
            }
            return Fixture::body("");
        }
        assert_eq!(path, "/repo.git/info/lfs/objects/batch");
        match mode{
            5=>batch(&selected,json!({"download":{"href":"https://other.invalid/file?token=private"}})),
            6|15=>batch(&selected,json!({"upload":{"href":format!("{origin}/file")},"verify":{"href":format!("{origin}/verify")}})),
            7=>batch(&selected,Value::Null),
            8=>Fixture::body(json!({"objects":[{"oid":selected.oid,"size":selected.size,"error":{"code":403,"message":"private"}}]}).to_string()),
            9=>Fixture::body(json!({"objects":[{"oid":"bad","size":selected.size}]}).to_string()),
            10=>batch(&selected,json!({"upload":{"href":format!("{origin}/file")},"verify":{"href":"https://other.invalid/verify"}})),
            11=>Fixture::redirect(format!("{origin}/unapproved")),
            12=>Fixture::status(401),
            13=>Fixture::status(429),
            14=>Fixture::status(404),
            _=>batch(&selected,json!({"download":{"href":format!("{origin}/file")}}))
        }
    });
    *origin.lock().unwrap() = server.url("");
    (server, origin, mode, temp, ptr)
}

#[tokio::test]
async fn tls_roundtrip_rechecks_remote_presence_before_repeating_upload() {
    let (server, _, mode, root, ptr) = setup();
    let client = client(server.builder()).unwrap();
    let base = batch_origin(&Url::parse(&server.url("/repo")).unwrap()).unwrap();
    let headers = HeaderMap::new();
    assert!(
        exchange(&client, &base, &headers, &ptr, root.path(), false)
            .await
            .unwrap()
    );
    ptr.verified(root.path()).unwrap();
    mode.store(6, Ordering::Release);
    assert!(
        exchange(&client, &base, &headers, &ptr, root.path(), true)
            .await
            .unwrap()
    );
    mode.store(7, Ordering::Release);
    assert!(
        exchange(&client, &base, &headers, &ptr, root.path(), true)
            .await
            .unwrap()
    );
    assert_eq!(
        server.requests().iter().filter(|p| *p == "/file").count(),
        2
    );
    assert_eq!(
        server.requests().iter().filter(|p| *p == "/verify").count(),
        1
    );
}

#[tokio::test]
async fn expired_access_requires_a_new_batch_and_failed_verification_does_not_repeat_put() {
    let (server, _, mode, root, ptr) = setup();
    let client = client(server.builder()).unwrap();
    let base = batch_origin(&Url::parse(&server.url("/repo")).unwrap()).unwrap();
    let mut headers = HeaderMap::new();
    mode.store(12, Ordering::Release);
    assert!(
        !exchange(&client, &base, &headers, &ptr, root.path(), false)
            .await
            .unwrap()
    );
    assert!(ptr.verified(root.path()).is_err());
    headers.insert(
        AUTHORIZATION,
        auth::basic(b"username=fixture\npassword=renewed\n").unwrap(),
    );
    mode.store(0, Ordering::Release);
    assert!(
        exchange(&client, &base, &headers, &ptr, root.path(), false)
            .await
            .unwrap()
    );
    mode.store(15, Ordering::Release);
    assert!(
        exchange(&client, &base, &headers, &ptr, root.path(), true)
            .await
            .is_err()
    );
    ptr.verified(root.path()).unwrap();
    let sent = server.requests().len();
    mode.store(7, Ordering::Release);
    assert!(
        exchange(&client, &base, &headers, &ptr, root.path(), true)
            .await
            .unwrap()
    );
    assert_eq!(
        &server.requests()[sent..],
        &["/repo.git/info/lfs/objects/batch"]
    );
}

#[tokio::test]
async fn refuses_unapproved_redirects_changed_objects_and_invalid_downloads() {
    let (server, _, mode, _root, ptr) = setup();
    let client = client(server.builder()).unwrap();
    let base = batch_origin(&Url::parse(&server.url("/repo")).unwrap()).unwrap();
    for id in [1, 2, 4, 5, 8, 9, 10, 11, 13, 14] {
        mode.store(id, Ordering::Release);
        let (tmp, _) = files();
        let count = server.requests().len();
        let error = exchange(
            &client,
            &base,
            &HeaderMap::new(),
            &ptr,
            tmp.path(),
            id == 10,
        )
        .await
        .unwrap_err();
        assert!(!format!("{error:?}").contains("private"));
        assert!(ptr.verified(tmp.path()).is_err());
        assert_eq!(
            server.requests().len() - count,
            if id <= 4 { 2 } else { 1 },
            "mode {id}"
        );
    }
    mode.store(12, Ordering::Release);
    let (tmp, _) = files();
    assert!(
        !exchange(&client, &base, &HeaderMap::new(), &ptr, tmp.path(), false)
            .await
            .unwrap()
    );
    assert!(server.requests().iter().all(|p| p != "/unapproved"));
}

#[tokio::test]
async fn cancellation_and_deadline_do_not_publish_partial_bytes() {
    let (server, _, mode, root, ptr) = setup();
    let client = client(server.builder()).unwrap();
    let base = batch_origin(&Url::parse(&server.url("/repo")).unwrap()).unwrap();
    mode.store(3, Ordering::Release);
    let stop = AtomicBool::new(false);
    let check: CheckRequest = Arc::new(|| Ok(()));
    let headers = HeaderMap::new();
    let task = controlled(
        exchange(&client, &base, &headers, &ptr, root.path(), false),
        &stop,
        Instant::now() + Duration::from_secs(4),
        &check,
    );
    let (result, _) = tokio::join!(task, async {
        tokio::time::sleep(Duration::from_millis(90)).await;
        stop.store(true, Ordering::Release);
    });
    assert!(result.is_err());
    assert!(ptr.verified(root.path()).is_err());
    stop.store(false, Ordering::Release);
    assert!(matches!(
        controlled(
            exchange(&client, &base, &headers, &ptr, root.path(), false),
            &stop,
            Instant::now(),
            &check
        )
        .await,
        Err(GitMaterialError::TimedOut(_))
    ));
}

#[test]
fn discovery_cannot_delegate_to_a_different_authority_or_set_host_header() {
    let origin = Url::parse("https://example.invalid/repo").unwrap();
    for href in [
        "https://example.invalid:8443/action",
        "https://unapproved.invalid/action",
        "http://example.invalid/action",
        "https://user@example.invalid/action",
    ] {
        assert!(destination(&origin, &json!({"href":href}), Action::Discovery).is_err());
    }
    assert!(
        destination(
            &origin,
            &json!({"href":"https://example.invalid/action","header":{"Host":"other.invalid"}}),
            Action::Discovery
        )
        .is_err()
    );
}

#[test]
fn github_actions_require_an_exact_origin_and_service_for_each_operation() {
    let repo = Url::parse("https://github.com/org/repo.git/info/lfs").unwrap();
    let get = "https://github-cloud.githubusercontent.com/blob?sig=fixture";
    let put = "https://github-cloud.s3.amazonaws.com/blob?sig=fixture";
    let verify = "https://lfs.github.com/verify";
    for (href, kind) in [
        (get, Action::Download),
        (put, Action::Upload),
        (verify, Action::Verify),
    ] {
        let data = json!({"href":href});
        let (_, headers) = destination(&repo, &data, kind).unwrap();
        assert!(headers.is_empty());
        for wrong in [
            Action::Discovery,
            Action::Download,
            Action::Upload,
            Action::Verify,
        ] {
            if wrong != kind {
                assert!(destination(&repo, &data, wrong).is_err());
            }
        }
        for origin in [
            "https://other.invalid",
            "https://github.com:8443",
            "https://github.com.example.invalid",
        ] {
            assert!(destination(&Url::parse(origin).unwrap(), &data, kind).is_err());
        }
    }
    for bad in [
        "https://github-cloud.githubusercontent.com/blob",
        "https://github-cloud.githubusercontent.com:444/blob?sig=x",
        "https://github-cloud.githubusercontent.com.example.invalid/blob?sig=x",
        "http://github-cloud.githubusercontent.com/blob?sig=x",
    ] {
        assert!(destination(&repo, &json!({"href":bad}), Action::Download).is_err());
    }
    assert!(
        destination(
            &repo,
            &json!({"href":get,"header":{"Authorization":"untrusted"}}),
            Action::Download
        )
        .is_err()
    );
}

#[tokio::test]
#[ignore = "Requires an approved private GitHub LFS test repository and an authenticated GitHub CLI. Read-only."]
async fn github_download_fixture() {
    // gh supplies the batch credentials for this opt-in test only. Use a
    // fixed public synthetic fixture digest. Never PUT, push refs or log URLs.
    let repo = std::env::var("SDABLE_LFS_TEST_GITHUB_REPO").unwrap();
    assert_eq!(repo.split('/').count(), 2);
    assert!(repo.split('/').all(|name| {
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    }));
    let base =
        batch_origin(&Url::parse(&format!("https://github.com/{repo}.git")).unwrap()).unwrap();
    let ptr = Pointer {
        oid: "a0de969ebf719436c877b171aa31c35724597bdf9eeef51bc695d1e6bcd0c0b2".into(),
        size: 166,
    };
    let (temp, _) = files();
    let client = client(Client::builder().timeout(Duration::from_secs(30))).unwrap();
    let mut headers = HeaderMap::new();
    let result = exchange(&client, &base, &headers, &ptr, temp.path(), false)
        .await
        .unwrap();
    if !result {
        use std::io::Write;
        use std::process::Stdio;
        let mut cmd = Command::new("/opt/homebrew/bin/gh");
        cmd.args(["auth", "git-credential", "get"])
            .current_dir("/")
            .env("GH_PROMPT_DISABLED", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"protocol=https\nhost=github.com\n\n")
            .unwrap();
        let reply = child.wait_with_output().unwrap();
        assert!(reply.status.success());
        headers.insert(AUTHORIZATION, auth::basic(&reply.stdout).unwrap());
        assert!(
            exchange(&client, &base, &headers, &ptr, temp.path(), false)
                .await
                .unwrap()
        );
    }
    ptr.verified(temp.path()).unwrap();
}
