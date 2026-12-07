#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::error::DnsError;
use crate::models::dns::{DnsRecord, DomainName, RecordId, RecordType, Ttl, ZoneId};
use crate::models::ip_discovery::IpFamily;
use crate::plugins::ProviderKind;

#[derive(Debug, Deserialize)]
pub struct CfResponse<T> {
    pub success: bool,
    #[serde(default)]
    pub errors: Vec<CfApiMessage>,
    #[serde(default)]
    pub messages: Vec<CfApiMessage>,
    pub result: Option<T>,
    pub result_info: Option<CfResultInfo>,
}

impl<T> CfResponse<T> {
    pub fn into_result(self) -> Result<T, DnsError> {
        if !self.success {
            let message = if self.errors.is_empty() {
                "unknown Cloudflare API error".to_owned()
            } else {
                self.errors
                    .iter()
                    .map(|e| format!("[{}] {}", e.code, e.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            };

            return Err(DnsError::Api {
                provider: ProviderKind::Cloudflare,
                message,
            });
        }

        self.result.ok_or_else(|| DnsError::InvalidResponse {
            provider: ProviderKind::Cloudflare,
            detail: "response marked success=true but `result` is null".to_owned(),
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct CfApiMessage {
    pub code: u32,
    pub message: String,
    #[serde(default)]
    pub error_chain: Vec<CfApiMessage>,
}

#[derive(Debug, Deserialize)]
pub struct CfResultInfo {
    pub page: u32,
    pub per_page: u32,
    pub count: u32,
    pub total_count: u32,
    pub total_pages: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CfRecordType {
    #[serde(rename = "A")]
    A,
    #[serde(rename = "AAAA")]
    Aaaa,
}

impl From<RecordType> for CfRecordType {
    fn from(value: RecordType) -> Self {
        match value {
            RecordType::A => Self::A,
            RecordType::Aaaa => Self::Aaaa,
        }
    }
}

impl From<CfRecordType> for RecordType {
    fn from(value: CfRecordType) -> Self {
        match value {
            CfRecordType::A => Self::A,
            CfRecordType::Aaaa => Self::Aaaa,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ListDnsRecordsQuery<'a> {
    #[serde(rename = "type")]
    pub record_type: CfRecordType,
    pub name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_page: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct CreateDnsRecordRequest<'a, A: Serialize> {
    #[serde(rename = "type")]
    pub record_type: CfRecordType,
    pub name: &'a str,
    pub content: A,
    pub ttl: u32,
    pub proxied: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<&'a str>,
}

#[derive(Debug, Serialize)]
pub struct PatchDnsRecordRequest<'a, A: Serialize> {
    #[serde(rename = "type")]
    pub record_type: CfRecordType,
    pub name: &'a str,
    pub content: A,
    pub ttl: u32,
    pub proxied: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
pub struct CfDnsRecord {
    pub id: String,
    #[serde(default)]
    pub zone_id: Option<String>,
    #[serde(default)]
    pub zone_name: Option<String>,
    pub name: String,
    #[serde(rename = "type")]
    pub record_type: CfRecordType,
    pub content: String,
    pub proxied: bool,
    #[serde(default)]
    pub proxiable: bool,
    pub ttl: u32,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub created_on: Option<String>,
    #[serde(default)]
    pub modified_on: Option<String>,
}

impl CfDnsRecord {
    pub fn into_domain<F: IpFamily>(
        self,
        fallback_zone_id: &ZoneId,
    ) -> Result<DnsRecord<F>, DnsError> {
        let actual_type: RecordType = self.record_type.into();
        if actual_type != F::RECORD_TYPE {
            return Err(DnsError::InvalidResponse {
                provider: ProviderKind::Cloudflare,
                detail: format!(
                    "expected {} record but received {}",
                    F::RECORD_TYPE,
                    actual_type
                ),
            });
        }

        let addr = self
            .content
            .parse::<F::Addr>()
            .map_err(|err| DnsError::InvalidResponse {
                provider: ProviderKind::Cloudflare,
                detail: format!(
                    "invalid {} record content `{}`: {err}",
                    F::RECORD_TYPE,
                    self.content
                ),
            })?;

        Ok(DnsRecord {
            id: RecordId::from(self.id),
            zone_id: self
                .zone_id
                .map(ZoneId::from)
                .unwrap_or_else(|| fallback_zone_id.clone()),
            name: DomainName::from(self.name),
            addr,
            ttl: Ttl::from_cloudflare_value(self.ttl),
            proxied: self.proxied,
        })
    }
}
