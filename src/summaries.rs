//! Message listings (subject, sender, date and flags, without bodies).

use async_imap::types::{Fetch, Flag};
use futures_util::TryStreamExt;
use mail_parser::MessageParser;
use serde::Serialize;

use crate::address::{Mailbox, mailboxes};
use crate::error::ApiError;
use crate::paging;
use crate::session::ImapSession;

/// `BODY.PEEK` leaves `\Seen` alone; listing must not mark mail as read.
const SUMMARY_ITEMS: &str =
    "(UID FLAGS RFC822.SIZE BODY.PEEK[HEADER.FIELDS (SUBJECT FROM DATE)])";

#[derive(Serialize)]
pub struct Summary {
    pub uid: u32,
    pub subject: Option<String>,
    pub from: Option<Mailbox>,
    /// RFC 3339, from the Date header.
    pub date: Option<String>,
    pub size: Option<u32>,
    pub unread: bool,
    pub flagged: bool,
}

#[derive(Serialize)]
pub struct Page {
    pub folder: String,
    /// UIDs are only comparable while this value stays the same.
    pub uid_validity: Option<u32>,
    pub messages: Vec<Summary>,
}

pub struct Filter {
    pub limit: u32,
    pub flagged_only: bool,
}

/// Newest messages first. `before_uid` continues an earlier page.
pub async fn newest(
    session: &mut ImapSession,
    folder: &str,
    before_uid: Option<u32>,
    filter: &Filter,
) -> Result<Page, ApiError> {
    let mailbox = session.examine(crate::mutf7::encode(folder)).await?;
    let mut messages = if before_uid.is_none() && !filter.flagged_only {
        match paging::newest_sequence_range(mailbox.exists, filter.limit) {
            Some(range) => fetch(session, &range, false).await?,
            None => Vec::new(),
        }
    } else {
        let criteria = match before_uid {
            Some(0 | 1) => None,
            Some(uid) => Some(format!("UID 1:{}", uid - 1)),
            None => Some("ALL".to_owned()),
        };
        match criteria {
            Some(criteria) => {
                let found = search(session, criteria, filter).await?;
                let uids = paging::newest(found, filter.limit);
                fetch_uids(session, &uids).await?
            }
            None => Vec::new(),
        }
    };
    messages.sort_unstable_by(|a, b| b.uid.cmp(&a.uid));
    Ok(page(folder, mailbox.uid_validity, messages))
}

/// Messages with a UID above `since_uid`, oldest first.
pub async fn since(
    session: &mut ImapSession,
    folder: &str,
    since_uid: u32,
    filter: &Filter,
) -> Result<Page, ApiError> {
    let mailbox = session.examine(crate::mutf7::encode(folder)).await?;
    let criteria = format!("UID {}:*", since_uid.saturating_add(1));
    let found = search(session, criteria, filter).await?;
    let uids = paging::oldest_after(found, since_uid, filter.limit);
    let mut messages = fetch_uids(session, &uids).await?;
    messages.sort_unstable_by_key(|m| m.uid);
    Ok(page(folder, mailbox.uid_validity, messages))
}

fn page(
    folder: &str,
    uid_validity: Option<u32>,
    messages: Vec<Summary>,
) -> Page {
    Page {
        folder: folder.to_owned(),
        uid_validity,
        messages,
    }
}

async fn search(
    session: &mut ImapSession,
    mut criteria: String,
    filter: &Filter,
) -> Result<Vec<u32>, ApiError> {
    if filter.flagged_only {
        criteria.push_str(" FLAGGED");
    }
    Ok(session.uid_search(criteria).await?.into_iter().collect())
}

async fn fetch_uids(
    session: &mut ImapSession,
    uids: &[u32],
) -> Result<Vec<Summary>, ApiError> {
    if uids.is_empty() {
        return Ok(Vec::new());
    }
    fetch(session, &paging::uid_set(uids), true).await
}

async fn fetch(
    session: &mut ImapSession,
    set: &str,
    by_uid: bool,
) -> Result<Vec<Summary>, ApiError> {
    let fetches: Vec<Fetch> = if by_uid {
        session
            .uid_fetch(set, SUMMARY_ITEMS)
            .await?
            .try_collect()
            .await?
    } else {
        session
            .fetch(set, SUMMARY_ITEMS)
            .await?
            .try_collect()
            .await?
    };
    Ok(fetches.iter().filter_map(summary).collect())
}

fn summary(fetch: &Fetch) -> Option<Summary> {
    let header = fetch.header().unwrap_or_default();
    let parsed = MessageParser::default().parse_headers(header);
    let parsed = parsed.as_ref();
    Some(Summary {
        uid: fetch.uid?,
        subject: parsed.and_then(|m| m.subject()).map(str::to_owned),
        from: parsed.and_then(|m| mailboxes(m.from()).into_iter().next()),
        date: parsed.and_then(|m| m.date()).map(|d| d.to_rfc3339()),
        size: fetch.size,
        unread: !fetch.flags().any(|f| matches!(f, Flag::Seen)),
        flagged: fetch.flags().any(|f| matches!(f, Flag::Flagged)),
    })
}

#[cfg(test)]
mod tests {
    use mail_parser::MessageParser;

    #[test]
    fn decodes_japanese_headers() {
        let header = b"Subject: =?ISO-2022-JP?B?GyRCJDMkcyRLJEEkTxsoQg==?=\r\n\
            From: =?UTF-8?B?5bGx55Sw?= <yamada@example.jp>\r\n\
            Date: Sun, 6 Dec 2026 10:00:00 +0900\r\n\r\n";
        let parsed = MessageParser::default().parse_headers(header).unwrap();
        assert_eq!(parsed.subject(), Some("こんにちは"));
        let from = parsed.from().and_then(|a| a.first()).unwrap();
        assert_eq!(from.name(), Some("山田"));
        assert_eq!(from.address(), Some("yamada@example.jp"));
        let date = parsed.date().unwrap().to_rfc3339();
        assert_eq!(date, "2026-12-06T10:00:00+09:00");
    }
}
