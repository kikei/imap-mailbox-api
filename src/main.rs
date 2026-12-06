//! Small REST API for IMAP mailboxes: list folders and messages, read a
//! message, mark it read, flag it and move it. It cannot delete mail.

mod access_log;
mod actions;
mod address;
mod auth;
mod config;
mod detail;
mod error;
mod folders;
mod mutf7;
mod paging;
mod routes;
mod session;
mod shutdown;
mod state;
mod summaries;
mod tls;

use std::process::ExitCode;

use tokio::net::TcpListener;

use crate::config::Config;
use crate::state::AppState;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_env()?;
    let tls = tls::connector(config.imap_ca_file.as_deref())?;
    let listen = config.listen;
    let accounts: Vec<String> = config.accounts.keys().cloned().collect();
    let state = AppState::new(config, tls);

    let stop = shutdown::on_signal().map_err(|e| format!("signals: {e}"))?;
    let listener = TcpListener::bind(listen)
        .await
        .map_err(|e| format!("listen on {listen}: {e}"))?;
    eprintln!("listening on {listen}, accounts: {}", accounts.join(", "));
    axum::serve(listener, routes::router(state))
        .with_graceful_shutdown(stop)
        .await
        .map_err(|e| format!("server: {e}"))
}
