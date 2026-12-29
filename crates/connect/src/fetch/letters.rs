//! How the letters of a page are written.

/// The two ways that are read. Together they are nearly all of the web.
#[derive(Clone, Copy)]
enum Letters {
    Utf8,
    /// The older way of western Europe, one byte for each letter.
    Western,
}

/// How far into a page browsers look for the name of its letters.
const START: usize = 1024;

/// What windows-1252 has where ISO 8859-1 has nothing to print, from 0x80 on.
const WESTERN: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// Reads a page. `said` is what the site says beside the kind of the answer, such as "charset=utf-8". Nothing
/// when the letters are not known or not read here, because wrong letters would look like a mistake of the site.
pub(super) fn read(said: &str, bytes: &[u8]) -> Option<String> {
    let marked = bytes.strip_prefix(b"\xef\xbb\xbf");
    let letters = if marked.is_some() {
        Letters::Utf8
    } else if let Some(name) = name_in(said) {
        named(&name)?
    } else {
        // What stands in the page may be a remark, or about something else. Other letters are almost never
        // UTF-8 by chance, so what is, is read as that.
        match name_in_page(bytes).as_deref().map(named) {
            Some(None) => return None,
            Some(Some(Letters::Western)) if std::str::from_utf8(bytes).is_err() => Letters::Western,
            Some(Some(_)) => Letters::Utf8,
            None => {
                std::str::from_utf8(bytes).ok()?;
                Letters::Utf8
            }
        }
    };
    let bytes = marked.unwrap_or(bytes);
    let text: String = match letters {
        Letters::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        Letters::Western => bytes.iter().map(western).collect(),
    };
    // No page has it, and the database takes no text with it.
    Some(text.replace('\0', "\u{fffd}"))
}

fn named(name: &str) -> Option<Letters> {
    match name {
        "utf-8" | "utf8" => Some(Letters::Utf8),
        "windows-1252" | "cp1252" | "iso-8859-1" | "latin1" | "us-ascii" | "ascii" => {
            Some(Letters::Western)
        }
        _ => None,
    }
}

/// The name that a page gives at its start, as in `<meta charset="utf-8">`.
fn name_in_page(bytes: &[u8]) -> Option<String> {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(START)]).to_ascii_lowercase();
    let tags = start.split("<meta").skip(1);
    // A tag that is cut off could give half a name.
    tags.filter_map(|tag| tag.split_once('>'))
        .find_map(|(tag, _)| name_in(tag))
}

/// What follows "charset=".
fn name_in(text: &str) -> Option<String> {
    let text = text.to_ascii_lowercase();
    let (_, after) = text.split_once("charset")?;
    let after = after.trim_start().strip_prefix('=')?.trim_start();
    let after = after.trim_start_matches(['"', '\'']);
    let name = after.split(|one: char| !(one.is_ascii_alphanumeric() || "-_".contains(one)));
    name.map(str::to_owned)
        .next()
        .filter(|name| !name.is_empty())
}

fn western(byte: &u8) -> char {
    let special = byte.checked_sub(0x80).map(usize::from);
    let special = special.and_then(|at| WESTERN.get(at));
    special.copied().unwrap_or(char::from(*byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_reads_the_letters_of_the_web() {
        for (said, bytes, text) in [
            ("charset=UTF-8", "Café €5".as_bytes(), Some("Café €5")),
            (" charset=\"utf-8\"; a=b", "é".as_bytes(), Some("é")),
            ("", "é".as_bytes(), Some("é")),
            // One wrong byte does not spoil the others.
            ("charset=utf-8", b"\xc3\xa9 \xff", Some("é \u{fffd}")),
            (
                "a=b; Charset=ISO-8859-1",
                b"Caf\xe9 \x805 \x9f\xa0\x7f",
                Some("Café €5 Ÿ\u{a0}\u{7f}"),
            ),
            ("charset=windows-1252", "é".as_bytes(), Some("Ã©")),
            // The mark at the start is worth more than what the site says, and is no letter.
            ("charset=latin1", b"\xef\xbb\xbf\xc3\xa9", Some("é")),
            ("charset=utf-8", b"a\0b", Some("a\u{fffd}b")),
            // The page itself says it.
            (
                "",
                b"<META charset = 'latin1'>\xe9",
                Some("<META charset = 'latin1'>é"),
            ),
            (
                "",
                b"<meta name=a><meta content=\"text/html; charset=latin1\">\xe9",
                Some("<meta name=a><meta content=\"text/html; charset=latin1\">é"),
            ),
            ("", b"<meta charset=\"shift_jis\">a", None),
            ("", b"<p>charset=shift_jis", Some("<p>charset=shift_jis")),
            (
                "",
                b"<meta name=a>charset=shift_jis",
                Some("<meta name=a>charset=shift_jis"),
            ),
            // Nobody says it, and it is not the way of today.
            ("", b"Caf\xe9", None),
            ("charset=utf-16", b"a", None),
            ("", b"\xff\xfeh\0i\0", None),
        ] {
            assert_eq!(read(said, bytes).as_deref(), text, "{said} {bytes:?}");
        }
        let old = "<!-- <meta charset=latin1> --><meta charset=utf-8>é";
        assert_eq!(read("", old.as_bytes()).as_deref(), Some(old));
        let cut = format!("{}<meta charset=utf-8>é", "a".repeat(START - 17));
        assert_eq!(read("", cut.as_bytes()), Some(cut));
        let late = format!("{}<meta charset=shift_jis>", "a".repeat(START));
        assert_eq!(read("", late.as_bytes()), Some(late));
    }
}
