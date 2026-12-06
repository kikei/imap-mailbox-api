//! Folder list and message counts.

use async_imap::types::NameAttribute;
use futures_util::TryStreamExt;
use serde::Serialize;

use crate::error::ApiError;
use crate::mutf7;
use crate::session::ImapSession;

#[derive(Serialize)]
pub struct Folder {
    /// Folder name in UTF-8. Pass it back as-is in `folder` parameters.
    pub name: String,
    pub delimiter: Option<String>,
    /// Role reported by the server (RFC 6154), such as `trash` or `sent`.
    pub special_use: Option<&'static str>,
    /// `false` for folders that only hold other folders.
    pub selectable: bool,
}

#[derive(Serialize)]
pub struct FolderCounts {
    pub folder: String,
    pub total: u32,
    pub unread: u32,
}

pub async fn list(session: &mut ImapSession) -> Result<Vec<Folder>, ApiError> {
    let names: Vec<_> = session
        .list(Some(""), Some("*"))
        .await?
        .try_collect()
        .await?;
    let mut folders: Vec<Folder> = names
        .iter()
        .map(|name| Folder {
            name: mutf7::decode(name.name())
                .unwrap_or_else(|| name.name().to_owned()),
            delimiter: name.delimiter().map(str::to_owned),
            special_use: name.attributes().iter().find_map(special_use),
            selectable: !name
                .attributes()
                .iter()
                .any(|a| matches!(a, NameAttribute::NoSelect)),
        })
        .collect();
    folders.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(folders)
}

/// Counts the messages of each folder. With `None`, counts every
/// selectable folder.
pub async fn counts(
    session: &mut ImapSession,
    folders: Option<Vec<String>>,
) -> Result<Vec<FolderCounts>, ApiError> {
    let folders = match folders {
        Some(folders) => folders,
        None => list(session)
            .await?
            .into_iter()
            .filter(|f| f.selectable)
            .map(|f| f.name)
            .collect(),
    };
    let mut counts = Vec::with_capacity(folders.len());
    for folder in folders {
        let status = session
            .status(mutf7::encode(&folder), "(MESSAGES UNSEEN)")
            .await?;
        counts.push(FolderCounts {
            folder,
            total: status.exists,
            unread: status.unseen.unwrap_or(0),
        });
    }
    Ok(counts)
}

fn special_use(attribute: &NameAttribute<'_>) -> Option<&'static str> {
    match attribute {
        NameAttribute::All => Some("all"),
        NameAttribute::Archive => Some("archive"),
        NameAttribute::Drafts => Some("drafts"),
        NameAttribute::Flagged => Some("flagged"),
        NameAttribute::Junk => Some("junk"),
        NameAttribute::Sent => Some("sent"),
        NameAttribute::Trash => Some("trash"),
        _ => None,
    }
}
