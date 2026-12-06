//! Modified UTF-7 for IMAP mailbox names (RFC 3501, section 5.1.3).
//!
//! The API shows folder names as UTF-8. IMAP servers send and expect them
//! in modified UTF-7, so names are converted at the IMAP boundary.

const ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+,";

/// Converts a UTF-8 folder name to modified UTF-7.
pub fn encode(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut pending: Vec<u16> = Vec::new();
    for ch in name.chars() {
        if is_direct(ch) {
            flush(&mut pending, &mut out);
            out.push(ch);
            if ch == '&' {
                out.push('-');
            }
        } else {
            let mut units = [0u16; 2];
            pending.extend_from_slice(ch.encode_utf16(&mut units));
        }
    }
    flush(&mut pending, &mut out);
    out
}

/// Converts a modified UTF-7 folder name to UTF-8.
///
/// Returns `None` when the name is not valid modified UTF-7.
pub fn decode(name: &str) -> Option<String> {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('-')?;
        let shifted = &after[..end];
        if shifted.is_empty() {
            out.push('&');
        } else {
            out.push_str(&decode_shifted(shifted)?);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

fn is_direct(ch: char) -> bool {
    ('\u{20}'..='\u{7e}').contains(&ch)
}

fn flush(pending: &mut Vec<u16>, out: &mut String) {
    if pending.is_empty() {
        return;
    }
    let bytes: Vec<u8> = pending.iter().flat_map(|u| u.to_be_bytes()).collect();
    out.push('&');
    out.push_str(&base64_encode(&bytes));
    out.push('-');
    pending.clear();
}

fn decode_shifted(shifted: &str) -> Option<String> {
    let bytes = base64_decode(shifted)?;
    if bytes.len() % 2 != 0 {
        return None;
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
        .collect();
    String::from_utf16(&units).ok()
}

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n =
            (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let digits = chunk.len() + 1;
        for i in 0..digits {
            let index = (n >> (18 - 6 * i)) & 0x3f;
            out.push(char::from(ALPHABET[index as usize]));
        }
    }
    out
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for byte in text.bytes() {
        let value = ALPHABET.iter().position(|&c| c == byte)?;
        buffer = (buffer << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_ascii_as_is() {
        assert_eq!(encode("INBOX.Archive"), "INBOX.Archive");
        assert_eq!(decode("INBOX.Archive").as_deref(), Some("INBOX.Archive"));
    }

    #[test]
    fn escapes_ampersand() {
        assert_eq!(encode("Q&A"), "Q&-A");
        assert_eq!(decode("Q&-A").as_deref(), Some("Q&A"));
    }

    #[test]
    fn matches_rfc_example() {
        let utf8 = "~peter/mail/台北/日本語";
        let mutf7 = "~peter/mail/&U,BTFw-/&ZeVnLIqe-";
        assert_eq!(encode(utf8), mutf7);
        assert_eq!(decode(mutf7).as_deref(), Some(utf8));
    }

    #[test]
    fn uses_comma_instead_of_slash() {
        assert_eq!(encode("請求書"), "&istsQmb4-");
        assert_eq!(decode("&istsQmb4-").as_deref(), Some("請求書"));
    }

    #[test]
    fn round_trips_surrogate_pairs() {
        let name = "INBOX.📮";
        assert_eq!(decode(&encode(name)).as_deref(), Some(name));
    }

    #[test]
    fn rejects_unterminated_shift() {
        assert_eq!(decode("INBOX.&ZeVn"), None);
    }
}
