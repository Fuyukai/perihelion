/// Pairs of characters that belong together.
const PAIRS: [&str; 11] = [
    "==", "!=", ">=", "<=", "||", "&&", "+=", "-=", "*=", "/=", "%=",
];

/// Splits a line into words, numbers, and symbols. A minus sign belongs to a number right after it.
pub fn tokens(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = line.trim_start();

    while let Some(first) = rest.chars().next() {
        let after = &rest[first.len_utf8()..];
        let is_sign = first == '-' && after.starts_with(|next: char| next.is_ascii_digit());

        let length = if is_word(first) || is_sign || matches!(first, '$' | '#') {
            let end = after.find(|next| !is_word(next)).unwrap_or(after.len());
            first.len_utf8() + end
        } else if PAIRS.iter().any(|pair| rest.starts_with(pair)) {
            2
        } else {
            first.len_utf8()
        };

        let (token, after) = rest.split_at(length);
        found.push(token);
        rest = after.trim_start();
    }

    found
}

const fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// Reads a number, in decimal or with a prefix in hexadecimal.
pub fn number(token: &str) -> Option<u16> {
    match token.strip_prefix("0x") {
        Some(digits) => u16::from_str_radix(digits, 16).ok(),
        None => token.parse().ok(),
    }
}

/// Splits a line from the comment at its end.
pub fn without_comment(line: &str) -> &str {
    let mut is_quoted = false;
    for (position, character) in line.char_indices() {
        if character == '"' {
            is_quoted = !is_quoted;
        }
        if !is_quoted && line[position..].starts_with("//") {
            return line[..position].trim();
        }
    }
    line.trim()
}

/// Returns the comment of a line, without its sign.
pub fn comment(line: &str) -> Option<&str> {
    let content = without_comment(line);
    let start = line.len() - line.trim_start().len();
    let rest = line[start + content.len()..].trim_start();
    rest.strip_prefix("//").map(str::trim)
}

/// Splits a line into what is between quotation marks and what is not, which takes turns.
pub fn quoted(line: &str) -> Vec<&str> {
    line.split('"').map(str::trim).collect()
}
