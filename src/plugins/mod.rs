pub mod cloudflare;
pub mod godaddy;

use std::fmt;
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::{ConfigError, DnsError};
use crate::models::config::RawProviderTable;
use crate::models::dns::{DnsRecord, DomainName, RecordId, RecordSpec, ZoneId};
use crate::models::ip_discovery::IpFamily;
use crate::services::dns::DnsProvider;

/// Static contract implemented by every DNS provider plugin.
pub trait DnsPlugin {
    type RawConfig: DeserializeOwned;
    type Config: fmt::Debug;
    type Provider: DnsProvider;

    const KIND: ProviderKind;

    fn resolve_config(raw: Self::RawConfig) -> Result<Self::Config, ConfigError>;
    fn build_provider(config: &Self::Config, http: reqwest::Client) -> Self::Provider;
}

/// Generates `ProviderKind`, `PluginConfig`, `Provider`, and static `DnsProvider` dispatch from one table.
macro_rules! register_plugins {
    (
        $( $variant:ident($name:literal) => $plugin:ty ),+ $(,)?
    ) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
        pub enum ProviderKind {
            $(
                #[serde(rename = $name)]
                $variant,
            )+
        }

        impl fmt::Display for ProviderKind {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $( Self::$variant => f.write_str($name), )+
                }
            }
        }

        #[derive(Debug)]
        pub enum PluginConfig {
            $( $variant(<$plugin as DnsPlugin>::Config), )+
        }

        impl PluginConfig {
            pub fn resolve(raw: RawProviderTable, config_path: &Path) -> Result<Self, ConfigError> {
                match raw.kind {
                    $(
                        ProviderKind::$variant => {
                            let raw_cfg = decode_plugin_table::<$plugin>(raw.fields, config_path)?;
                            <$plugin as DnsPlugin>::resolve_config(raw_cfg).map(Self::$variant)
                        }
                    )+
                }
            }
        }

        pub enum Provider {
            $( $variant(<$plugin as DnsPlugin>::Provider), )+
        }

        impl Provider {
            pub fn from_config(config: &PluginConfig, http: reqwest::Client) -> Self {
                match config {
                    $(
                        PluginConfig::$variant(cfg) => {
                            Self::$variant(<$plugin as DnsPlugin>::build_provider(cfg, http))
                        }
                    )+
                }
            }
        }

        impl DnsProvider for Provider {
            fn kind(&self) -> ProviderKind {
                match self {
                    $( Self::$variant(p) => p.kind(), )+
                }
            }

            async fn find_record<F: IpFamily>(
                &self,
                zone_id: &ZoneId,
                name: &DomainName,
            ) -> Result<Option<DnsRecord<F>>, DnsError> {
                match self {
                    $( Self::$variant(p) => p.find_record::<F>(zone_id, name).await, )+
                }
            }

            async fn create_record<F: IpFamily>(
                &self,
                zone_id: &ZoneId,
                spec: &RecordSpec<'_, F>,
            ) -> Result<DnsRecord<F>, DnsError> {
                match self {
                    $( Self::$variant(p) => p.create_record(zone_id, spec).await, )+
                }
            }

            async fn update_record<F: IpFamily>(
                &self,
                zone_id: &ZoneId,
                record_id: &RecordId,
                spec: &RecordSpec<'_, F>,
            ) -> Result<DnsRecord<F>, DnsError> {
                match self {
                    $( Self::$variant(p) => p.update_record(zone_id, record_id, spec).await, )+
                }
            }
        }
    };
}

register_plugins! {
    Cloudflare("cloudflare") => cloudflare::CloudflarePlugin,
    GoDaddy("godaddy")       => godaddy::GoDaddyPlugin,
}

fn decode_plugin_table<P: DnsPlugin>(
    fields: serde_yaml::Mapping,
    config_path: &Path,
) -> Result<P::RawConfig, ConfigError> {
    serde_yaml::from_value(serde_yaml::Value::Mapping(fields)).map_err(|source| ConfigError::Parse {
        path: config_path.to_path_buf(),
        source: Box::new(source),
    })
}
