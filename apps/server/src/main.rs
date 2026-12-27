use std::{io::IsTerminal, process::ExitCode};

use bittery_server::{run_command, Ended, ServerRuntime};
use tokio::net::TcpListener;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        // Docker keeps the colours as signs that nobody can read.
        .with_ansi(std::io::stdout().is_terminal())
        .init();
}

#[tokio::main]
async fn main() -> ExitCode {
    dotenvy::dotenv().ok();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if !arguments.is_empty() {
        return match run_command(&arguments).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    init_tracing();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!("{error}");
            ExitCode::FAILURE
        }
    }
}

type Failure = Box<dyn std::error::Error + Send + Sync>;

async fn run() -> Result<(), Failure> {
    // From the beginning on, because a first start or the repair of a database can take a while.
    let mut asked_to_end = std::pin::pin!(shutdown_signal());
    let runtime = tokio::select! {
        runtime = ServerRuntime::from_env() => runtime?,
        () = &mut asked_to_end => return Ok(()),
    };
    let bind_address = runtime.bind_address().to_string();

    let listener = TcpListener::bind(&bind_address).await?;
    info!(address = %bind_address, "Bittery API server listening");

    match runtime.serve(listener, asked_to_end).await? {
        Ended::AsAsked => Ok(()),
        Ended::ForRestore => start_anew(),
    }
}

/// As the same process, so that a container does not end. Nothing of the former run is left in it.
fn start_anew() -> Result<(), Failure> {
    info!("Starting anew with the backup");
    let mut program = std::process::Command::new(std::env::current_exe()?);
    #[cfg(unix)]
    return Err(std::os::unix::process::CommandExt::exec(&mut program).into());
    #[cfg(not(unix))]
    return program.status().map(|_| ()).map_err(Into::into);
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            error!(error = %error, "failed to install Ctrl-C shutdown handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                error!(error = %error, "failed to install SIGTERM shutdown handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    info!("shutdown signal received");
}
