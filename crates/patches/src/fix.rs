use perihelion_script::{Comparison, Condition, Join, Operand, Relation};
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

/// Something in a segment, and what takes its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// A code in the text.
    Code {
        /// The code as it is in the original.
        old: Vec<u8>,
        /// The codes that replace it, if any.
        new: Vec<u8>,
    },
    /// The call of another script at the end of the segment.
    Call {
        /// Number of the script that the original calls.
        old: u16,
        /// What the segment does instead.
        new: Exit,
    },
    /// The condition of a branch.
    Condition {
        /// The condition as it is in the original.
        old: Condition,
        /// The condition that replaces it.
        new: Condition,
    },
    /// The only branch of the segment, which has no condition.
    Branch {
        /// Position of the segment where the original goes on.
        old: u8,
        /// The branches that replace it.
        new: Choice,
    },
    /// Where one of the branches leads, whatever its condition.
    Target {
        /// Position of the segment where the original goes on.
        old: u8,
        /// Position of the segment that replaces it.
        new: u8,
    },
}

/// Two ways to go on after a segment, by their positions in the script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// Decides which way to take.
    pub condition: Condition,
    /// Where to go on if the condition holds.
    pub then: u8,
    /// Where to go on otherwise.
    pub otherwise: u8,
}

/// The first line of an edit whose second line has to follow.
enum Half {
    Call(u16),
    Condition(Condition),
    Branch(u8),
}

/// What a segment can do in place of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// Calls another script instead, and goes on as before.
    Call(u16),
    /// Carries on with another script, which does not come back.
    Jump(u16),
    /// Goes back to the script that called this one.
    Return,
}

impl Fix {
    /// Reads the text of a fix.
    pub fn read(name: &str, text: &str) -> Result<Self, Mistake> {
        let mut changes: Vec<Change> = Vec::new();
        let mut half = None;

        for (number, line) in text.lines().enumerate() {
            let mistake = |message: &str| Mistake {
                name: name.to_owned(),
                line: number + 1,
                message: message.to_owned(),
            };

            if line.starts_with("0x") && half.is_none() {
                let change = read_place(line);
                changes
                    .push(change.ok_or_else(|| mistake("expected 0xGROUP +SEGMENT is CHECKSUM"))?);
                continue;
            }

            // What comes before the first place explains the fix.
            let Some(change) = changes.last_mut().filter(|_| !line.is_empty()) else {
                continue;
            };

            // These edits have exactly two lines, so the first one waits for the second.
            if let Some(half) = half.take() {
                let edit = line.strip_prefix("+ ").and_then(|new| complete(half, new));
                let edit = edit.ok_or_else(|| mistake("this cannot replace the line before it"))?;
                change.edits.push(edit);
                continue;
            }
            if let Some(group) = line.strip_prefix("- call ") {
                let group = read_group(group);
                half = Some(Half::Call(
                    group.ok_or_else(|| mistake("expected - call 0xGROUP"))?,
                ));
                continue;
            }
            if let Some(condition) = line.strip_prefix("- if ") {
                let condition = read_condition(condition);
                half = Some(Half::Condition(
                    condition.ok_or_else(|| mistake("expected - if NUMBER == NUMBER"))?,
                ));
                continue;
            }
            if let Some(position) = line.strip_prefix("- go ") {
                let position = read_position(position);
                half = Some(Half::Branch(
                    position.ok_or_else(|| mistake("expected - go +SEGMENT"))?,
                ));
                continue;
            }

            let (sign, code) = line.split_at_checked(2).unwrap_or((line, ""));
            let code =
                read_code(code).ok_or_else(|| mistake("expected - or +, and code \"...\""))?;
            match sign {
                "- " => change.edits.push(Edit::Code {
                    old: code,
                    new: Vec::new(),
                }),
                "+ " => {
                    let Some(Edit::Code { new, .. }) = change.edits.last_mut() else {
                        return Err(mistake("there is nothing that this replaces"));
                    };
                    new.extend(code);
                }
                _ => return Err(mistake("expected - or +")),
            }
        }

        if half.is_some() {
            return Err(Mistake {
                name: name.to_owned(),
                line: text.lines().count(),
                message: "nothing replaces this".to_owned(),
            });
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
        group: read_group(group)?,
        position: position.parse().ok()?,
        checksums: checksums.collect::<Option<_>>()?,
        edits: Vec::new(),
    })
}

/// Reads the number of a script, such as `0x237`.
fn read_group(text: &str) -> Option<u16> {
    u16::from_str_radix(text.strip_prefix("0x")?, 16).ok()
}

/// Reads the second line of an edit.
fn complete(half: Half, new: &str) -> Option<Edit> {
    Some(match half {
        Half::Call(old) => Edit::Call {
            old,
            new: read_exit(new)?,
        },
        Half::Condition(old) => Edit::Condition {
            old,
            new: read_condition(new.strip_prefix("if ")?)?,
        },
        Half::Branch(old) => match read_choice(new) {
            Some(new) => Edit::Branch { old, new },
            None => Edit::Target {
                old,
                new: read_position(new.strip_prefix("go ")?)?,
            },
        },
    })
}

/// Reads `go +11 if 713 == -1 else +12`.
fn read_choice(text: &str) -> Option<Choice> {
    let (then, rest) = text.strip_prefix("go ")?.split_once(" if ")?;
    let (condition, otherwise) = rest.split_once(" else ")?;

    Some(Choice {
        condition: read_condition(condition)?,
        then: read_position(then)?,
        otherwise: read_position(otherwise)?,
    })
}

/// Reads the position of a segment in its script, such as `+11`.
fn read_position(text: &str) -> Option<u8> {
    text.strip_prefix('+')?.parse().ok()
}

/// Reads `824 == -1 && 825 < -501`, with up to three comparisons. The numbers are those of the script file, so
/// negative ones stand for fixed values: `-501` is 500.
fn read_condition(text: &str) -> Option<Condition> {
    let words: Vec<_> = text.split(' ').collect();
    let comparisons = words.chunks(4).map(|words| {
        let (words, join) = match words {
            [words @ .., "&&"] => (words, Join::And),
            [words @ .., "||"] => (words, Join::Or),
            words => (words, Join::Last),
        };
        let [left, relation, right] = words else {
            return None;
        };

        Some(Comparison {
            left: read_operand(left)?,
            relation: match *relation {
                "==" => Relation::Equal,
                "!=" => Relation::NotEqual,
                ">=" => Relation::AtLeast,
                "<=" => Relation::AtMost,
                ">" => Relation::Greater,
                "<" => Relation::Less,
                _ => return None,
            },
            right: read_operand(right)?,
            join,
        })
    });

    let comparisons = comparisons.collect::<Option<Vec<_>>>()?;
    let ends = comparisons.last()?.join == Join::Last;
    (ends && comparisons.len() <= 3).then_some(Condition { comparisons })
}

fn read_operand(text: &str) -> Option<Operand> {
    let number: i16 = text.parse().ok()?;
    Some(Operand::from(i32::from(number)))
}

/// Reads `call 0x237`, `jump 0x237`, or `return`.
fn read_exit(text: &str) -> Option<Exit> {
    if text == "return" {
        return Some(Exit::Return);
    }
    let (kind, group) = text.split_once(' ')?;
    let group = read_group(group)?;
    match kind {
        "call" => Some(Exit::Call(group)),
        "jump" => Some(Exit::Jump(group)),
        _ => None,
    }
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
    use super::{Choice, Edit, Exit, Fix};

    #[test]
    fn codes_replace_the_one_before_them() {
        let text = "Title\n\nWhy.\n\n0x1f +2 is 1a or 2b\n- code \"a,\\x81h\"\n+ code \"b\"\n+ code \"c\"\n";
        let fix = Fix::read("test", text).unwrap();

        let [change] = &fix.changes[..] else {
            panic!("{fix:?}");
        };
        assert_eq!((change.group, change.position), (0x1f, 2));
        assert_eq!(change.checksums, [0x1a, 0x2b]);
        let edit = Edit::Code {
            old: b"[\\a,\x81h]".to_vec(),
            new: b"[\\b][\\c]".to_vec(),
        };
        assert_eq!(change.edits, [edit]);
    }

    #[test]
    fn calls_become_jumps_or_returns() {
        let text = "Title\n0x1f +2 is 1a\n- call 0x20\n+ jump 0x21\n\n0x1f +3 is 2b\n- call 0x22\n+ return\n";
        let fix = Fix::read("test", text).unwrap();

        let edits: Vec<_> = fix
            .changes
            .iter()
            .flat_map(|change| &change.edits)
            .collect();
        let jump = Edit::Call {
            old: 0x20,
            new: Exit::Jump(0x21),
        };
        let back = Edit::Call {
            old: 0x22,
            new: Exit::Return,
        };
        assert_eq!(edits, [&jump, &back]);
        assert!(Fix::read("test", "Title\n0x1f +2 is 1a\n- call 0x20\n").is_err());
    }

    #[test]
    fn conditions_use_the_numbers_of_the_file() {
        let text = "Title\n0x1f +2 is 1a\n- if 7 <= -501\n+ if 7 < -501 && 8 != 9\n";
        let fix = Fix::read("test", text).unwrap();

        let [Edit::Condition { old, new }] = &fix.changes[0].edits[..] else {
            panic!("{fix:?}");
        };
        let old_bytes = [7, 0, 0x0b, 0xfe, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0];
        let new_bytes = [7, 0, 0x0b, 0xfe, 8, 0, 9, 0, 0, 0, 0, 0, 0x25, 1, 0, 0];
        assert_eq!(old.encode(), old_bytes);
        assert_eq!(new.encode(), new_bytes);

        for wrong in ["7 = 8", "7 == 8 &&", "7 == 8 9 == 10", ""] {
            assert!(super::read_condition(wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn branches_get_a_condition() {
        let text = "Title
0x1f +2 is 1a
- go +11
+ go +11 if 7 == -1 else +12
";
        let fix = Fix::read("test", text).unwrap();

        let choice = Choice {
            condition: super::read_condition("7 == -1").unwrap(),
            then: 11,
            otherwise: 12,
        };
        let edit = Edit::Branch {
            old: 11,
            new: choice,
        };
        assert_eq!(fix.changes[0].edits, [edit]);
    }

    #[test]
    fn calls_and_branches_get_another_target() {
        let text = "Title\n0x1f +2 is 1a\n- call 0x20\n+ call 0x21\n- go +11\n+ go +12\n";
        let fix = Fix::read("test", text).unwrap();

        let call = Edit::Call {
            old: 0x20,
            new: Exit::Call(0x21),
        };
        let target = Edit::Target { old: 11, new: 12 };
        assert_eq!(fix.changes[0].edits, [call, target]);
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
