//! Const checks of text, shared by the controls and the description.

pub const fn starts_with(bytes: &[u8], prefix: &[u8]) -> bool {
    if bytes.len() < prefix.len() {
        return false;
    }

    let mut index = 0;

    while index < prefix.len() && bytes[index] == prefix[index] {
        index += 1;
    }

    index == prefix.len()
}

pub const fn same(left: &str, right: &str) -> bool {
    left.len() == right.len() && starts_with(left.as_bytes(), right.as_bytes())
}

/// The first character of `text` and the text after it; none for empty text.
const fn split_first_char(text: &str) -> Option<(char, &str)> {
    let bytes = text.as_bytes();
    let (width, lead) = match bytes.first() {
        None => return None,
        Some(&lead @ 0x00..=0x7F) => (1, lead),
        Some(&lead @ 0xC0..=0xDF) => (2, lead & 0x1F),
        Some(&lead @ 0xE0..=0xEF) => (3, lead & 0x0F),
        Some(&lead) => (4, lead & 0x07),
    };
    let mut code = lead as u32;
    let mut index = 1;

    while index < width {
        code = code << 6 | (bytes[index] & 0x3F) as u32;
        index += 1;
    }

    match char::from_u32(code) {
        Some(first) => Some((first, text.split_at(width).1)),
        None => None,
    }
}

/// How many characters `text` has: its bytes that start one.
pub const fn char_count(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut count = 0;

    while index < bytes.len() {
        count += (bytes[index] & 0xC0 != 0x80) as usize;
        index += 1;
    }

    count
}

/// Whether `iri` opens with a scheme: an ASCII letter, then letters, digits, `+`, `-` or `.`, then
/// `:`.
pub const fn has_scheme(iri: &[u8]) -> bool {
    let mut index = 0;

    while index < iri.len()
        && (iri[index].is_ascii_alphanumeric() || matches!(iri[index], b'+' | b'-' | b'.'))
    {
        index += 1;
    }

    index > 0 && iri[0].is_ascii_alphabetic() && index < iri.len() && iri[index] == b':'
}

/// Whether `text` holds none of the characters Turtle forbids in an IRI: whitespace, controls and
/// ``<>"{}|^`\``.
#[must_use]
pub const fn fits_iri(text: &[u8]) -> bool {
    let mut index = 0;

    while index < text.len() {
        if matches!(
            text[index],
            0..=b' ' | 0x7F | b'<' | b'>' | b'"' | b'{' | b'}' | b'|' | b'^' | b'`' | b'\\'
        ) {
            return false;
        }

        index += 1;
    }

    true
}

/// Whether `text` is an absolute IRI Turtle can write.
pub const fn is_iri(text: &[u8]) -> bool {
    has_scheme(text) && fits_iri(text)
}

/// Whether `text` is empty or only whitespace.
pub const fn is_blank(text: &str) -> bool {
    let mut rest = text;

    while let Some((first, after)) = split_first_char(rest) {
        if !first.is_whitespace() {
            return false;
        }

        rest = after;
    }

    true
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{char_count, fits_iri, has_scheme, is_blank};

    #[rstest]
    #[case("TRM", 3)]
    #[case("ÄÖÜ", 3)]
    #[case("", 0)]
    fn characters_count_code_points_not_bytes(#[case] text: &str, #[case] count: usize) {
        assert_eq!(char_count(text), count);
    }

    #[rstest]
    #[case("urn:example:gain", true)]
    #[case("https://example.com", true)]
    #[case("a+b-c.d:x", true)]
    #[case("", false)]
    #[case("gain", false)]
    #[case(":gain", false)]
    #[case("1urn:gain", false)]
    #[case("path/to:gain", false)]
    #[case("ur n:gain", false)]
    fn a_scheme_is_a_letter_then_scheme_characters_then_a_colon(
        #[case] iri: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(has_scheme(iri.as_bytes()), expected);
    }

    #[rstest]
    fn spaces_controls_and_turtle_delimiters_do_not_fit_an_iri(
        #[values(
            "a b", "a\tb", "ab\n", "a\u{7f}", "a<b", "a\"b", "a{b", "a|b", "a^b", "a`b", "a\\b"
        )]
        text: &str,
    ) {
        assert!(!fits_iri(text.as_bytes()));
    }

    #[rstest]
    fn a_letter_past_ascii_fits_an_iri() {
        assert!(fits_iri("urn:example:gäin".as_bytes()));
    }

    #[rstest]
    #[case("", true)]
    #[case(" ", true)]
    #[case("\t\n", true)]
    #[case("\u{3000}", true)]
    #[case(" \u{a0} ", true)]
    #[case("a", false)]
    #[case(" a ", false)]
    #[case("\u{3000}ä", false)]
    #[case("가", false)]
    fn only_whitespace_is_blank(#[case] text: &str, #[case] expected: bool) {
        assert_eq!(is_blank(text), expected);
    }
}
