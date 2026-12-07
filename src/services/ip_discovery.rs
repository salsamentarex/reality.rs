use std::future::Future;
use std::time::Duration;

use crate::error::{IpError, ProbeError};
use crate::models::config::IpConfig;
use crate::models::dns::RecordType;
use crate::models::ip_discovery::{
    DiscoveryEndpointSpec, IpDiscoveryEndpoint, IpFamily, Ipv4, Ipv6,
};

pub trait IpDiscoverer: Send + Sync {
    fn discover<F: IpFamily>(&self) -> impl Future<Output = Result<F::Addr, IpError>> + Send;
}

/// Separate IPv4-bound and IPv6-bound HTTP clients so the two address families never cross.
pub struct HttpIpDiscoverer {
    v4_client: reqwest::Client,
    v6_client: reqwest::Client,
}

impl HttpIpDiscoverer {
    pub fn from_config(config: &IpConfig) -> Result<Self, IpError> {
        let timeout = config.timeout();

        Ok(Self {
            v4_client: Self::build_client::<Ipv4>(timeout)?,
            v6_client: Self::build_client::<Ipv6>(timeout)?,
        })
    }

    fn build_client<F: IpFamily>(timeout: Duration) -> Result<reqwest::Client, IpError> {
        reqwest::Client::builder()
            .local_address(F::UNSPECIFIED_ADDR)
            .timeout(timeout)
            .build()
            .map_err(|source| IpError::ClientBuild {
                record_type: F::RECORD_TYPE,
                source,
            })
    }

    fn client_for(&self, record_type: RecordType) -> &reqwest::Client {
        match record_type {
            RecordType::A => &self.v4_client,
            RecordType::Aaaa => &self.v6_client,
        }
    }

    async fn fetch_single<F: IpFamily>(
        client: &reqwest::Client,
        spec: DiscoveryEndpointSpec,
    ) -> Result<F::Addr, ProbeError> {
        let body = client
            .get(spec.url)
            .send()
            .await
            .map_err(ProbeError::Transport)?
            .error_for_status()
            .map_err(ProbeError::Status)?
            .text()
            .await
            .map_err(ProbeError::Body)?;

        let raw_ip = spec.format.extract_ip(&body);
        raw_ip.parse::<F::Addr>().map_err(|err| ProbeError::Parse {
            raw: raw_ip.to_owned(),
            reason: err.to_string(),
        })
    }
}

impl IpDiscoverer for HttpIpDiscoverer {
    async fn discover<F: IpFamily>(&self) -> Result<F::Addr, IpError> {
        let client = self.client_for(F::RECORD_TYPE);
        let mut last_error = None;

        for &endpoint in F::ENDPOINTS {
            let spec = endpoint.spec();
            match Self::fetch_single::<F>(client, spec).await {
                Ok(ip) => return Ok(ip),
                Err(err) => {
                    tracing::warn!(
                        record_type = %F::RECORD_TYPE,
                        site = %endpoint,
                        url = spec.url,
                        error = %format_error_chain(&err),
                        "IP discovery endpoint failed"
                    );
                    last_error = Some(err);
                }
            }
        }

        Err(IpError::AllEndpointsFailed {
            record_type: F::RECORD_TYPE,
            last_error: last_error.expect("IpFamily::ENDPOINTS must be non-empty"),
        })
    }
}

fn format_error_chain(err: &dyn std::error::Error) -> String {
    let mut out = err.to_string();
    let mut current = err.source();
    while let Some(source) = current {
        out.push_str(": ");
        out.push_str(&source.to_string());
        current = source.source();
    }
    out
}
