#![cfg(any(test, feature = "native-acceptance-test-support"))]
use super::*;
use crate::application_configuration::ConnectorConfiguration;
use crate::application_http::test_support::{Response, Server};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::sync::{Arc, Mutex};

pub(super) fn fixture_definition(adapter: &str) -> Option<ConnectorDefinition> {
    let package = npm_directory::managed_package(adapter)?;
    Some(ConnectorDefinition {
        adapter: adapter.into(),
        package: package.into(),
        version: "1.12.0-sdable.1".into(),
        entry: Some(format!("node_modules/{package}/dist/index.js")),
        upstream_version: None,
        verified_against: None,
    })
}

#[derive(Default)]
struct State {
    base: String,
    catalog_revision: u32,
    catalog_tag: Option<String>,
    packages: std::collections::BTreeMap<String, Vec<serde_json::Value>>,
    archives: std::collections::BTreeMap<String, Vec<u8>>,
    redirect_metadata: Option<String>,
    redirect_archive: Option<String>,
}

pub(crate) struct Registry {
    server: Server,
    state: Arc<Mutex<State>>,
    pub(super) node: PathBuf,
    pub(super) npm: PathBuf,
    pub(crate) configuration: ConnectorConfiguration,
}
impl Registry {
    #[cfg(test)]
    pub(super) async fn new() -> Self {
        let node = crate::agents::resolve_from_login_shell("node")
            .await
            .unwrap()
            .expect("selected test Node");
        Self::with_node(node)
    }

    pub(crate) fn with_node(node: PathBuf) -> Self {
        let state = Arc::new(Mutex::new(State {
            catalog_tag: Some("test".into()),
            ..State::default()
        }));
        let response_state = state.clone();
        let server = Server::new(false, move |path| {
            let state = response_state.lock().unwrap();
            if path.ends_with(".tgz") {
                return match &state.redirect_archive {
                    Some(url) => Response::redirect(url.clone()),
                    None => {
                        Response::body(state.archives.get(path).expect("fixture archive").clone())
                    }
                };
            }
            if let Some(url) = &state.redirect_metadata {
                return Response::redirect(url.clone());
            }
            let name = percent_decode(path.strip_prefix("/npm/").unwrap_or(path));
            let versions = state.packages.get(&name).expect("fixture package metadata");
            let all: serde_json::Map<String, serde_json::Value> = versions
                .iter()
                .map(|item| (item["version"].as_str().unwrap().to_owned(), item.clone()))
                .collect();
            let latest = versions.last().unwrap()["version"].clone();
            let mut tags = serde_json::Map::new();
            tags.insert("latest".into(), latest.clone());
            if name == "@sdable/connector-catalog" {
                if let Some(tag) = &state.catalog_tag {
                    tags.insert(tag.clone(), latest);
                }
            } else {
                tags.insert("test".into(), latest);
            }
            Response::body(
                serde_json::to_vec(
                    &serde_json::json!({"name":name,"dist-tags":tags,"versions":all}),
                )
                .unwrap(),
            )
        });
        state.lock().unwrap().base = server.url("/npm/");
        let npm = node.parent().unwrap().join("npm");
        assert!(npm.is_file(), "selected Node must ship npm");
        let configuration = ConnectorConfiguration {
            catalog_package: "@sdable/connector-catalog".into(),
            catalog_tag: "test".into(),
            check_interval_seconds: 21600,
            npm_registry: server.url("/npm/"),
        };
        let fixture = Self {
            server,
            state,
            node,
            npm,
            configuration,
        };
        for adapter in ["codex", "claude"] {
            let definition = fixture_definition(adapter).unwrap();
            fixture.publish(adapter, &definition.version, None);
        }
        fixture.publish_catalog();
        fixture
    }
    pub(super) fn publish(
        &self,
        adapter: &str,
        version: &str,
        package_json: Option<&str>,
    ) -> String {
        self.publish_entry(
            adapter,
            version,
            package_json,
            b"console.log('verified connector fixture');",
        )
    }

    pub(crate) fn publish_entry(
        &self,
        adapter: &str,
        version: &str,
        package_json: Option<&str>,
        script: &[u8],
    ) -> String {
        let definition = fixture_definition(adapter).unwrap();
        let manifest = package_json.map(str::to_owned).unwrap_or_else(|| {
            serde_json::json!({"name":definition.package,"version":version}).to_string()
        });
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut archive = tar::Builder::new(encoder);
        for (path, bytes) in [
            ("package/package.json", manifest.as_bytes()),
            ("package/dist/index.js", script),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            archive.append_data(&mut header, path, bytes).unwrap();
        }
        let bytes = archive.into_inner().unwrap().finish().unwrap();
        let integrity = format!("sha512-{}", STANDARD.encode(sha2::Sha512::digest(&bytes)));
        let path = format!("/npm/{adapter}-{version}.tgz");
        let mut state = self.state.lock().unwrap();
        let tarball = format!("{}{adapter}-{version}.tgz", state.base);
        let mut metadata: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        metadata["dist"] = serde_json::json!({"tarball": tarball, "integrity": integrity});
        let versions = state.packages.entry(definition.package).or_default();
        versions.retain(|item| item["version"] != version);
        versions.push(metadata);
        state.archives.insert(path, bytes);
        integrity
    }
    pub(super) fn metadata(
        &self,
        adapter: &str,
        version: &str,
        change: impl FnOnce(&mut serde_json::Value),
    ) {
        let definition = fixture_definition(adapter).unwrap();
        let mut state = self.state.lock().unwrap();
        change(
            state
                .packages
                .get_mut(&definition.package)
                .unwrap()
                .iter_mut()
                .find(|item| item["version"] == version)
                .unwrap(),
        );
    }
    pub(super) fn redirect_metadata(&self, target: Option<String>) {
        self.state.lock().unwrap().redirect_metadata = target;
    }
    pub(super) fn redirect_archive(&self, target: Option<String>) {
        self.state.lock().unwrap().redirect_archive = target;
    }
    pub(super) fn set_catalog_tag(&self, tag: Option<&str>) {
        self.state.lock().unwrap().catalog_tag = tag.map(str::to_owned);
    }
    pub(super) fn requests(&self) -> Vec<String> {
        self.server.requests()
    }
    pub(crate) fn publish_catalog(&self) {
        self.publish_catalog_document(None);
    }
    pub(super) fn publish_catalog_document(&self, document: Option<&str>) {
        let mut state = self.state.lock().unwrap();
        state.catalog_revision += 1;
        let version = format!("0.1.{}", state.catalog_revision);
        let entries: Vec<_> = ["codex", "claude"].into_iter().map(|adapter| {
            let definition = fixture_definition(adapter).unwrap();
            let package = state.packages[&definition.package].last().unwrap();
            serde_json::json!({"adapter":adapter,"package":definition.package,"version":package["version"],
                "entry":definition.entry,"integrity":package["dist"]["integrity"],"releaseNotes":"fixture release",
                "upstreamVersion":null,"verifiedAgainst":null})
        }).collect();
        drop(state);
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut archive = tar::Builder::new(encoder);
        let files = [
            (
                "package/package.json",
                serde_json::json!({"name":"@sdable/connector-catalog","version":version})
                    .to_string(),
            ),
            (
                "package/catalog.json",
                document.map(str::to_owned).unwrap_or_else(|| {
                    serde_json::json!({"schemaVersion":1,"connectors":entries}).to_string()
                }),
            ),
            ("package/catalog.schema.json", "{}".into()),
            ("package/LICENSE", "fixture license".into()),
        ];
        for (path, body) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            archive
                .append_data(&mut header, path, body.as_bytes())
                .unwrap();
        }
        let bytes = archive.into_inner().unwrap().finish().unwrap();
        let integrity = format!("sha512-{}", STANDARD.encode(sha2::Sha512::digest(&bytes)));
        let mut state = self.state.lock().unwrap();
        let tarball = format!("{}catalog.tgz", state.base);
        state.packages.insert("@sdable/connector-catalog".into(), vec![serde_json::json!({
            "name":"@sdable/connector-catalog","version":version,"dist":{"integrity":integrity,"tarball":tarball}
        })]);
        state.archives.insert("/npm/catalog.tgz".into(), bytes);
    }
    pub(super) async fn probe(
        &self,
        root: &Path,
        adapter: &str,
    ) -> Result<Option<updates::ConnectorUpdateCandidate>, ErrorInput> {
        let directory =
            npm_directory::read_directory(&self.configuration, &self.npm, &self.node).await?;
        updates::candidate_from_directory(
            root,
            adapter,
            &directory,
            updates::ConnectorUpdateBasis {
                node_digest: "fixture Node".into(),
                selected_client: None,
            },
        )
    }
    pub(super) async fn install(
        &self,
        root: &Path,
        candidate: &updates::ConnectorUpdateCandidate,
        guard: impl FnOnce(&mut dyn FnMut() -> Result<(), ErrorInput>) -> Result<(), ErrorInput>
        + Send
        + 'static,
    ) -> Result<AgentConnectorStatus, ErrorInput> {
        install_selected(
            root,
            candidate,
            &self.configuration,
            &self.npm,
            &self.node,
            || {
                Ok(updates::ConnectorUpdateBasis {
                    node_digest: "fixture Node".into(),
                    selected_client: None,
                })
            },
            guard,
        )
        .await
    }
}
fn percent_decode(value: &str) -> String {
    value
        .replace("%2f", "/")
        .replace("%2F", "/")
        .replace("%40", "@")
}
