//! Text shown for approval. Every character is visible: nothing is shortened, reordered or hidden.

/// Render request text with only printable ASCII, escaping everything else by code point.
///
/// Bidirectional controls, lookalike letters and glyphs missing from the display font would
/// otherwise let a request look different from what it asks for.
#[must_use]
pub(super) fn visible(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        if character == ' ' || character.is_ascii_graphic() {
            output.push(character);
        } else {
            output.extend(character.escape_unicode());
        }
    }
    output
}

/// Render the window's own fixed labels, which use a typographic dash.
#[must_use]
pub(super) fn label(value: &str) -> String {
    visible(&value.replace('\u{2014}', "-"))
}

/// Break ASCII text into lines of at most `columns`, preferring spaces and dropping no characters
/// other than the space at a break.
#[must_use]
pub(super) fn wrap(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    let mut lines = Vec::new();
    let mut rest = text;
    while rest.len() > columns {
        let (line, remainder) = match rest[..=columns].rfind(' ') {
            Some(space) if space > 0 => (&rest[..space], &rest[space + 1..]),
            _ => rest.split_at(columns),
        };
        lines.push(line.to_owned());
        rest = remainder;
    }
    lines.push(rest.to_owned());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deceptive_and_unprintable_characters_are_escaped_instead_of_drawn() {
        assert_eq!(visible("op://Vault/Item/field"), "op://Vault/Item/field");
        assert_eq!(visible("a\u{202e}b"), "a\\u{202e}b");
        assert_eq!(visible("p\u{430}ypal"), "p\\u{430}ypal");
        assert_eq!(visible("tab\tnul\0"), "tab\\u{9}nul\\u{0}");
        assert_eq!(
            label("Test preview \u{2014} no vault"),
            "Test preview - no vault"
        );
    }

    #[test]
    fn wrapping_keeps_every_character_within_the_width() {
        for (text, columns) in [
            ("op://Vault/a-very-long-item-name-without-spaces/field", 10),
            ("purpose with several short words", 9),
            ("exact", 5),
            ("", 4),
            ("x  double  spaces  ", 4),
        ] {
            let lines = wrap(text, columns);
            assert!(lines.iter().all(|line| line.len() <= columns), "{lines:?}");
            assert_eq!(
                lines.concat().replace(' ', ""),
                text.replace(' ', ""),
                "wrapping must not lose text"
            );
        }
    }
}
