// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the XML readers share.

/// The character an XML entity reference (`amp`, `#228`, `#xE4`) stands for.
pub fn resolve_entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => name
            .strip_prefix("#x")
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .or_else(|| name.strip_prefix('#').and_then(|dec| dec.parse().ok()))
            .and_then(char::from_u32),
    }
}

/// The text of an XML answer in the encoding its declaration names: UTF-8 (also without a
/// declaration) and ISO-8859-1. Bytes that are not that encoding and every other encoding are
/// an error, so that no text is read with other characters than the service sent.
pub fn decode(bytes: &[u8]) -> Result<std::borrow::Cow<'_, str>, String> {
    use std::borrow::Cow;
    let utf8 = || {
        std::str::from_utf8(bytes)
            .map(Cow::Borrowed)
            .map_err(|e| format!("the answer is not UTF-8: {e}"))
    };
    let Some(declared) = declared_encoding(bytes) else {
        return utf8();
    };
    // The name goes into a message: only what the XML grammar allows as a name is repeated,
    // so no text of the server reaches the terminal as an escape sequence.
    let is_name = declared.len() <= 40
        && declared.starts_with(|c: char| c.is_ascii_alphabetic())
        && declared
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !is_name {
        return Err("the answer declares an encoding that is no name".to_string());
    }
    let is = |names: &[&str]| names.iter().any(|n| declared.eq_ignore_ascii_case(n));
    if is(&["UTF-8", "UTF8"]) {
        utf8()
    } else if is(&["ISO-8859-1", "ISO_8859-1", "latin1"]) {
        // Each byte of ISO-8859-1 is the code point of its character.
        Ok(Cow::Owned(bytes.iter().map(|&b| char::from(b)).collect()))
    } else if is(&["US-ASCII", "ASCII"]) && bytes.is_ascii() {
        utf8()
    } else if is(&["US-ASCII", "ASCII"]) {
        Err(format!(
            "the answer declares the encoding {declared} and holds bytes that are not in it"
        ))
    } else {
        Err(format!(
            "the answer declares the encoding {declared}, which freemapper does not read"
        ))
    }
}

/// The encoding the XML declaration at the start of `bytes` names, if it names one.
fn declared_encoding(bytes: &[u8]) -> Option<&str> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let rest = bytes.strip_prefix(b"<?xml")?;
    let end = rest.windows(2).position(|w| w == b"?>")?;
    let declaration = std::str::from_utf8(&rest[..end]).ok()?;
    let value = declaration
        .split_once("encoding")?
        .1
        .trim_start()
        .strip_prefix('=')?
        .trim_start();
    let quote = value.chars().next().filter(|q| matches!(q, '"' | '\''))?;
    value[1..].split(quote).next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_decoded_as_the_declaration_says() {
        assert_eq!(decode("<a>\u{E4}</a>".as_bytes()).unwrap(), "<a>\u{E4}</a>");
        for declared in ["UTF-8", "utf-8", "US-ASCII"] {
            let text = format!("<?xml version='1.0' encoding='{declared}'?><a>x</a>");
            assert_eq!(decode(text.as_bytes()).unwrap(), text, "{declared}");
        }
        for declared in ["ISO-8859-1", "iso-8859-1", "latin1"] {
            let mut bytes =
                format!("<?xml version=\"1.0\" encoding=\"{declared}\"?><a>").into_bytes();
            bytes.push(0xD1);
            assert!(decode(&bytes).unwrap().ends_with("<a>\u{D1}"), "{declared}");
        }
    }

    /// The name of the encoding is text of the server and goes into a message: only what the
    /// XML grammar allows as a name is repeated, so no escape sequence reaches the terminal.
    #[test]
    fn a_declared_encoding_that_is_no_name_is_refused_and_not_repeated() {
        let text = "<?xml version=\"1.0\" encoding=\"x\u{1b}[31mred\"?><a/>";
        let error = decode(text.as_bytes()).unwrap_err();
        assert!(
            !error.contains('\u{1b}') && !error.contains("red"),
            "{error:?}"
        );
        for name in ["x".repeat(41), "8bit".to_string(), String::new()] {
            let text = format!("<?xml version=\"1.0\" encoding=\"{name}\"?><a/>");
            let error = decode(text.as_bytes()).unwrap_err();
            assert_eq!(error, "the answer declares an encoding that is no name");
        }
        // The longest name that is repeated.
        let name = "x".repeat(40);
        let text = format!("<?xml version=\"1.0\" encoding=\"{name}\"?><a/>");
        assert!(decode(text.as_bytes()).unwrap_err().contains(&name));
    }

    #[test]
    fn bytes_of_another_encoding_are_refused() {
        // No declaration: UTF-8, and a lone byte of ISO-8859-1 is none.
        assert!(decode(b"<a>\xE4</a>").unwrap_err().contains("not UTF-8"));
        let declared = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><a>\xE4</a>";
        assert!(decode(declared).unwrap_err().contains("not UTF-8"));
        // US-ASCII has no byte above 127.
        let ascii = b"<?xml version=\"1.0\" encoding=\"US-ASCII\"?><a>\xC3\xA4</a>";
        assert!(decode(ascii).unwrap_err().contains("US-ASCII"));
        for other in ["windows-1250", "UTF-16", "Shift_JIS"] {
            let text = format!("<?xml version=\"1.0\" encoding=\"{other}\"?><a/>");
            let error = decode(text.as_bytes()).unwrap_err();
            assert!(error.contains(other), "{error}");
        }
        // An encoding named in the text of the answer is no declaration.
        let text = "<a note=\"encoding='windows-1250'\">\u{E4}</a>";
        assert_eq!(decode(text.as_bytes()).unwrap(), text);
    }
}
