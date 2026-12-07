use serde::Serialize;

use crate::error::DnsError;
use crate::models::dns::{ApiBaseUrl, ApiToken, RecordId, ZoneId};
use crate::plugins::cloudflare::types::{
    CfDnsRecord, CfResponse, CreateDnsRecordRequest, ListDnsRecordsQuery, PatchDnsRecordRequest,
};

pub const DEFAULT_BASE_URL: &str = "https://api.cloudflare.com/client/v4";

pub struct CloudflareClient {
    http: reqwest::Client,
    base_url: String,
    api_token: ApiToken,
}

impl CloudflareClient {
    pub fn new(http: reqwest::Client, base_url: Option<ApiBaseUrl>, api_token: ApiToken) -> Self {
        let base_url = base_url
            .map(|url| url.as_str().to_owned())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());

        Self {
            http,
            base_url,
            api_token,
        }
    }

    pub async fn list_dns_records(
        &self,
        zone_id: &ZoneId,
        query: &ListDnsRecordsQuery<'_>,
    ) -> Result<Vec<CfDnsRecord>, DnsError> {
        let url = format!("{}/zones/{}/dns_records", self.base_url, zone_id);
        let resp: CfResponse<Vec<CfDnsRecord>> = self
            .http
            .get(url)
            .bearer_auth(self.api_token.expose())
            .query(query)
            .send()
            .await?
            .json()
            .await?;

        resp.into_result()
    }

    pub async fn create_dns_record<A: Serialize>(
        &self,
        zone_id: &ZoneId,
        payload: &CreateDnsRecordRequest<'_, A>,
    ) -> Result<CfDnsRecord, DnsError> {
        let url = format!("{}/zones/{}/dns_records", self.base_url, zone_id);
        let resp: CfResponse<CfDnsRecord> = self
            .http
            .post(url)
            .bearer_auth(self.api_token.expose())
            .json(payload)
            .send()
            .await?
            .json()
            .await?;

        resp.into_result()
    }

    pub async fn patch_dns_record<A: Serialize>(
        &self,
        zone_id: &ZoneId,
        record_id: &RecordId,
        payload: &PatchDnsRecordRequest<'_, A>,
    ) -> Result<CfDnsRecord, DnsError> {
        let url = format!(
            "{}/zones/{}/dns_records/{}",
            self.base_url, zone_id, record_id
        );
        let resp: CfResponse<CfDnsRecord> = self
            .http
            .patch(url)
            .bearer_auth(self.api_token.expose())
            .json(payload)
            .send()
            .await?
            .json()
            .await?;

        resp.into_result()
    }
}
