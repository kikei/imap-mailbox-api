//! TLS client settings for the IMAP connection.

use std::sync::Arc;

use rustls::crypto::{CryptoProvider, aws_lc_rs};
use rustls::{ClientConfig, RootCertStore};
use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject;
use tokio_rustls::TlsConnector;

/// Builds the TLS connector for the IMAP server.
///
/// Only X25519 and P-256 are offered for the key exchange. Some servers
/// drop the connection when the ClientHello carries a post-quantum key
/// share such as X25519MLKEM768.
pub fn connector(extra_ca_file: Option<&str>) -> Result<TlsConnector, String> {
    let provider = CryptoProvider {
        kx_groups: vec![
            aws_lc_rs::kx_group::X25519,
            aws_lc_rs::kx_group::SECP256R1,
        ],
        ..aws_lc_rs::default_provider()
    };
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS: {e}"))?
        .with_root_certificates(roots(extra_ca_file)?)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

fn roots(extra_ca_file: Option<&str>) -> Result<RootCertStore, String> {
    let mut roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    if let Some(path) = extra_ca_file {
        for cert in CertificateDer::pem_file_iter(path)
            .map_err(|e| format!("IMAP_CA_FILE: {e}"))?
        {
            let cert = cert.map_err(|e| format!("IMAP_CA_FILE: {e}"))?;
            roots.add(cert).map_err(|e| format!("IMAP_CA_FILE: {e}"))?;
        }
    }
    Ok(roots)
}

#[cfg(test)]
mod tests {
    use tokio::io::AsyncReadExt;
    use tokio::net::TcpStream;

    /// Handshake with a real server and read its greeting (no login).
    /// Run with `IMAP_HOST=imap.example.com cargo test -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn handshakes_with_imap_host() {
        let host = std::env::var("IMAP_HOST")
            .expect("set IMAP_HOST to the server to test against");
        let port = std::env::var("IMAP_PORT")
            .map_or(993, |port| port.parse().expect("IMAP_PORT: a port"));
        let tcp = TcpStream::connect((host.as_str(), port)).await.unwrap();
        let name = host.try_into().unwrap();
        let connector = super::connector(None).unwrap();
        let mut tls = connector.connect(name, tcp).await.unwrap();
        let mut greeting = [0u8; 64];
        let n = tls.read(&mut greeting).await.unwrap();
        assert!(greeting[..n].starts_with(b"* OK"));
    }
}
