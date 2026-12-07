use serde::Deserialize;

use crate::error::{ConfigError, DnsError};
use crate::models::dns::{DnsRecord, DomainName, RecordId, RecordSpec, ZoneId};
use crate::models::ip_discovery::IpFamily;
use crate::plugins::{DnsPlugin, ProviderKind};
use crate::services::dns::DnsProvider;

pub struct GoDaddyPlugin;

#[derive(Debug, Deserialize)]
pub struct RawGoDaddyConfig {}

impl DnsPlugin for GoDaddyPlugin {
    type RawConfig = RawGoDaddyConfig;
    type Config = ();
    type Provider = GoDaddyProvider;

    const KIND: ProviderKind = ProviderKind::GoDaddy;

    fn resolve_config(_raw: Self::RawConfig) -> Result<Self::Config, ConfigError> {
        Ok(())
    }

    fn build_provider(_config: &Self::Config, _http: reqwest::Client) -> Self::Provider {
        GoDaddyProvider
    }
}

pub struct GoDaddyProvider;

impl DnsProvider for GoDaddyProvider {
    fn kind(&self) -> ProviderKind {
        GoDaddyPlugin::KIND
    }

    async fn find_record<F: IpFamily>(
        &self,
        _zone_id: &ZoneId,
        _name: &DomainName,
    ) -> Result<Option<DnsRecord<F>>, DnsError> {
        Err(DnsError::NotSupported(GoDaddyPlugin::KIND))
    }

    async fn create_record<F: IpFamily>(
        &self,
        _zone_id: &ZoneId,
        _spec: &RecordSpec<'_, F>,
    ) -> Result<DnsRecord<F>, DnsError> {
        Err(DnsError::NotSupported(GoDaddyPlugin::KIND))
    }

    async fn update_record<F: IpFamily>(
        &self,
        _zone_id: &ZoneId,
        _record_id: &RecordId,
        _spec: &RecordSpec<'_, F>,
    ) -> Result<DnsRecord<F>, DnsError> {
        Err(DnsError::NotSupported(GoDaddyPlugin::KIND))
    }
}
