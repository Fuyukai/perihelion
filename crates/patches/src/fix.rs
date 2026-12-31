use thiserror::Error;

/// An error in the text of a fix.
#[derive(Debug, Error)]
#[error("{name}, line {line}: {message}")]
pub struct Mistake {
    name: String,
    line: usize,
    message: String,
}

/// A fix for one bug.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    /// The name of its file.
    pub name: String,
    /// What it does, in a few words.
    pub title: String,
    /// What it changes, by segment.
    pub(crate) changes: Vec<Change>,
}

/// What a fix changes in a segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Number of the script.
    pub group: u16,
    /// Position of the segment in the script.
    pub position: usize,
    /// Checksums of the segment in the versions of the game that the fix is for.
    pub checksums: Vec<u32>,
    /// What to replace.
    pub edits: Vec<Edit>,
}

/// A code in a segment, and what takes its place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edit {
    /// The code as it is in the original.
    pub old: Vec<u8>,
    /// The codes that replace it, if any.
    pub new: Vec<u8>,
}

impl Fix {
    /// Reads the text of a fix.
    pub fn read(name: &str, text: &str) -> Result<Self, Mistake> {
        let mut changes: Vec<Change> = Vec::new();

        for (number, line) in text.lines().enumerate() {
            let mistake = |message: &str| Mistake {
                name: name.to_owned(),
                line: number + 1,
                message: message.to_owned(),
            };

            if line.starts_with("0x") {
                let change = read_place(line);
                changes
                    .push(change.ok_or_else(|| mistake("expected 0xGROUP +SEGMENT is CHECKSUM"))?);
                continue;
            }

            // What comes before the first place explains the fix.
            let Some(change) = changes.last_mut().filter(|_| !line.is_empty()) else {
                continue;
            };
            let (sign, code) = line.split_at_checked(2).unwrap_or((line, ""));
            let code =
                read_code(code).ok_or_else(|| mistake("expected - or +, and code \"...\""))?;
            match sign {
                "- " => change.edits.push(Edit {
                    old: code,
                    new: Vec::new(),
                }),
                "+ " => {
                    let edit = change.edits.last_mut();
                    let edit =
                        edit.ok_or_else(|| mistake("there is nothing that this replaces"))?;
                    edit.new.extend(code);
                }
                _ => return Err(mistake("expected - or +")),
            }
        }

        Ok(Self {
            name: name.to_owned(),
            title: text.lines().next().unwrap_or_default().to_owned(),
            changes,
        })
    }
}

/// Reads `0x237 +15 is 0123abcd or 4567cdef`.
fn read_place(line: &str) -> Option<Change> {
    let (place, checksums) = line.split_once(" is ")?;
    let (group, position) = place.split_once(" +")?;
    let checksums = checksums
        .split(" or ")
        .map(|checksum| u32::from_str_radix(checksum, 16).ok());

    Some(Change {
        group: u16::from_str_radix(group.strip_prefix("0x")?, 16).ok()?,
        position: position.parse().ok()?,
        checksums: checksums.collect::<Option<_>>()?,
        edits: Vec::new(),
    })
}

/// Reads `code "..."`, as the source of the scripts has it. Bytes that are no letters are written as `\x81`.
fn read_code(text: &str) -> Option<Vec<u8>> {
    let text = text.strip_prefix("code \"")?.strip_suffix('"')?;
    let mut parts = text.split("\\x");

    let mut code = b"[\\".to_vec();
    code.extend(parts.next()?.bytes());
    for part in parts {
        let (byte, rest) = part.split_at_checked(2)?;
        code.push(u8::from_str_radix(byte, 16).ok()?);
        code.extend(rest.bytes());
    }
    code.push(b']');
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::{Edit, Fix};

    #[test]
    fn codes_replace_the_one_before_them() {
        let text = "Title\n\nWhy.\n\n0x1f +2 is 1a or 2b\n- code \"a,\\x81h\"\n+ code \"b\"\n+ code \"c\"\n";
        let fix = Fix::read("test", text).unwrap();

        let [change] = &fix.changes[..] else {
            panic!("{fix:?}");
        };
        assert_eq!((change.group, change.position), (0x1f, 2));
        assert_eq!(change.checksums, [0x1a, 0x2b]);
        let edit = Edit {
            old: b"[\\a,\x81h]".to_vec(),
            new: b"[\\b][\\c]".to_vec(),
        };
        assert_eq!(change.edits, [edit]);
    }

    #[test]
    fn mistakes_name_their_line() {
        let mistake = Fix::read("test", "Title\n\n0x1f +2 is 1a\n+ code \"b\"\n").unwrap_err();
        assert_eq!(
            mistake.to_string(),
            "test, line 4: there is nothing that this replaces"
        );
    }
}
