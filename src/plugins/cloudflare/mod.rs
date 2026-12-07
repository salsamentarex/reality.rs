pub mod client;
pub mod types;

use serde::Deserialize;

use crate::error::{ConfigError, DnsError};
use crate::models::config::EnvKey;
use crate::models::dns::{
    ApiBaseUrl, ApiToken, DnsRecord, DomainName, RecordId, RecordSpec, ZoneId,
};
use crate::models::ip_discovery::IpFamily;
use crate::plugins::cloudflare::client::CloudflareClient;
use crate::plugins::cloudflare::types::{
    CfRecordType, CreateDnsRecordRequest, ListDnsRecordsQuery, PatchDnsRecordRequest,
};
use crate::plugins::{DnsPlugin, ProviderKind};
use crate::services::dns::DnsProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CloudflareEnvVar {
    ApiToken,
    BaseUrl,
}

impl EnvKey for CloudflareEnvVar {
    fn as_str(self) -> &'static str {
        match self {
            Self::ApiToken => "REALITY_CLOUDFLARE_API_TOKEN",
            Self::BaseUrl => "REALITY_CLOUDFLARE_BASE_URL",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct RawCloudflareConfig {
    api_token: Option<ApiToken>,
    base_url: Option<ApiBaseUrl>,
}

#[derive(Debug)]
pub struct CloudflareConfig {
    pub api_token: ApiToken,
    pub base_url: Option<ApiBaseUrl>,
}

pub struct CloudflarePlugin;

impl DnsPlugin for CloudflarePlugin {
    type RawConfig = RawCloudflareConfig;
    type Config = CloudflareConfig;
    type Provider = CloudflareProvider;

    const KIND: ProviderKind = ProviderKind::Cloudflare;

    fn resolve_config(raw: Self::RawConfig) -> Result<Self::Config, ConfigError> {
        let api_token = CloudflareEnvVar::ApiToken
            .read_non_empty()
            .map(ApiToken::from)
            .or_else(|| raw.api_token.filter(|t| !t.expose().trim().is_empty()))
            .ok_or_else(|| ConfigError::MissingRequired(CloudflareEnvVar::ApiToken.as_str()))?;

        let base_url = match CloudflareEnvVar::BaseUrl.parse::<ApiBaseUrl>()? {
            Some(url) => Some(url),
            None => raw.base_url,
        };

        Ok(CloudflareConfig {
            api_token,
            base_url,
        })
    }

    fn build_provider(config: &Self::Config, http: reqwest::Client) -> Self::Provider {
        CloudflareProvider::from_config(config, http)
    }
}

pub struct CloudflareProvider {
    client: CloudflareClient,
}

impl CloudflareProvider {
    pub fn from_config(config: &CloudflareConfig, http: reqwest::Client) -> Self {
        let client = CloudflareClient::new(http, config.base_url.clone(), config.api_token.clone());
        Self { client }
    }
}

impl DnsProvider for CloudflareProvider {
    fn kind(&self) -> ProviderKind {
        CloudflarePlugin::KIND
    }

    async fn find_record<F: IpFamily>(
        &self,
        zone_id: &ZoneId,
        name: &DomainName,
    ) -> Result<Option<DnsRecord<F>>, DnsError> {
        let query = ListDnsRecordsQuery {
            record_type: CfRecordType::from(F::RECORD_TYPE),
            name: name.as_str(),
            page: Some(1),
            per_page: Some(1),
        };

        let records = self.client.list_dns_records(zone_id, &query).await?;
        records
            .into_iter()
            .next()
            .map(|r| r.into_domain::<F>(zone_id))
            .transpose()
    }

    async fn create_record<F: IpFamily>(
        &self,
        zone_id: &ZoneId,
        spec: &RecordSpec<'_, F>,
    ) -> Result<DnsRecord<F>, DnsError> {
        let payload = CreateDnsRecordRequest {
            record_type: CfRecordType::from(F::RECORD_TYPE),
            name: spec.name.as_str(),
            content: spec.addr,
            ttl: spec.ttl.as_cloudflare_value(),
            proxied: spec.proxied,
            comment: None,
        };

        self.client
            .create_dns_record(zone_id, &payload)
            .await?
            .into_domain::<F>(zone_id)
    }

    async fn update_record<F: IpFamily>(
        &self,
        zone_id: &ZoneId,
        record_id: &RecordId,
        spec: &RecordSpec<'_, F>,
    ) -> Result<DnsRecord<F>, DnsError> {
        let payload = PatchDnsRecordRequest {
            record_type: CfRecordType::from(F::RECORD_TYPE),
            name: spec.name.as_str(),
            content: spec.addr,
            ttl: spec.ttl.as_cloudflare_value(),
            proxied: spec.proxied,
            comment: None,
        };

        self.client
            .patch_dns_record(zone_id, record_id, &payload)
            .await?
            .into_domain::<F>(zone_id)
    }
}
