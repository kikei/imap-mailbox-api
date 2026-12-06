//! Changes to messages: read state, flag and folder. Nothing is deleted.

use futures_util::TryStreamExt;

use crate::detail::not_found;
use crate::error::ApiError;
use crate::mutf7;
use crate::session::ImapSession;

pub async fn mark_seen(
    session: &mut ImapSession,
    folder: &str,
    uid: u32,
) -> Result<(), ApiError> {
    select_message(session, folder, uid).await?;
    store(session, uid, "+FLAGS.SILENT (\\Seen)").await
}

pub async fn set_flagged(
    session: &mut ImapSession,
    folder: &str,
    uid: u32,
    flagged: bool,
) -> Result<(), ApiError> {
    select_message(session, folder, uid).await?;
    let sign = if flagged { '+' } else { '-' };
    store(session, uid, &format!("{sign}FLAGS.SILENT (\\Flagged)")).await
}

pub async fn move_to(
    session: &mut ImapSession,
    folder: &str,
    uid: u32,
    target: &str,
) -> Result<(), ApiError> {
    if target == folder {
        return Err(ApiError::BadRequest(
            "target folder is the current folder".to_owned(),
        ));
    }
    select_message(session, folder, uid).await?;
    session
        .uid_mv(uid.to_string(), mutf7::encode(target))
        .await?;
    Ok(())
}

/// Opens `folder` for writing and checks that `uid` is in it.
async fn select_message(
    session: &mut ImapSession,
    folder: &str,
    uid: u32,
) -> Result<(), ApiError> {
    session.select(mutf7::encode(folder)).await?;
    let found = session.uid_search(format!("UID {uid}")).await?;
    if found.contains(&uid) {
        Ok(())
    } else {
        Err(not_found(folder, uid))
    }
}

async fn store(
    session: &mut ImapSession,
    uid: u32,
    change: &str,
) -> Result<(), ApiError> {
    // Read the (usually empty) responses to the end before the next command.
    let _: Vec<_> = session
        .uid_store(uid.to_string(), change)
        .await?
        .try_collect()
        .await?;
    Ok(())
}
