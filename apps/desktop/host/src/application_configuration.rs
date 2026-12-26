use crate::response::AppError;
use sdable_core::error::ErrorScope;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

const EMBEDDED: &str = include_str!(concat!(env!("OUT_DIR"), "/application-configuration.json"));
const SCOPE: ErrorScope = ErrorScope::named("applicationConfigurationInvalid");

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Environment {
    Test,
    Production,
}
impl Environment {
    pub(crate) fn permits_network_url(self, value: &str) -> bool {
        let Ok(url) = tauri::Url::parse(value) else {
            return false;
        };
        if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
            return false;
        }
        let loopback = url.host_str().is_some_and(|host| {
            let host = host.strip_suffix('.').unwrap_or(host);
            host == "localhost"
                || host.ends_with(".localhost")
                || host
                    .trim_matches(['[', ']'])
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| match ip {
                        std::net::IpAddr::V4(ip) => ip.is_loopback(),
                        std::net::IpAddr::V6(ip) => {
                            ip.is_loopback()
                                || ip.to_ipv4_mapped().is_some_and(|ip| ip.is_loopback())
                        }
                    })
        });
        match self {
            Self::Test => loopback && matches!(url.scheme(), "http" | "https"),
            Self::Production => !loopback && url.host_str().is_some() && url.scheme() == "https",
        }
    }
    pub(crate) fn source_kind(self) -> &'static str {
        match self {
            Self::Test => "test",
            Self::Production => "release",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ApplicationConfiguration {
    schema_version: u32,
    pub(crate) environment: Environment,
    pub(crate) delivery: DeliveryConfiguration,
    pub(crate) updater: UpdaterConfiguration,
    pub(crate) connectors: ConnectorConfiguration,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CatalogConfiguration {
    pub(crate) catalog_url: String,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DeliveryConfiguration {
    tilt: CatalogConfiguration,
    cua: Option<CatalogConfiguration>,
    speech: Option<CatalogConfiguration>,
    kata: Option<CatalogConfiguration>,
    preview: Option<CatalogConfiguration>,
    public_key: String,
    connect_timeout_seconds: NonZeroU32,
    request_timeout_seconds: NonZeroU32,
}
#[derive(Debug, Clone)]
pub(crate) struct ComponentDeliveryConfiguration {
    pub(crate) environment: Environment,
    pub(crate) catalog_url: String,
    pub(crate) public_key: String,
    pub(crate) network: DownloadConfiguration,
}
#[derive(Debug, Clone)]
pub(crate) struct DownloadConfiguration {
    pub(crate) connect_timeout_seconds: u32,
    pub(crate) request_timeout_seconds: u32,
}
impl DeliveryConfiguration {
    fn component(
        &self,
        environment: Environment,
        catalog: Option<&CatalogConfiguration>,
    ) -> ComponentDeliveryConfiguration {
        ComponentDeliveryConfiguration {
            environment,
            catalog_url: catalog
                .map(|catalog| catalog.catalog_url.clone())
                .unwrap_or_default(),
            public_key: self.public_key.clone(),
            network: self.network(),
        }
    }
    pub(crate) fn network(&self) -> DownloadConfiguration {
        DownloadConfiguration {
            connect_timeout_seconds: self.connect_timeout_seconds.get(),
            request_timeout_seconds: self.request_timeout_seconds.get(),
        }
    }
    pub(crate) fn tilt(&self, environment: Environment) -> ComponentDeliveryConfiguration {
        self.component(environment, Some(&self.tilt))
    }
    pub(crate) fn cua(&self, environment: Environment) -> ComponentDeliveryConfiguration {
        self.component(environment, self.cua.as_ref())
    }
    pub(crate) fn kata(&self, environment: Environment) -> ComponentDeliveryConfiguration {
        self.component(environment, self.kata.as_ref())
    }
    pub(crate) fn speech(&self, environment: Environment) -> ComponentDeliveryConfiguration {
        self.component(environment, self.speech.as_ref())
    }
    pub(crate) fn preview(&self, environment: Environment) -> ComponentDeliveryConfiguration {
        self.component(environment, self.preview.as_ref())
    }
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct UpdaterConfiguration {
    pub(crate) enabled: bool,
    pub(crate) endpoint: Option<String>,
    pub(crate) public_key: Option<String>,
    pub(crate) request_timeout_seconds: NonZeroU32,
}
impl UpdaterConfiguration {
    pub(crate) fn disabled_reason(&self) -> Option<String> {
        (!self.enabled)
            .then(|| "Application updates are disabled by this build's configuration".into())
    }
}
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ConnectorConfiguration {
    pub(crate) catalog_package: String,
    pub(crate) catalog_tag: String,
    pub(crate) check_interval_seconds: u64,
    pub(crate) npm_registry: String,
}
impl ApplicationConfiguration {
    pub(crate) fn embedded() -> Result<Self, AppError> {
        Self::decode(EMBEDDED)
    }
    fn decode(body: &str) -> Result<Self, AppError> {
        let environment = serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|value| {
                value
                    .get("environment")
                    .and_then(|value| value.as_str())
                    .filter(|value| matches!(*value, "test" | "production"))
                    .map(str::to_owned)
            });
        let config: Self = serde_json::from_str(body)
            .map_err(|_| invalid(environment.as_deref(), "configuration"))?;
        if config.schema_version != 1 {
            return Err(invalid(environment.as_deref(), "schemaVersion"));
        }
        let catalog_tag = match config.environment {
            Environment::Test => "test",
            Environment::Production => "stable",
        };
        if config.connectors.catalog_package != "@sdable/connector-catalog"
            || config.connectors.catalog_tag != catalog_tag
            || config.connectors.check_interval_seconds == 0
            || config.connectors.check_interval_seconds > u32::MAX as u64
        {
            return Err(invalid(environment.as_deref(), "connectors"));
        }
        if config.connectors.npm_registry != "https://registry.npmjs.org/" {
            return Err(invalid(environment.as_deref(), "connectors.npmRegistry"));
        }
        let fields = [
            (
                "delivery.tilt.catalogUrl",
                config.delivery.tilt.catalog_url.as_str(),
            ),
            ("delivery.publicKey", config.delivery.public_key.as_str()),
            (
                "connectors.npmRegistry",
                config.connectors.npm_registry.as_str(),
            ),
        ];
        for (field, value) in fields {
            if value.trim().is_empty() {
                return Err(invalid(environment.as_deref(), field));
            }
        }
        if config
            .delivery
            .preview
            .as_ref()
            .is_some_and(|preview| preview.catalog_url.trim().is_empty())
            || (config.environment == Environment::Test && !config.preview_enabled())
        {
            return Err(invalid(
                environment.as_deref(),
                "delivery.preview.catalogUrl",
            ));
        }
        if config.delivery.connect_timeout_seconds.get()
            > config.delivery.request_timeout_seconds.get()
            || [
                config.delivery.connect_timeout_seconds.get(),
                config.delivery.request_timeout_seconds.get(),
                config.updater.request_timeout_seconds.get(),
            ]
            .iter()
            .any(|value| *value > i32::MAX as u32)
        {
            return Err(invalid(environment.as_deref(), "requestTimeoutSeconds"));
        }
        if config.updater.enabled {
            for (field, value) in [
                ("updater.endpoint", config.updater.endpoint.as_deref()),
                ("updater.publicKey", config.updater.public_key.as_deref()),
            ] {
                if value.is_none_or(|value| value.trim().is_empty()) {
                    return Err(invalid(environment.as_deref(), field));
                }
            }
        }
        Ok(config)
    }
    pub(crate) fn preview_enabled(&self) -> bool {
        self.delivery.preview.is_some()
    }

    pub(crate) fn require_preview(&self) -> Result<(), sdable_core::error::ScopedError> {
        if self.preview_enabled() {
            Ok(())
        } else {
            Err(ErrorScope::named("previewDisabled")
                .rejection("Preview is disabled by this App build"))
        }
    }

    fn projection(&self) -> ApplicationConfigurationProjection {
        ApplicationConfigurationProjection {
            environment: self.environment,
            tilt_catalog_url: self.delivery.tilt.catalog_url.clone(),
            preview_enabled: self.preview_enabled(),
            preview_catalog_url: self
                .delivery
                .preview
                .as_ref()
                .map(|catalog| catalog.catalog_url.clone()),
            updater: UpdaterProjection {
                enabled: self.updater.enabled,
                endpoint: self.updater.endpoint.clone(),
                disabled_reason: self.updater.disabled_reason(),
            },
            connectors: self.connectors.clone(),
        }
    }
}
fn invalid(environment: Option<&str>, field: &str) -> AppError {
    let mut error = SCOPE.message("Embedded application configuration is incomplete or invalid; rebuild with valid configuration");
    error.context = serde_json::json!({"environment": environment.unwrap_or("unknown"), "field": field, "source": "embedded application configuration"});
    error
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplicationConfigurationProjection {
    environment: Environment,
    tilt_catalog_url: String,
    preview_enabled: bool,
    preview_catalog_url: Option<String>,
    updater: UpdaterProjection,
    connectors: ConnectorConfiguration,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdaterProjection {
    enabled: bool,
    endpoint: Option<String>,
    disabled_reason: Option<String>,
}
#[tauri::command(root = "crate")]
pub(crate) fn get_application_configuration(
    state: tauri::State<'_, crate::RegistryState>,
) -> ApplicationConfigurationProjection {
    state.application_configuration.projection()
}
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) fn test_preview_configuration() -> ComponentDeliveryConfiguration {
    let config =
        ApplicationConfiguration::embedded().expect("configuration fixture supplied to Cargo");
    config.delivery.preview(config.environment)
}
