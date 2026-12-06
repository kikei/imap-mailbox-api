//! One message with its body.

use async_imap::types::{Fetch, Flag};
use futures_util::TryStreamExt;
use mail_parser::{MessageParser, MimeHeaders};
use serde::Serialize;

use crate::address::{Mailbox, mailboxes};
use crate::error::ApiError;
use crate::mutf7;
use crate::session::ImapSession;

/// `BODY.PEEK` leaves `\Seen` alone; reading must not mark mail as read.
const BODY_ITEMS: &str = "(UID FLAGS BODY.PEEK[])";
const SIZE_ITEMS: &str = "(UID RFC822.SIZE)";

/// A message is held in memory in full while it is parsed, so anything
/// larger (usually because of big attachments) is refused, not loaded.
const MAX_MESSAGE_BYTES: u32 = 8 * 1024 * 1024;

#[derive(Serialize)]
pub struct Detail {
    pub uid: u32,
    pub folder: String,
    pub subject: Option<String>,
    pub from: Vec<Mailbox>,
    pub to: Vec<Mailbox>,
    pub cc: Vec<Mailbox>,
    pub date: Option<String>,
    pub message_id: Option<String>,
    pub unread: bool,
    pub flagged: bool,
    /// Plain text body. HTML-only mail is converted to text.
    pub text: String,
    /// Only when requested with `html=true`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    pub attachments: Vec<Attachment>,
}

#[derive(Serialize)]
pub struct Attachment {
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub size: usize,
}

pub async fn read(
    session: &mut ImapSession,
    folder: &str,
    uid: u32,
    with_html: bool,
) -> Result<Detail, ApiError> {
    session.examine(mutf7::encode(folder)).await?;
    let size = fetch_one(session, folder, uid, SIZE_ITEMS)
        .await?
        .size
        .ok_or_else(|| {
            ApiError::Imap(format!("no RFC822.SIZE for message {uid}"))
        })?;
    if size > MAX_MESSAGE_BYTES {
        return Err(ApiError::TooLarge(format!(
            "message {uid} is {size} bytes; the limit is {MAX_MESSAGE_BYTES}"
        )));
    }
    let fetch = fetch_one(session, folder, uid, BODY_ITEMS).await?;
    let raw = fetch.body().ok_or_else(|| not_found(folder, uid))?;
    let message = MessageParser::default().parse(raw).ok_or_else(|| {
        ApiError::Imap(format!("message {uid} could not be parsed"))
    })?;

    let text = (0..message.text_body_count())
        .filter_map(|i| message.body_text(i))
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(Detail {
        uid,
        folder: folder.to_owned(),
        subject: message.subject().map(str::to_owned),
        from: mailboxes(message.from()),
        to: mailboxes(message.to()),
        cc: mailboxes(message.cc()),
        date: message.date().map(|d| d.to_rfc3339()),
        message_id: message.message_id().map(str::to_owned),
        unread: !fetch.flags().any(|f| matches!(f, Flag::Seen)),
        flagged: fetch.flags().any(|f| matches!(f, Flag::Flagged)),
        text,
        html: with_html
            .then(|| message.body_html(0).map(|h| h.into_owned()))
            .flatten(),
        attachments: message
            .attachments()
            .map(|part| Attachment {
                filename: part.attachment_name().map(str::to_owned),
                content_type: part.content_type().map(|ct| {
                    match ct.subtype() {
                        Some(sub) => format!("{}/{}", ct.ctype(), sub),
                        None => ct.ctype().to_owned(),
                    }
                }),
                size: part.len(),
            })
            .collect(),
    })
}

async fn fetch_one(
    session: &mut ImapSession,
    folder: &str,
    uid: u32,
    items: &str,
) -> Result<Fetch, ApiError> {
    let fetches: Vec<Fetch> = session
        .uid_fetch(uid.to_string(), items)
        .await?
        .try_collect()
        .await?;
    fetches
        .into_iter()
        .find(|f| f.uid == Some(uid))
        .ok_or_else(|| not_found(folder, uid))
}

pub fn not_found(folder: &str, uid: u32) -> ApiError {
    ApiError::NotFound(format!("no message with UID {uid} in {folder:?}"))
}
