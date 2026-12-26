use std::ops::Range;

use thiserror::Error;

use crate::{
    Command, Labels, Operand, ScriptFault, ScriptState, Variable, VariableKind, labels::LabelCounts,
};

const HEADER_COUNTS: usize = 0x08;
const HEADER_GRAPHICS_COUNT: usize = 0x30;
const TEXT_OFFSETS: usize = 0x58;
const SEGMENT_SIZE: usize = 0x1c;
const CONDITION_SIZE: usize = 0x10;
const GRAPHICS_SIZE: usize = 0x16c;
const VARIABLE_SIZE: usize = 4;

const FLAG_RETURN: u8 = 0x02;
const FLAG_JUMP: u8 = 0x04;
const FLAG_SCENE: u8 = 0x08;
const FLAG_SPECIAL_SCENE: u8 = 0x10;

/// An error raised while reading a script file.
#[derive(Debug, Error)]
pub enum ScriptError {
    /// The file does not start with the script signature.
    #[error("not a script file")]
    BadMagic,
    /// The file ends before the data it describes.
    #[error("the script file is truncated at offset {0:#x}")]
    Truncated(usize),
}

/// A comparison operator in a branch condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "the names describe themselves")]
pub enum Relation {
    Equal,
    NotEqual,
    AtLeast,
    AtMost,
    Greater,
    Less,
    /// An operator the game does not define, which never holds.
    Never,
}

/// How a comparison combines with the ones that follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Join {
    /// The comparison decides the result.
    Last,
    /// The condition holds at once if the comparison holds.
    Or,
    /// The condition fails at once if the comparison fails.
    And,
    /// The comparison's result is discarded.
    Discard,
}

/// One comparison between two values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Comparison {
    /// Left-hand value.
    pub left: Operand,
    /// Operator.
    pub relation: Relation,
    /// Right-hand value.
    pub right: Operand,
    /// Combination with the next comparison.
    pub join: Join,
}

/// Up to three comparisons that guard a branch.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Condition {
    /// The comparisons, in evaluation order.
    pub comparisons: Vec<Comparison>,
}

/// The outcome of a condition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Verdict {
    /// Whether the condition holds.
    pub holds: bool,
    /// Outcome of each comparison, or nothing for those that were not reached.
    pub comparisons: Vec<Option<bool>>,
}

/// A possible next segment within the same group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Branch {
    /// Index of the guarding condition, or none for the fallback branch.
    pub condition: Option<usize>,
    /// Position of the target, relative to the start of the group.
    pub offset: i8,
}

/// What a segment does after its commands, before considering its branches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Transfer {
    /// Continues with the branches.
    None,
    /// Runs another group, then continues with the branches.
    Call(u16),
    /// Continues at the start of another group.
    Jump(u16),
    /// Returns to the calling segment's branches.
    Return,
    /// Leaves for another scene.
    Scene(u16),
    /// Leaves for another scene through the special exit, with a parameter.
    SpecialScene {
        /// Route number.
        route: u16,
        /// Value handed over with the route.
        parameter: i16,
    },
}

impl Transfer {
    /// Tells whether the segment's own branches decide what follows.
    pub const fn reaches_branches(self) -> bool {
        matches!(self, Self::None | Self::Call(_))
    }
}

/// A unit of script execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// Group the segment belongs to.
    pub group: u16,
    /// Commands, as found by the scanner used outside of displayed text.
    pub commands: Vec<Command>,
    /// Transfer of control after the commands.
    pub transfer: Transfer,
    /// The branches, in evaluation order.
    pub branches: Vec<Branch>,
    source: Range<usize>,
}

/// A parsed script file.
#[derive(Debug, Clone)]
pub struct Script {
    data: Vec<u8>,
    segments: Vec<Segment>,
    conditions: Vec<Condition>,
    variables: Vec<Variable>,
    groups: Vec<usize>,
    labels: Labels,
}

impl Script {
    /// Parses a script file.
    pub fn parse(data: Vec<u8>) -> Result<Self, ScriptError> {
        if !data.starts_with(b"scx\0") {
            return Err(ScriptError::BadMagic);
        }

        let reader = Reader(&data);
        let segment_count = reader.count(HEADER_COUNTS)?;
        let condition_count = reader.count(HEADER_COUNTS + 4)?;
        let variable_count = reader.count(HEADER_COUNTS + 12)?;
        let graphics_count = reader.count(HEADER_GRAPHICS_COUNT)?;

        let segments_at = TEXT_OFFSETS + segment_count * 4;
        let conditions_at = segments_at + segment_count * SEGMENT_SIZE;
        let graphics_at = conditions_at + condition_count * CONDITION_SIZE;
        let variables_at = graphics_at + graphics_count * GRAPHICS_SIZE;

        let segments = (0..segment_count)
            .map(|id| {
                let source = reader.text(reader.count(TEXT_OFFSETS + id * 4)?)?;
                let record = reader.bytes(segments_at + id * SEGMENT_SIZE, SEGMENT_SIZE)?;
                Ok(Segment::parse(record, &data[source.clone()], source))
            })
            .collect::<Result<Vec<_>, ScriptError>>()?;

        let conditions = reader
            .bytes(conditions_at, condition_count * CONDITION_SIZE)?
            .as_chunks::<CONDITION_SIZE>()
            .0
            .iter()
            .map(Condition::parse)
            .collect();

        let variables = reader
            .bytes(variables_at, variable_count * VARIABLE_SIZE)?
            .as_chunks::<VARIABLE_SIZE>()
            .0
            .iter()
            .map(|record| Variable {
                kind: VariableKind::from(u16_at(record, 0)),
                value: u16_at(record, 2).cast_signed(),
            })
            .collect();

        let mut groups = Vec::new();
        for (id, segment) in segments.iter().enumerate() {
            if usize::from(segment.group) == groups.len() {
                groups.push(id);
            }
        }

        let labels_at = segments
            .iter()
            .map(|segment| segment.source.end + 1)
            .max()
            .unwrap_or(variables_at);
        let counts = LabelCounts {
            groups: reader.count(HEADER_COUNTS + 8)?,
            variables: variable_count,
            cutscenes: reader.count(HEADER_COUNTS + 16)?,
            characters: reader.count(HEADER_COUNTS + 20)?,
        };
        let labels = data
            .get(labels_at..)
            .and_then(|block| Labels::parse(block, &counts))
            .ok_or(ScriptError::Truncated(labels_at))?;

        Ok(Self {
            segments,
            conditions,
            variables,
            groups,
            labels,
            data,
        })
    }

    /// Returns every segment, indexed by segment number.
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Returns every condition.
    pub fn conditions(&self) -> &[Condition] {
        &self.conditions
    }

    /// Returns the initial value of every variable.
    pub fn variables(&self) -> &[Variable] {
        &self.variables
    }

    /// Returns the number of the first segment in a group.
    pub fn group_start(&self, group: u16) -> Option<usize> {
        self.groups.get(usize::from(group)).copied()
    }

    /// Returns the numbers of all segments in a group.
    pub fn group(&self, group: u16) -> Option<Range<usize>> {
        let start = self.group_start(group)?;
        let segments = self.segments[start..].iter();
        let length = segments
            .take_while(|segment| segment.group == group)
            .count();
        Some(start..start + length)
    }

    /// Returns what the developers noted about cutscenes and characters.
    pub fn labels(&self) -> &Labels {
        &self.labels
    }

    /// Returns the number of groups.
    pub fn group_count(&self) -> usize {
        self.groups.len()
    }

    /// Returns the script file that this was read from.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Returns the unparsed commands and text of a segment.
    pub fn source(&self, segment: &Segment) -> &[u8] {
        &self.data[segment.source.clone()]
    }
}

impl Segment {
    /// Returns the position of the branch taken when no condition holds.
    pub fn fallback(&self) -> Option<usize> {
        self.branches
            .iter()
            .rposition(|branch| branch.condition.is_none())
    }

    fn parse(record: &[u8], text: &[u8], source: Range<usize>) -> Self {
        let argument = u16_at(record, 0x10);
        let call = u16_at(record, 0x12);
        let route = u16_at(record, 2);

        // The order matters: some segments set several flags at once.
        let transfer = match record[0x19] {
            flags if flags & FLAG_SPECIAL_SCENE != 0 => Transfer::SpecialScene {
                route,
                parameter: argument.cast_signed(),
            },
            flags if flags & FLAG_JUMP != 0 => Transfer::Jump(argument),
            flags if flags & FLAG_SCENE != 0 => Transfer::Scene(route),
            flags if flags & FLAG_RETURN != 0 => Transfer::Return,
            _ if call != u16::MAX => Transfer::Call(call),
            _ => Transfer::None,
        };

        let branches = (0..4)
            .map(|slot| Branch {
                condition: usize::from(u16_at(record, 8 + slot * 2)).checked_sub(1),
                offset: record[0x14 + slot].cast_signed(),
            })
            .filter(|branch| branch.offset != -1)
            .collect();

        Self {
            group: u16_at(record, 0),
            commands: Command::scan(text),
            transfer,
            branches,
            source,
        }
    }
}

impl Relation {
    /// Compares two values.
    pub const fn compare(self, left: i32, right: i32) -> bool {
        match self {
            Self::Equal => left == right,
            Self::NotEqual => left != right,
            Self::AtLeast => left >= right,
            Self::AtMost => left <= right,
            Self::Greater => left > right,
            Self::Less => left < right,
            Self::Never => false,
        }
    }
}

impl Relation {
    /// Returns the relation that holds if both sides trade places.
    pub const fn reversed(self) -> Self {
        match self {
            Self::AtLeast => Self::AtMost,
            Self::AtMost => Self::AtLeast,
            Self::Greater => Self::Less,
            Self::Less => Self::Greater,
            Self::Equal | Self::NotEqual | Self::Never => self,
        }
    }

    /// Tells whether a left side can meet the relation by growing.
    pub const fn is_met_above(self, now: i32, goal: i32) -> bool {
        match self {
            Self::Equal => now < goal,
            Self::NotEqual | Self::AtLeast | Self::Greater => true,
            Self::AtMost | Self::Less | Self::Never => false,
        }
    }

    /// Tells whether a left side can meet the relation by shrinking.
    pub const fn is_met_below(self, now: i32, goal: i32) -> bool {
        match self {
            Self::Equal => now > goal,
            Self::NotEqual | Self::AtMost | Self::Less => true,
            Self::AtLeast | Self::Greater | Self::Never => false,
        }
    }
}

impl Condition {
    /// Returns the condition that holds whenever this one fails, if a single comparison can say it.
    pub fn opposite(&self) -> Option<Self> {
        let [comparison] = self.comparisons.as_slice() else {
            return None;
        };
        let relation = match comparison.relation {
            Relation::Equal => Relation::NotEqual,
            Relation::NotEqual => Relation::Equal,
            Relation::AtLeast => Relation::Less,
            Relation::Less => Relation::AtLeast,
            Relation::AtMost => Relation::Greater,
            Relation::Greater => Relation::AtMost,
            Relation::Never => return None,
        };

        Some(Self {
            comparisons: vec![Comparison {
                relation,
                ..*comparison
            }],
        })
    }

    /// Decides whether the condition holds.
    pub fn judge(&self, state: &ScriptState) -> Result<Verdict, ScriptFault> {
        let mut comparisons = vec![None; self.comparisons.len()];

        for (comparison, outcome) in self.comparisons.iter().zip(&mut comparisons) {
            let left = state.value(comparison.left)?;
            let right = state.value(comparison.right)?;
            let holds = comparison.relation.compare(left, right);
            *outcome = Some(holds);

            let decided = match comparison.join {
                Join::Last => true,
                Join::Or => holds,
                Join::And => !holds,
                Join::Discard => false,
            };
            if decided {
                return Ok(Verdict { holds, comparisons });
            }
        }

        Ok(Verdict {
            holds: false,
            comparisons,
        })
    }

    /// Writes the condition the way a script file holds it.
    pub fn encode(&self) -> [u8; CONDITION_SIZE] {
        let mut record = [0; CONDITION_SIZE];
        for (row, comparison) in self.comparisons.iter().enumerate() {
            for (side, operand) in [comparison.left, comparison.right].into_iter().enumerate() {
                let at = row * 4 + side * 2;
                record[at..at + 2].copy_from_slice(&(operand.encoded() as u16).to_le_bytes());
            }
            record[0x0c + row] = comparison.relation as u8 | (comparison.join as u8) << 4;
        }
        record
    }

    /// Reads a condition of a script file.
    pub fn parse(record: &[u8; CONDITION_SIZE]) -> Self {
        let mut comparisons = Vec::with_capacity(3);

        for row in 0..3 {
            let operand = |offset| Operand::from(i32::from(u16_at(record, offset).cast_signed()));
            let control = record[0x0c + row];
            let comparison = Comparison {
                left: operand(row * 4),
                relation: match control & 0xf {
                    0 => Relation::Equal,
                    1 => Relation::NotEqual,
                    2 => Relation::AtLeast,
                    3 => Relation::AtMost,
                    4 => Relation::Greater,
                    5 => Relation::Less,
                    _ => Relation::Never,
                },
                right: operand(row * 4 + 2),
                join: match control >> 4 {
                    0 => Join::Last,
                    1 => Join::Or,
                    2 => Join::And,
                    _ => Join::Discard,
                },
            };

            comparisons.push(comparison);
            if comparison.join == Join::Last {
                break;
            }
        }

        Self { comparisons }
    }
}

struct Reader<'data>(&'data [u8]);

impl<'data> Reader<'data> {
    fn bytes(&self, offset: usize, length: usize) -> Result<&'data [u8], ScriptError> {
        self.0
            .get(offset..offset + length)
            .ok_or(ScriptError::Truncated(offset))
    }

    fn count(&self, offset: usize) -> Result<usize, ScriptError> {
        let bytes = self.bytes(offset, 4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    }

    /// Finds the extent of a string. Offset zero stands for an empty one.
    fn text(&self, offset: usize) -> Result<Range<usize>, ScriptError> {
        if offset == 0 {
            return Ok(0..0);
        }

        let tail = self.0.get(offset..).ok_or(ScriptError::Truncated(offset))?;
        let length = tail
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(ScriptError::Truncated(offset))?;
        Ok(offset..offset + length)
    }
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}
