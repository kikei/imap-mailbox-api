//! One IMAP session per API request.
//!
//! Each request logs in, runs its commands and logs out. This keeps the
//! server stateless; the cost is one TLS handshake and login per call.

use std::time::Duration;

use async_imap::Session;
use rustls_pki_types::ServerName;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;

use crate::config::Credentials;
use crate::error::ApiError;
use crate::state::{Endpoint, SharedState};

pub type ImapSession = Session<TlsStream<TcpStream>>;

/// Upper limit for one request, including the wait for a free connection.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

/// Runs `task` on a new session of `account`, then logs out.
pub async fn with_session<R>(
    state: &SharedState,
    account: &str,
    task: impl AsyncFnOnce(&mut ImapSession) -> Result<R, ApiError>,
) -> Result<R, ApiError> {
    let account = state.account(account)?;
    let work = async {
        let _permit =
            account.permits.acquire().await.map_err(|_| {
                ApiError::Imap("connection pool closed".to_owned())
            })?;
        let mut session = open(&state.endpoint, &account.credentials).await?;
        let result = task(&mut session).await;
        // The result is already in hand; a failed LOGOUT does not change it.
        let _ = session.logout().await;
        result
    };
    timeout(REQUEST_TIMEOUT, work)
        .await
        .map_err(|_| ApiError::Timeout)?
}

async fn open(
    endpoint: &Endpoint,
    credentials: &Credentials,
) -> Result<ImapSession, ApiError> {
    let tcp =
        TcpStream::connect((endpoint.host.as_str(), endpoint.port)).await?;
    let server_name = ServerName::try_from(endpoint.host.clone())
        .map_err(|e| ApiError::Imap(format!("IMAP host name: {e}")))?;
    let tls = endpoint.tls.connect(server_name, tcp).await?;

    let mut client = async_imap::Client::new(tls);
    client
        .read_response()
        .await?
        .ok_or_else(|| ApiError::Imap("IMAP server sent no greeting".into()))?;
    client
        .login(&credentials.user, &credentials.password)
        .await
        .map_err(|(error, _)| ApiError::from(error))
}
