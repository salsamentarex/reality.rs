//! Reality — quiet DDNS daemon bridging stale records back to the real address.

mod cmd;
mod error;
mod models;
mod plugins;
mod services;

use std::process::ExitCode;

use tracing_subscriber::EnvFilter;

use crate::cmd::CliOptions;
use crate::error::AppError;
use crate::models::config::{CoreEnvVar, EnvKey};

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let options = match CliOptions::parse() {
        Ok(opts) => opts,
        Err(err) => {
            init_tracing();
            tracing::error!(error = %AppError::from(err), "reality exited with error");
            return ExitCode::FAILURE;
        }
    };

    let options = match options.load_env() {
        Ok(opts) => opts,
        Err(err) => {
            init_tracing();
            tracing::error!(error = %AppError::from(err), "reality exited with error");
            return ExitCode::FAILURE;
        }
    };

    init_tracing();

    match cmd::execute(options.into_command()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "reality exited with error");
            ExitCode::FAILURE
        }
    }
}

fn init_tracing() {
    let filter = CoreEnvVar::RustLog
        .read_non_empty()
        .and_then(|v| EnvFilter::try_new(v).ok())
        .unwrap_or_else(|| EnvFilter::new("reality=info"));

    tracing_subscriber::fmt().with_env_filter(filter).init();
}
