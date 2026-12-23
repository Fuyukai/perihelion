use std::fmt::Write;

/// Converts the game's two-byte dialogue glyphs to readable text.
///
/// Inline commands are kept as they are. Glyphs without a known character are
/// written as their hexadecimal code in braces.
pub fn decode_text(source: &[u8]) -> String {
    let mut output = String::new();
    let mut bytes = source.iter().copied();

    while let Some(byte) = bytes.next() {
        if byte != 0x80 {
            output.push(char::from(byte));
            continue;
        }

        let Some(glyph) = bytes.next() else { break };
        match glyph_character(glyph) {
            Some(character) => output.push(character),
            None => write!(output, "{{{glyph:02x}}}").expect("writing to a string cannot fail"),
        }
    }

    output
}

const fn glyph_character(glyph: u8) -> Option<char> {
    match glyph {
        0x01 => Some(' '),
        0x17..=0x49 if glyph % 2 == 1 => Some((b'A' + (glyph - 0x17) / 2) as char),
        0x4b..=0x7d if glyph % 2 == 1 => Some((b'a' + (glyph - 0x4b) / 2) as char),
        0x8b => Some('.'),
        0x8d => Some(','),
        0x99 => Some('\''),
        _ => None,
    }
}
