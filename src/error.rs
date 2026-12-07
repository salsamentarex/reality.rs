use std::path::PathBuf;

use crate::cmd::CliFlag;
use crate::models::dns::RecordType;
use crate::plugins::ProviderKind;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Cli(#[from] CliError),

    #[error(transparent)]
    Config(#[from] ConfigError),

    #[error(transparent)]
    Ip(#[from] IpError),

    #[error(transparent)]
    Dns(#[from] DnsError),

    #[error(transparent)]
    Sync(#[from] SyncError),
}

#[derive(Debug, thiserror::Error)]
pub enum CliError {
    #[error("missing value for argument `{0}`")]
    MissingValue(CliFlag),

    #[error("unknown argument `{0}`")]
    UnknownArgument(String),
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file `{path}`: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse YAML config `{path}`: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: Box<serde_yaml::Error>,
    },

    #[error("failed to load env file `{path}`: {source}")]
    EnvFile {
        path: PathBuf,
        #[source]
        source: dotenvy::Error,
    },

    #[error("invalid environment variable `{key}` (`{value}`): {reason}")]
    InvalidEnv {
        key: &'static str,
        value: String,
        reason: String,
    },

    #[error("missing required configuration `{0}` (set in config.yaml or .env)")]
    MissingRequired(&'static str),
}

#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    #[error("request transport error: {0}")]
    Transport(#[source] reqwest::Error),

    #[error("unexpected HTTP status: {0}")]
    Status(#[source] reqwest::Error),

    #[error("failed to read response body: {0}")]
    Body(#[source] reqwest::Error),

    #[error("failed to parse `{raw}`: {reason}")]
    Parse { raw: String, reason: String },
}

#[derive(Debug, thiserror::Error)]
pub enum IpError {
    #[error("failed to build HTTP client for {record_type} discovery: {source}")]
    ClientBuild {
        record_type: RecordType,
        #[source]
        source: reqwest::Error,
    },

    #[error("all {record_type} discovery endpoints failed: {last_error}")]
    AllEndpointsFailed {
        record_type: RecordType,
        #[source]
        last_error: ProbeError,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum DnsError {
    #[error("DNS provider `{0}` is not supported yet")]
    NotSupported(ProviderKind),

    #[error("HTTP transport error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("provider API error ({provider}): {message}")]
    Api {
        provider: ProviderKind,
        message: String,
    },

    #[error("unexpected response from {provider}: {detail}")]
    InvalidResponse {
        provider: ProviderKind,
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SyncError {
    #[error("{failed} of {attempted} DNS record(s) failed to reconcile")]
    Incomplete { failed: usize, attempted: usize },
}
