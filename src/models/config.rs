use std::fmt;
use std::num::NonZeroU64;
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use serde::Deserialize;

use crate::error::ConfigError;
use crate::models::dns::{DomainName, RecordFamilies, Ttl, ZoneId};
use crate::plugins::{PluginConfig, ProviderKind};

/// Typed environment variable contract shared by core and plugins.
pub trait EnvKey: Copy {
    fn as_str(self) -> &'static str;

    fn read_non_empty(self) -> Option<String> {
        std::env::var(self.as_str())
            .ok()
            .filter(|v| !v.trim().is_empty())
    }

    fn parse<T>(self) -> Result<Option<T>, ConfigError>
    where
        T: FromStr,
        T::Err: fmt::Display,
    {
        let Some(value) = self.read_non_empty() else {
            return Ok(None);
        };

        value
            .parse::<T>()
            .map(Some)
            .map_err(|err| ConfigError::InvalidEnv {
                key: self.as_str(),
                value,
                reason: err.to_string(),
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoreEnvVar {
    Config,
    SyncIntervalSecs,
    IpTimeoutSecs,
    RustLog,
}

impl EnvKey for CoreEnvVar {
    fn as_str(self) -> &'static str {
        match self {
            Self::Config => "REALITY_CONFIG",
            Self::SyncIntervalSecs => "REALITY_SYNC_INTERVAL_SECS",
            Self::IpTimeoutSecs => "REALITY_IP_TIMEOUT_SECS",
            Self::RustLog => "RUST_LOG",
        }
    }
}

impl fmt::Display for CoreEnvVar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug)]
pub struct Config {
    pub sync: SyncConfig,
    pub ip: IpConfig,
    pub provider: PluginConfig,
    pub records: Vec<RecordConfig>,
}

impl Config {
    pub async fn load(path: &Path) -> Result<Self, ConfigError> {
        let raw_text = tokio::fs::read_to_string(path)
            .await
            .map_err(|source| ConfigError::Read {
                path: path.to_path_buf(),
                source,
            })?;

        let raw: RawConfig = serde_yaml::from_str(&raw_text).map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            source: Box::new(source),
        })?;

        let mut sync = raw.sync;
        let mut ip = raw.ip;

        if let Some(secs) = CoreEnvVar::SyncIntervalSecs.parse::<NonZeroU64>()? {
            sync.interval_secs = secs;
        }
        if let Some(secs) = CoreEnvVar::IpTimeoutSecs.parse::<NonZeroU64>()? {
            ip.timeout_secs = secs;
        }

        let provider = PluginConfig::resolve(raw.provider, path)?;

        Ok(Self {
            sync,
            ip,
            provider,
            records: raw.records,
        })
    }
}

/// Raw `provider` mapping carrying `type` plus plugin-owned fields.
#[derive(Debug, Deserialize)]
pub struct RawProviderTable {
    #[serde(rename = "type")]
    pub kind: ProviderKind,
    #[serde(flatten)]
    pub fields: serde_yaml::Mapping,
}

#[derive(Debug, Deserialize)]
struct RawConfig {
    #[serde(default)]
    sync: SyncConfig,
    #[serde(default)]
    ip: IpConfig,
    provider: RawProviderTable,
    #[serde(default)]
    records: Vec<RecordConfig>,
}

#[derive(Debug, Deserialize)]
pub struct SyncConfig {
    #[serde(default = "default_interval_secs")]
    pub interval_secs: NonZeroU64,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            interval_secs: default_interval_secs(),
        }
    }
}

impl SyncConfig {
    pub fn interval(&self) -> Duration {
        Duration::from_secs(self.interval_secs.get())
    }
}

#[derive(Debug, Deserialize)]
pub struct IpConfig {
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: NonZeroU64,
}

impl Default for IpConfig {
    fn default() -> Self {
        Self {
            timeout_secs: default_timeout_secs(),
        }
    }
}

impl IpConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        let mut config = Self::default();
        if let Some(secs) = CoreEnvVar::IpTimeoutSecs.parse::<NonZeroU64>()? {
            config.timeout_secs = secs;
        }
        Ok(config)
    }

    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout_secs.get())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RecordConfig {
    pub zone_id: ZoneId,
    pub name: DomainName,
    pub types: RecordFamilies,
    #[serde(default)]
    pub proxied: bool,
    #[serde(default)]
    pub ttl: Ttl,
}

const DEFAULT_INTERVAL_SECS: NonZeroU64 = NonZeroU64::new(300).unwrap();
const DEFAULT_TIMEOUT_SECS: NonZeroU64 = NonZeroU64::new(10).unwrap();

const fn default_interval_secs() -> NonZeroU64 {
    DEFAULT_INTERVAL_SECS
}

const fn default_timeout_secs() -> NonZeroU64 {
    DEFAULT_TIMEOUT_SECS
}
