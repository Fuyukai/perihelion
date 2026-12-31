use std::ops::Range;

use thiserror::Error;

use crate::fix::{Change, Edit, Exit, Fix};

/// Where the header has the number of segments.
const SEGMENT_COUNT: usize = 0x08;
/// Where the header says where things after the texts are. Unused ones are zero.
const PLACES: Range<usize> = 0x34..0x58;
/// Where the places of the texts are, one for each segment. Zero stands for an empty text.
const TEXT_PLACES: usize = 0x58;
const RECORD_SIZE: usize = 0x1c;
/// The part of a record that says where the segment leads.
const EXIT: Range<usize> = 0x10..0x1a;
/// In that part, the script to jump to, the one to call, and what to do.
const JUMP_GROUP: Range<usize> = 0..2;
const CALL_GROUP: Range<usize> = 2..4;
const FLAGS: usize = 9;
const FLAG_RETURN: u8 = 0x02;
const FLAG_JUMP: u8 = 0x04;
/// In a record, the numbers of the conditions, which start at one. Zero stands for none.
const CONDITIONS: Range<usize> = 8..16;
const CONDITION_SIZE: usize = 0x10;
/// Stands for no script.
const NO_GROUP: u16 = 0xffff;

/// Why a fix cannot be applied.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum Problem {
    /// The script file has no such segment, or is damaged.
    #[error("there is no segment {0:#05x} +{1}")]
    Missing(u16, usize),
    /// The segment is not the one that the fix was made for.
    #[error("{group:#05x} +{position} is {found:08x}, which this fix does not know")]
    Different {
        /// Number of the script.
        group: u16,
        /// Position of the segment in the script.
        position: usize,
        /// Checksum of the segment.
        found: u32,
    },
    /// The code to replace is not there, or it is unclear which one is meant.
    #[error("{0:#05x} +{1} has {2} codes like the one to replace")]
    Unclear(u16, usize, usize),
    /// The segment does not call the script that the fix says.
    #[error("{0:#05x} +{1} does not call {2:#05x}")]
    NoCall(u16, usize, u16),
    /// The segment has no branch with the condition to replace, or several.
    #[error("{0:#05x} +{1} has {2} conditions like the one to replace")]
    UnclearCondition(u16, usize, usize),
    /// An earlier fix has changed the same code, call, or condition.
    #[error("another fix changes the same thing in {0:#05x} +{1}")]
    Taken(u16, usize),
}

/// Applies fixes to a script file.
///
/// All of them refer to the original, so several can change the same segment.
#[derive(Debug)]
pub struct Patcher<'script> {
    original: &'script [u8],
    splices: Vec<Splice>,
}

/// Bytes of the original, and what takes their place.
#[derive(Debug)]
struct Splice {
    range: Range<usize>,
    new: Vec<u8>,
}

impl<'script> Patcher<'script> {
    /// Starts with the script file of the game.
    pub const fn new(original: &'script [u8]) -> Self {
        Self {
            original,
            splices: Vec::new(),
        }
    }

    /// Adds a fix, or nothing of it if a part does not fit.
    pub fn add(&mut self, fix: &Fix) -> Result<(), Problem> {
        let mut splices = Vec::new();
        for change in &fix.changes {
            splices.extend(self.splices(change)?);
        }

        self.splices.extend(splices);
        Ok(())
    }

    /// Returns the script file with all fixes.
    pub fn finish(mut self) -> Vec<u8> {
        self.splices.sort_by_key(|splice| splice.range.start);

        // From the end, so that the places of the others stay as they are.
        let mut data = self.original.to_vec();
        for Splice { range, new } in self.splices.into_iter().rev() {
            let (start, old_size, new_size) = (range.start, range.len(), new.len());
            data.splice(range, new);
            move_places(&mut data, start, old_size, new_size);
        }
        data
    }

    fn splices(&self, change: &Change) -> Result<Vec<Splice>, Problem> {
        let Change {
            group, position, ..
        } = *change;
        let (text, record) = self
            .segment(group, position)
            .ok_or(Problem::Missing(group, position))?;

        let source = &self.original[text.clone()];
        let exit = record.start + EXIT.start..record.start + EXIT.end;
        let conditions = self.conditions(&self.original[record.clone()]);
        let found = checksum([source, &self.original[record]]);
        if !change.checksums.contains(&found) {
            return Err(Problem::Different {
                group,
                position,
                found,
            });
        }

        let splice = |edit: &Edit| {
            let splice = match edit {
                Edit::Code { old, new } => {
                    let places: Vec<_> = source
                        .windows(old.len())
                        .enumerate()
                        .filter(|(_, code)| code == old)
                        .map(|(place, _)| text.start + place)
                        .collect();
                    let [place] = places[..] else {
                        return Err(Problem::Unclear(group, position, places.len()));
                    };

                    Splice {
                        range: place..place + old.len(),
                        new: new.clone(),
                    }
                }
                Edit::Call { old, new } => Splice {
                    range: exit.clone(),
                    new: replace_call(&self.original[exit.clone()], *old, *new)
                        .ok_or(Problem::NoCall(group, position, *old))?,
                },
                Edit::Condition { old, new } => {
                    let old = old.encode();
                    let places = conditions
                        .iter()
                        .filter(|place| self.original.get((*place).clone()) == Some(&old));
                    let places: Vec<_> = places.collect();
                    let [place] = places[..] else {
                        return Err(Problem::UnclearCondition(group, position, places.len()));
                    };

                    Splice {
                        range: place.clone(),
                        new: new.encode().to_vec(),
                    }
                }
            };

            let range = &splice.range;
            let overlaps =
                |other: &Splice| other.range.start < range.end && range.start < other.range.end;
            if self.splices.iter().any(overlaps) {
                return Err(Problem::Taken(group, position));
            }
            Ok(splice)
        };
        change.edits.iter().map(splice).collect()
    }

    /// Returns where the conditions of a segment are, from its record.
    fn conditions(&self, record: &[u8]) -> Vec<Range<usize>> {
        let count = number(self.original, SEGMENT_COUNT).unwrap_or_default();
        let first = TEXT_PLACES + count * (4 + RECORD_SIZE);
        record[CONDITIONS]
            .as_chunks()
            .0
            .iter()
            .filter_map(|id| usize::from(u16::from_le_bytes(*id)).checked_sub(1))
            .map(|id| first + id * CONDITION_SIZE..first + (id + 1) * CONDITION_SIZE)
            .collect()
    }

    /// Finds the text and the record of a segment.
    fn segment(&self, group: u16, position: usize) -> Option<(Range<usize>, Range<usize>)> {
        let count = number(self.original, SEGMENT_COUNT)?;
        let first = TEXT_PLACES + count * 4;
        let records = self.original.get(first..)?;
        let records = records.get(..count * RECORD_SIZE)?;

        // The last segment only marks the end.
        let (id, _) = records
            .as_chunks::<RECORD_SIZE>()
            .0
            .iter()
            .enumerate()
            .take(count.checked_sub(1)?)
            .filter(|(_, record)| record.starts_with(&group.to_le_bytes()))
            .nth(position)?;
        let record = first + id * RECORD_SIZE..first + (id + 1) * RECORD_SIZE;

        let start = number(self.original, TEXT_PLACES + id * 4)?;
        if start == 0 {
            return Some((0..0, record));
        }
        let text = self.original.get(start..)?;
        let size = text.iter().position(|byte| *byte == 0)?;
        Some((start..start + size, record))
    }
}

/// Returns the exit of a segment with something else in place of its call.
fn replace_call(exit: &[u8], old: u16, new: Exit) -> Option<Vec<u8>> {
    if exit[FLAGS] != 0 || exit[CALL_GROUP] != old.to_le_bytes() {
        return None;
    }

    let mut exit = exit.to_vec();
    exit[CALL_GROUP].copy_from_slice(&NO_GROUP.to_le_bytes());
    match new {
        Exit::Jump(group) => {
            exit[JUMP_GROUP].copy_from_slice(&group.to_le_bytes());
            exit[FLAGS] = FLAG_JUMP;
        }
        Exit::Return => exit[FLAGS] = FLAG_RETURN,
    }
    Some(exit)
}

/// Corrects the places of what comes after bytes that have another size now.
fn move_places(data: &mut [u8], start: usize, old_size: usize, new_size: usize) {
    let count = number(data, SEGMENT_COUNT).unwrap_or_default();
    let texts = TEXT_PLACES..TEXT_PLACES + count * 4;

    for at in PLACES.chain(texts).step_by(4) {
        let Some(place) = number(data, at).filter(|place| *place > start) else {
            continue;
        };
        let place = place - old_size + new_size;
        data[at..at + 4].copy_from_slice(&(place as u32).to_le_bytes());
    }
}

fn number(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes) as usize)
}

/// Returns a number that tells segments apart, by the hash function FNV-1a.
fn checksum(parts: [&[u8]; 2]) -> u32 {
    const START: u32 = 0x811c_9dc5;
    const FACTOR: u32 = 0x0100_0193;

    parts.into_iter().flatten().fold(START, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(FACTOR)
    })
}

#[cfg(test)]
mod tests {
    use super::{Patcher, Problem, TEXT_PLACES, checksum, number};
    use crate::Fix;

    /// A file with one script of two segments, and the end after them.
    fn script(texts: [&[u8]; 2]) -> Vec<u8> {
        let mut data = vec![0; TEXT_PLACES];
        data[8] = 3;
        let start = TEXT_PLACES + 3 * 4 + 3 * 0x1c;
        for place in [start, start + texts[0].len() + 1, 0] {
            data.extend((place as u32).to_le_bytes());
        }
        data.extend([0; 3 * 0x1c]);
        for text in texts {
            data.extend(text);
            data.push(0);
        }
        let end = data.len() as u32;
        data[0x34..0x38].copy_from_slice(&end.to_le_bytes());
        data.extend(b"end");
        data
    }

    fn fix(position: usize, text: &[u8], edit: &str) -> Fix {
        let sum = checksum([text, &[0; 0x1c]]);
        let text = format!("Title\n0x000 +{position} is {sum:08x}\n{edit}\n");
        Fix::read("test", &text).unwrap()
    }

    #[test]
    fn everything_behind_a_change_moves() {
        let texts: [&[u8]; 2] = [b"a[\\b]c[\\d]", b"e[\\f]"];
        let original = script(texts);

        let mut patcher = Patcher::new(&original);
        let edits = [
            (0, "- code \"d\"\n+ code \"long\""),
            (1, "- code \"f\""),
            (0, "- code \"b\"\n+ code \"x\""),
        ];
        for (position, edit) in edits {
            patcher.add(&fix(position, texts[position], edit)).unwrap();
        }

        let fixed = patcher.finish();
        assert_eq!(fixed, script([b"a[\\x]c[\\long]", b"e"]));
        let end = number(&fixed, 0x34).unwrap();
        assert_eq!(&fixed[end..], b"end");
    }

    #[test]
    fn calls_become_jumps_or_returns() {
        // Both segments of this script call script 0, and their branches start at 0x14.
        let mut original = script([b"a", b"b"]);
        for id in 0..2 {
            let record = TEXT_PLACES + 3 * 4 + id * 0x1c;
            original[record + 0x14] = 7;
        }

        let mut patcher = Patcher::new(&original);
        let mut record = [0; 0x1c];
        record[0x14] = 7;
        for (position, text, exit) in [(0, b"a", "jump 0x102"), (1, b"b", "return")] {
            let sum = checksum([text, &record]);
            let text = format!("Title\n0x000 +{position} is {sum:08x}\n- call 0x000\n+ {exit}\n");
            let fix = Fix::read("test", &text).unwrap();
            patcher.add(&fix).unwrap();
            assert_eq!(patcher.add(&fix), Err(Problem::Taken(0, position)));
        }

        let fixed = patcher.finish();
        let exits = [0, 1].map(|id| {
            let record = TEXT_PLACES + 3 * 4 + id * 0x1c;
            fixed[record + 0x10..record + 0x1a].to_vec()
        });
        assert_eq!(exits[0], [2, 1, 0xff, 0xff, 7, 0, 0, 0, 0, 4]);
        assert_eq!(exits[1], [0, 0, 0xff, 0xff, 7, 0, 0, 0, 0, 2]);
    }

    #[test]
    fn conditions_are_replaced_where_they_are() {
        // The first segment uses the second of two equal conditions, which come after the records.
        let mut original = script([b"a", b"b"]);
        let record = TEXT_PLACES + 3 * 4;
        let conditions = record + 3 * 0x1c;
        original[record + 8] = 2;
        let condition = [7, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0];
        original.splice(conditions..conditions, [condition, condition].concat());
        for at in [0x34, TEXT_PLACES, TEXT_PLACES + 4] {
            original[at] += 0x20;
        }

        let sum = checksum([b"a", &original[record..record + 0x1c]]);
        let text = format!("Title\n0x000 +0 is {sum:08x}\n- if 7 <= 8\n+ if 7 < 8\n");
        let fix = Fix::read("test", &text).unwrap();
        let mut patcher = Patcher::new(&original);
        patcher.add(&fix).unwrap();
        assert_eq!(patcher.add(&fix), Err(Problem::Taken(0, 0)));

        let mut expected = original.clone();
        expected[conditions + 0x10 + 12] = 5;
        assert_eq!(patcher.finish(), expected);

        let other = Fix::read("test", &text.replace("7 <= 8", "7 >= 8")).unwrap();
        assert_eq!(
            Patcher::new(&original).add(&other),
            Err(Problem::UnclearCondition(0, 0, 0))
        );
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        let text = b"[\\a][\\b][\\b]";
        let original = script([text, b""]);
        let mut patcher = Patcher::new(&original);
        let once = fix(0, text, "- code \"a\"");

        patcher.add(&once).unwrap();
        assert_eq!(patcher.add(&once), Err(Problem::Taken(0, 0)));

        let twice = fix(0, text, "- code \"b\"");
        assert_eq!(patcher.add(&twice), Err(Problem::Unclear(0, 0, 2)));

        let other = fix(0, b"another text", "- code \"a\"");
        assert!(matches!(
            patcher.add(&other),
            Err(Problem::Different { .. })
        ));
        assert_eq!(patcher.add(&fix(7, text, "")), Err(Problem::Missing(0, 7)));
    }
}
