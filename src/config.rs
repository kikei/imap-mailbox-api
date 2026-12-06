//! Settings read from environment variables at startup.

use std::collections::BTreeMap;
use std::net::SocketAddr;

const DEFAULT_LISTEN: &str = "127.0.0.1:8642";
const DEFAULT_IMAP_PORT: u16 = 993;
const DEFAULT_FOLDER: &str = "INBOX";
const MIN_API_KEY_LEN: usize = 32;

/// Login credentials for one IMAP account.
pub struct Credentials {
    pub user: String,
    pub password: String,
}

pub struct Config {
    pub listen: SocketAddr,
    pub api_key: String,
    pub imap_host: String,
    pub imap_port: u16,
    /// Extra trusted CA certificate (PEM), for a server with a private CA.
    pub imap_ca_file: Option<String>,
    pub default_folder: String,
    pub accounts: BTreeMap<String, Credentials>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Builds the settings from a variable lookup (the environment in
    /// production, a map in tests).
    pub fn from_lookup(
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, String> {
        let required = |name: &str| {
            lookup(name)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| format!("{name} is not set"))
        };

        let listen = lookup("LISTEN_ADDR")
            .unwrap_or_else(|| DEFAULT_LISTEN.to_owned())
            .parse()
            .map_err(|e| format!("LISTEN_ADDR: {e}"))?;
        let api_key = required("API_KEY")?;
        if api_key.chars().count() < MIN_API_KEY_LEN {
            return Err(format!(
                "API_KEY must be at least {MIN_API_KEY_LEN} characters"
            ));
        }
        let imap_port = match lookup("IMAP_PORT") {
            Some(port) => {
                port.parse().map_err(|e| format!("IMAP_PORT: {e}"))?
            }
            None => DEFAULT_IMAP_PORT,
        };

        Ok(Self {
            listen,
            api_key,
            imap_host: required("IMAP_HOST")?,
            imap_port,
            imap_ca_file: lookup("IMAP_CA_FILE").filter(|v| !v.is_empty()),
            default_folder: lookup("DEFAULT_FOLDER")
                .unwrap_or_else(|| DEFAULT_FOLDER.to_owned()),
            accounts: accounts(&required("ACCOUNTS")?, &required)?,
        })
    }
}

/// Reads `IMAP_USER_<NAME>` and `IMAP_PASSWORD_<NAME>` for each name listed
/// in `ACCOUNTS` (comma-separated, lowercase letters and digits only).
fn accounts(
    list: &str,
    required: &impl Fn(&str) -> Result<String, String>,
) -> Result<BTreeMap<String, Credentials>, String> {
    let mut accounts = BTreeMap::new();
    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        if !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        {
            return Err(format!(
                "account name {name:?} may only contain a-z and 0-9"
            ));
        }
        let suffix = name.to_ascii_uppercase();
        let credentials = Credentials {
            user: required(&format!("IMAP_USER_{suffix}"))?,
            password: required(&format!("IMAP_PASSWORD_{suffix}"))?,
        };
        if accounts.insert(name.to_owned(), credentials).is_some() {
            return Err(format!("account {name:?} is listed twice"));
        }
    }
    if accounts.is_empty() {
        return Err("ACCOUNTS lists no accounts".to_owned());
    }
    Ok(accounts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    fn lookup(
        pairs: &[(&str, &str)],
    ) -> impl Fn(&str) -> Option<String> + use<> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name| map.get(name).cloned()
    }

    fn base() -> Vec<(&'static str, &'static str)> {
        vec![
            ("API_KEY", KEY),
            ("IMAP_HOST", "imap.example.com"),
            ("ACCOUNTS", "work, home"),
            ("IMAP_USER_WORK", "work@example.com"),
            ("IMAP_PASSWORD_WORK", "secret-work"),
            ("IMAP_USER_HOME", "home@example.com"),
            ("IMAP_PASSWORD_HOME", "secret-home"),
        ]
    }

    #[test]
    fn reads_accounts_and_defaults() {
        let config = Config::from_lookup(lookup(&base())).unwrap();
        assert_eq!(config.listen.to_string(), DEFAULT_LISTEN);
        assert_eq!(config.imap_port, 993);
        assert_eq!(config.default_folder, "INBOX");
        let names: Vec<_> = config.accounts.keys().cloned().collect();
        assert_eq!(names, ["home", "work"]);
        assert_eq!(config.accounts["work"].user, "work@example.com");
    }

    #[test]
    fn requires_credentials_for_each_account() {
        let mut pairs = base();
        pairs.retain(|(k, _)| *k != "IMAP_PASSWORD_HOME");
        let err = Config::from_lookup(lookup(&pairs)).err().unwrap();
        assert_eq!(err, "IMAP_PASSWORD_HOME is not set");
    }

    #[test]
    fn rejects_short_api_key() {
        let mut pairs = base();
        pairs.push(("API_KEY", "short"));
        pairs.swap_remove(0);
        assert!(Config::from_lookup(lookup(&pairs)).is_err());
    }

    #[test]
    fn rejects_unsafe_account_names() {
        let mut pairs = base();
        pairs.push(("ACCOUNTS", "work,../x"));
        pairs.swap_remove(2);
        assert!(Config::from_lookup(lookup(&pairs)).is_err());
    }
}
