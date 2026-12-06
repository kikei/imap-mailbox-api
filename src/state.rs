//! Shared state of the HTTP handlers.

use std::collections::BTreeMap;
use std::sync::Arc;

use tokio::sync::Semaphore;
use tokio_rustls::TlsConnector;

use crate::config::{Config, Credentials};
use crate::error::ApiError;

/// Maximum number of simultaneous IMAP connections per account. A single
/// connection keeps memory low (a message is held in full while it is
/// parsed) and leaves the rest of the server's per-user connection limit to
/// the account's other clients.
const CONNECTIONS_PER_ACCOUNT: usize = 1;

pub struct Endpoint {
    pub host: String,
    pub port: u16,
    pub tls: TlsConnector,
}

pub struct Account {
    pub credentials: Credentials,
    pub permits: Semaphore,
}

pub struct AppState {
    pub api_key: String,
    pub default_folder: String,
    pub endpoint: Endpoint,
    pub accounts: BTreeMap<String, Account>,
}

pub type SharedState = Arc<AppState>;

impl AppState {
    pub fn new(config: Config, tls: TlsConnector) -> SharedState {
        let accounts = config
            .accounts
            .into_iter()
            .map(|(name, credentials)| {
                let permits = Semaphore::new(CONNECTIONS_PER_ACCOUNT);
                (
                    name,
                    Account {
                        credentials,
                        permits,
                    },
                )
            })
            .collect();
        Arc::new(Self {
            api_key: config.api_key,
            default_folder: config.default_folder,
            endpoint: Endpoint {
                host: config.imap_host,
                port: config.imap_port,
                tls,
            },
            accounts,
        })
    }

    pub fn account(&self, name: &str) -> Result<&Account, ApiError> {
        self.accounts
            .get(name)
            .ok_or_else(|| ApiError::NotFound(format!("no account {name:?}")))
    }
}
