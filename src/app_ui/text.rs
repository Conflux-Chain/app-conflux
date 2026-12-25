use crate::AppSW;
use alloc::{borrow::Cow, string::String};
use alloy_primitives::hex;
use ledger_rust_eip712::utils::ensure_heap;

/// Whether the fonts of the devices can show `c`. They skip other characters, or show a wrong one.
pub fn is_displayable(c: char) -> bool {
    c == '\n' || c == ' ' || c.is_ascii_graphic()
}

/// Whether [`escape_text`] keeps `c` as it is. Backslashes are escaped too: otherwise, a text which
/// contains `\u{e9}` would look the same as one which contains the character it stands for.
fn is_kept(c: char) -> bool {
    is_displayable(c) && c != '\\'
}

/// Returns `text` with backslashes and the characters that a device cannot show escaped, e.g. as
/// `\\` and `\u{e9}`, so that none is hidden from the user and different texts look different.
pub fn escape_text(text: &str) -> Result<Cow<'_, str>, AppSW> {
    if text.chars().all(is_kept) {
        return Ok(Cow::Borrowed(text));
    }

    let char_len = |c: char| match is_kept(c) {
        true => 1,
        false => c.escape_default().len(),
    };
    let mut escaped = String::new();
    escaped
        .try_reserve_exact(text.chars().map(char_len).sum())
        .map_err(|_| AppSW::TxWrongLength)?;
    for c in text.chars() {
        if is_kept(c) {
            escaped.push(c);
        } else {
            escaped.extend(c.escape_default());
        }
    }
    Ok(Cow::Owned(escaped))
}

/// Returns the label and the text to show for a personal message: the message itself if it is
/// text, or its hexadecimal representation if it is binary, like a hash.
pub fn message_field(message: &[u8]) -> Result<(&'static str, Cow<'_, str>), AppSW> {
    let is_text = |text: &str| {
        !text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    };

    match core::str::from_utf8(message) {
        Ok(text) if is_text(text) => Ok(("Message", escape_text(text)?)),
        _ => {
            ensure_heap(message.len() * 2 + 2).map_err(|_| AppSW::TxWrongLength)?;
            Ok(("Message (hex)", Cow::Owned(hex::encode_prefixed(message))))
        }
    }
}
