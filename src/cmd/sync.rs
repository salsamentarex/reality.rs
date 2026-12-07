use std::path::Path;

use crate::error::{AppError, DnsError};
use crate::models::config::Config;
use crate::models::sync::RunMode;
use crate::plugins::Provider;
use crate::services::ip_discovery::HttpIpDiscoverer;
use crate::services::sync::Reconciler;

pub async fn run(config_path: &Path, once: bool) -> Result<(), AppError> {
    let config = Config::load(config_path).await?;

    let discoverer = HttpIpDiscoverer::from_config(&config.ip)?;
    let http_client = reqwest::Client::builder()
        .timeout(config.ip.timeout())
        .build()
        .map_err(DnsError::Http)?;
    let provider = Provider::from_config(&config.provider, http_client);

    let reconciler = Reconciler::new(discoverer, provider, config.records);
    let mode = if once {
        RunMode::Once
    } else {
        RunMode::Daemon {
            interval: config.sync.interval(),
        }
    };

    reconciler.run(mode).await?;
    Ok(())
}
