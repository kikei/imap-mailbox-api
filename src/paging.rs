//! Choosing which messages belong to a page of a listing.

/// Sequence numbers of the newest `limit` messages in a folder of
/// `exists` messages, as an IMAP sequence set.
pub fn newest_sequence_range(exists: u32, limit: u32) -> Option<String> {
    if exists == 0 || limit == 0 {
        return None;
    }
    let first = exists.saturating_sub(limit - 1).max(1);
    Some(format!("{first}:{exists}"))
}

/// The `limit` highest UIDs (the newest messages), highest first.
pub fn newest(uids: impl IntoIterator<Item = u32>, limit: u32) -> Vec<u32> {
    let mut uids: Vec<u32> = uids.into_iter().collect();
    uids.sort_unstable_by(|a, b| b.cmp(a));
    uids.truncate(limit as usize);
    uids
}

/// The `limit` lowest UIDs above `since_uid`, lowest first.
///
/// `UID SEARCH UID n:*` also matches the newest message when `n` is above
/// every UID in the folder (`*` means the highest UID in use), so the
/// result must be filtered.
pub fn oldest_after(
    uids: impl IntoIterator<Item = u32>,
    since_uid: u32,
    limit: u32,
) -> Vec<u32> {
    let mut uids: Vec<u32> =
        uids.into_iter().filter(|&uid| uid > since_uid).collect();
    uids.sort_unstable();
    uids.truncate(limit as usize);
    uids
}

/// Formats UIDs as an IMAP sequence set (`1,5,7`).
pub fn uid_set(uids: &[u32]) -> String {
    uids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_range_covers_the_tail() {
        assert_eq!(newest_sequence_range(100, 20).as_deref(), Some("81:100"));
        assert_eq!(newest_sequence_range(5, 20).as_deref(), Some("1:5"));
        assert_eq!(newest_sequence_range(0, 20), None);
    }

    #[test]
    fn newest_takes_highest_first() {
        assert_eq!(newest([3, 9, 1, 7], 2), [9, 7]);
    }

    #[test]
    fn oldest_after_drops_the_star_match() {
        // UID SEARCH UID 11:* on a folder whose highest UID is 10.
        assert_eq!(oldest_after([10], 10, 20), Vec::<u32>::new());
        assert_eq!(oldest_after([14, 11, 12, 10], 10, 2), [11, 12]);
    }

    #[test]
    fn formats_uid_sets() {
        assert_eq!(uid_set(&[4, 2, 9]), "4,2,9");
    }
}
