mod ip;
mod sync;

use std::fmt;
use std::io::ErrorKind;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use crate::error::{AppError, CliError, ConfigError};
use crate::models::config::{CoreEnvVar, EnvKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliFlag {
    Config,
    EnvFile,
    Once,
    Ip,
}

impl CliFlag {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "-c" | "--config" => Some(Self::Config),
            "-e" | "--env-file" => Some(Self::EnvFile),
            "--once" => Some(Self::Once),
            "--ip" => Some(Self::Ip),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Config => "--config",
            Self::EnvFile => "--env-file",
            Self::Once => "--once",
            Self::Ip => "--ip",
        }
    }
}

impl fmt::Display for CliFlag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

pub struct Raw;
pub struct EnvLoaded;

/// Enforces `parse()` -> `load_env()` -> `into_command()` at compile time.
pub struct CliOptions<State = Raw> {
    env_file: Option<PathBuf>,
    config_path: Option<PathBuf>,
    once: bool,
    ip_only: bool,
    _state: PhantomData<State>,
}

impl CliOptions<Raw> {
    pub fn parse() -> Result<Self, CliError> {
        let mut env_file = None;
        let mut config_path = None;
        let mut once = false;
        let mut ip_only = false;
        let mut args = std::env::args().skip(1);

        while let Some(arg) = args.next() {
            match CliFlag::parse(&arg) {
                Some(CliFlag::Config) => {
                    let value = args.next().ok_or(CliError::MissingValue(CliFlag::Config))?;
                    config_path = Some(PathBuf::from(value));
                }
                Some(CliFlag::EnvFile) => {
                    let value = args.next().ok_or(CliError::MissingValue(CliFlag::EnvFile))?;
                    env_file = Some(PathBuf::from(value));
                }
                Some(CliFlag::Once) => {
                    once = true;
                }
                Some(CliFlag::Ip) => {
                    ip_only = true;
                }
                None => return Err(CliError::UnknownArgument(arg)),
            }
        }

        Ok(Self {
            env_file,
            config_path,
            once,
            ip_only,
            _state: PhantomData,
        })
    }

    /// Loads `--env-file` strictly, or `./.env` quietly if present.
    pub fn load_env(self) -> Result<CliOptions<EnvLoaded>, ConfigError> {
        match &self.env_file {
            Some(path) => dotenvy::from_path(path).map_err(|source| ConfigError::EnvFile {
                path: path.clone(),
                source,
            })?,
            None => {
                let default_path = Path::new(".env");
                match dotenvy::from_path(default_path) {
                    Ok(()) => {}
                    Err(dotenvy::Error::Io(err)) if err.kind() == ErrorKind::NotFound => {}
                    Err(source) => {
                        return Err(ConfigError::EnvFile {
                            path: default_path.to_path_buf(),
                            source,
                        });
                    }
                }
            }
        }

        Ok(CliOptions {
            env_file: self.env_file,
            config_path: self.config_path,
            once: self.once,
            ip_only: self.ip_only,
            _state: PhantomData,
        })
    }
}

impl CliOptions<EnvLoaded> {
    pub fn into_command(self) -> CliCommand {
        if self.ip_only {
            return CliCommand::Ip;
        }

        let config_path = self
            .config_path
            .or_else(|| CoreEnvVar::Config.read_non_empty().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("config.yaml"));

        CliCommand::Sync {
            config_path,
            once: self.once,
        }
    }
}

pub enum CliCommand {
    Ip,
    Sync { config_path: PathBuf, once: bool },
}

pub async fn execute(command: CliCommand) -> Result<(), AppError> {
    match command {
        CliCommand::Ip => ip::run().await,
        CliCommand::Sync { config_path, once } => sync::run(&config_path, once).await,
    }
}
