//! Query parameters shared by the message routes.

use serde::Deserialize;

use crate::state::AppState;
use crate::summaries::Filter;

const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 100;

#[derive(Deserialize)]
pub struct FolderQuery {
    pub folder: Option<String>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub folder: Option<String>,
    pub limit: Option<u32>,
    pub before_uid: Option<u32>,
    pub since_uid: Option<u32>,
    #[serde(default)]
    pub flagged_only: bool,
}

#[derive(Deserialize)]
pub struct DetailQuery {
    pub folder: Option<String>,
    #[serde(default)]
    pub html: bool,
}

#[derive(Deserialize)]
pub struct CountsQuery {
    /// Comma-separated folder names; all folders when absent.
    pub folders: Option<String>,
}

/// The requested folder, or the configured default.
pub fn folder_or_default(folder: Option<String>, state: &AppState) -> String {
    folder
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| state.default_folder.clone())
}

impl ListQuery {
    pub fn filter(&self) -> Filter {
        Filter {
            limit: self.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
            flagged_only: self.flagged_only,
        }
    }
}

impl CountsQuery {
    pub fn folder_list(&self) -> Option<Vec<String>> {
        let folders: Vec<String> = self
            .folders
            .as_deref()?
            .split(',')
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(str::to_owned)
            .collect();
        (!folders.is_empty()).then_some(folders)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(limit: Option<u32>) -> ListQuery {
        ListQuery {
            folder: None,
            limit,
            before_uid: None,
            since_uid: None,
            flagged_only: false,
        }
    }

    #[test]
    fn clamps_limit() {
        assert_eq!(list(None).filter().limit, 20);
        assert_eq!(list(Some(0)).filter().limit, 1);
        assert_eq!(list(Some(500)).filter().limit, 100);
    }

    #[test]
    fn splits_folder_list() {
        let query = CountsQuery {
            folders: Some("INBOX, INBOX.Archive,,".to_owned()),
        };
        assert_eq!(query.folder_list().unwrap(), ["INBOX", "INBOX.Archive"]);
        let empty = CountsQuery {
            folders: Some(" , ".to_owned()),
        };
        assert!(empty.folder_list().is_none());
    }
}
