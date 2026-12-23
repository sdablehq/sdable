use crate::application_configuration::Environment;
use reqwest::{ClientBuilder, redirect::Policy};
use sdable_core::error::ErrorInput;
use tokio::io::{AsyncWrite, AsyncWriteExt};

pub(crate) fn configure_client(environment: Environment, builder: ClientBuilder) -> ClientBuilder {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let builder = builder
        .danger_accept_invalid_certs(false)
        .danger_accept_invalid_hostnames(false)
        .redirect(Policy::custom(move |attempt| {
            if !environment.permits_network_url(attempt.url().as_str()) {
                attempt.error("HTTP redirect source does not match the application environment")
            } else {
                Policy::default().redirect(attempt)
            }
        }));
    if environment == Environment::Test {
        builder.no_proxy()
    } else {
        builder
    }
}

pub(crate) async fn transfer(
    url: &str,
    destination: &mut (impl AsyncWrite + Unpin),
    limit: u64,
    environment: Environment,
    client: &reqwest::Client,
) -> Result<(), ErrorInput> {
    if !environment.permits_network_url(url) {
        return Err("HTTP download source does not match the application environment".into());
    }
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(ErrorInput::source)?
        .error_for_status()
        .map_err(ErrorInput::source)?;
    if response.content_length().is_some_and(|size| size > limit) {
        return Err("HTTP download is larger than declared".into());
    }
    let mut size = 0_u64;
    while let Some(chunk) = response.chunk().await.map_err(ErrorInput::source)? {
        size = size
            .checked_add(chunk.len() as u64)
            .ok_or("HTTP download is too large")?;
        if size > limit {
            return Err("HTTP download is larger than declared".into());
        }
        destination
            .write_all(&chunk)
            .await
            .map_err(ErrorInput::source)?;
    }
    Ok(())
}

#[cfg(any(test, feature = "native-acceptance-test-support"))]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
