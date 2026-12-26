use encoding_rs::SHIFT_JIS;
use perihelion_script::{Condition, VariableKind};

use crate::DecompError;

const MAGIC: &[u8] = b"scx\0";
/// A number in the header whose purpose is unknown.
const UNKNOWN: u32 = 0x7e;
const HEADER_SIZE: usize = 0x58;
const SEGMENT_SIZE: usize = 0x1c;
const CONDITION_SIZE: usize = 0x10;
const LABEL_SIZE: usize = 0x20;

const FLAGS_RETURN: u8 = 0x02;
const FLAGS_SCENE: u8 = 0x0a;

/// Everything that a script file holds, apart from how it is laid out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptFile {
    /// The scripts, by number.
    pub groups: Vec<Group>,
    /// The variables, by number.
    pub variables: Vec<Variable>,
    /// What the developers noted about cutscenes, characters, sound effects, and music.
    pub labels: [Vec<Label>; 4],
}

/// A script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The developers' name for it.
    pub name: String,
    /// Its segments, by position.
    pub segments: Vec<Segment>,
}

/// A segment of a script.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Segment {
    /// Its commands and text.
    pub text: Vec<u8>,
    /// Whether it ends the script.
    pub exit: Exit,
    /// The scene that follows, which only matters if it leaves for one.
    pub route: u16,
    /// The script that it calls.
    pub call: Option<u16>,
    /// The places for branches, in the order in which the game looks at them.
    pub branches: [Option<Branch>; 4],
}

/// How a segment ends the script.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Exit {
    /// It does not.
    #[default]
    None,
    /// It returns to the script that called this one.
    Return,
    /// It leaves for another scene.
    Scene,
}

/// A way from a segment to another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// When it is taken, or nothing if it is for when no other is.
    pub condition: Option<Condition>,
    /// Position of the next segment.
    pub target: usize,
}

/// A variable of the scripts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    /// The name that the source uses for it.
    pub name: String,
    /// The developers' name for it, as the script file has it.
    pub label: String,
    /// How it behaves.
    pub kind: VariableKind,
    /// Its value at the start of the game.
    pub value: u16,
}

/// What the developers noted about something that scripts refer to by a number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Its name.
    pub name: String,
    /// Numbers that belong to it.
    pub value: String,
}

impl Variable {
    /// Returns the label that developers would have given a variable with a certain name.
    pub fn usual_label(name: &str) -> String {
        name.chars().map(widen).collect()
    }
}

impl ScriptFile {
    /// Reads a script file.
    pub fn parse(data: &[u8]) -> Result<Self, DecompError> {
        let reader = Reader(data);
        if reader.bytes(0, 4)? != MAGIC {
            return Err(DecompError::Unsupported("another signature"));
        }

        let segment_count = reader.count(0x08)?;
        let condition_count = reader.count(0x0c)?;
        let segments_at = HEADER_SIZE + segment_count * 4;
        let conditions_at = segments_at + segment_count * SEGMENT_SIZE;
        let variables_at = conditions_at + condition_count * CONDITION_SIZE;

        let mut groups: Vec<Group> = Vec::new();
        // The last segment only marks the end.
        for id in 0..segment_count.saturating_sub(1) {
            let record = reader.bytes(segments_at + id * SEGMENT_SIZE, SEGMENT_SIZE)?;
            let text = reader.text(reader.count(HEADER_SIZE + id * 4)?)?.to_vec();
            let segment = Segment::parse(record, text, |condition| {
                let at = conditions_at + condition * CONDITION_SIZE;
                let record = reader.bytes(at, CONDITION_SIZE)?;
                let record = record.first_chunk().ok_or(DecompError::Truncated)?;
                Ok(Condition::parse(record))
            })?;

            let group = usize::from(u16_at(record, 0));
            if group == groups.len() {
                groups.push(Group {
                    name: reader.label(reader.count(0x34)? + group * LABEL_SIZE)?,
                    segments: Vec::new(),
                });
            }
            let group = groups.get_mut(group);
            let group = group.ok_or(DecompError::Unsupported("scripts out of order"))?;
            group.segments.push(segment);
        }

        let names_at = reader.count(0x3c)?;
        let variables = (0..reader.count(0x14)?)
            .map(|id| {
                let record = reader.bytes(variables_at + id * 4, 4)?;
                let label = reader.label(names_at + id * 2 * LABEL_SIZE + LABEL_SIZE)?;
                Ok(Variable {
                    name: label.chars().map(narrow).collect(),
                    label,
                    kind: VariableKind::from(u16_at(record, 0)),
                    value: u16_at(record, 2),
                })
            })
            .collect::<Result<_, DecompError>>()?;

        let labels = |part: usize| -> Result<Vec<Label>, DecompError> {
            let at = reader.count(0x40 + part * 4)?;
            (0..reader.count(0x18 + part * 4)?)
                .map(|id| {
                    let at = at + id * 2 * LABEL_SIZE;
                    Ok(Label {
                        name: reader.label(at)?,
                        value: reader.label(at + LABEL_SIZE)?,
                    })
                })
                .collect()
        };
        let labels = [labels(0)?, labels(1)?, labels(2)?, labels(3)?];

        Ok(Self {
            groups,
            variables,
            labels,
        })
    }

    /// Writes the script file.
    pub fn encode(&self) -> Result<Vec<u8>, DecompError> {
        let mut records = Vec::new();
        let mut conditions = Vec::new();
        let mut texts = Vec::new();
        let mut offsets = Vec::new();

        for (id, group) in self.groups.iter().enumerate() {
            for (position, segment) in group.segments.iter().enumerate() {
                offsets.push((!segment.text.is_empty()).then_some(texts.len()));
                if !segment.text.is_empty() {
                    texts.extend_from_slice(&segment.text);
                    texts.push(0);
                }
                records.extend(segment.encode(id, position, &mut conditions));
            }
        }
        offsets.push(None);
        records.extend([0; SEGMENT_SIZE]);

        let texts_at = HEADER_SIZE
            + offsets.len() * 4
            + records.len()
            + conditions.len()
            + self.variables.len() * 4;
        let labels_at = texts_at + texts.len();

        let mut data = self.header(offsets.len(), conditions.len() / CONDITION_SIZE, labels_at);
        for offset in offsets {
            let offset = offset.map_or(0, |offset| texts_at + offset);
            data.extend((offset as u32).to_le_bytes());
        }
        data.extend(records);
        data.extend(conditions);
        for variable in &self.variables {
            data.extend(u16::from(variable.kind).to_le_bytes());
            data.extend(variable.value.to_le_bytes());
        }
        data.extend(texts);

        for group in &self.groups {
            data.extend(encode_label(&group.name)?);
        }
        for variable in &self.variables {
            data.extend([0; LABEL_SIZE]);
            data.extend(encode_label(&variable.label)?);
        }
        for label in self.labels.iter().flatten() {
            data.extend(encode_label(&label.name)?);
            data.extend(encode_label(&label.value)?);
        }

        Ok(data)
    }

    fn header(&self, segments: usize, conditions: usize, labels_at: usize) -> Vec<u8> {
        let labels = self.labels.each_ref().map(Vec::len);
        let variables_at = labels_at + self.groups.len() * LABEL_SIZE;

        let mut words = vec![0, segments, conditions, self.groups.len()];
        words.push(self.variables.len());
        words.extend(labels);
        // The file has no pictures, so the names of the variables start where theirs would.
        words.extend([UNKNOWN as usize, 0, 0, labels_at, variables_at]);

        let mut at = variables_at;
        for count in [0, self.variables.len()].into_iter().chain(labels) {
            at += count * 2 * LABEL_SIZE;
            words.push(at);
        }
        // The last one is the end of the file, which the header leaves out.
        words.pop();
        words.extend([0, 0]);

        let words = words
            .into_iter()
            .flat_map(|word| (word as u32).to_le_bytes());
        MAGIC.iter().copied().chain(words).collect()
    }
}

impl Segment {
    /// Tells whether it does nothing but end the script.
    pub const fn only_ends(&self) -> bool {
        self.text.is_empty() && !matches!(self.exit, Exit::None)
    }

    fn parse(
        record: &[u8],
        text: Vec<u8>,
        condition: impl Fn(usize) -> Result<Condition, DecompError>,
    ) -> Result<Self, DecompError> {
        let exit = match record[0x19] {
            0 => Exit::None,
            FLAGS_RETURN => Exit::Return,
            FLAGS_SCENE => Exit::Scene,
            _ => return Err(DecompError::Unsupported("a segment with unknown flags")),
        };

        let mut branches = [const { None }; 4];
        for (slot, branch) in branches.iter_mut().enumerate() {
            let Ok(target) = usize::try_from(record[0x14 + slot].cast_signed()) else {
                continue;
            };
            let guard = usize::from(u16_at(record, 8 + slot * 2)).checked_sub(1);
            *branch = Some(Branch {
                condition: guard.map(&condition).transpose()?,
                target,
            });
        }

        let call = u16_at(record, 0x12);
        Ok(Self {
            text,
            exit,
            route: u16_at(record, 2),
            call: (call != u16::MAX).then_some(call),
            branches,
        })
    }

    /// Writes the record of the segment, and adds its conditions to those of the file.
    fn encode(&self, group: usize, position: usize, conditions: &mut Vec<u8>) -> Vec<u8> {
        let mut guards = [0_u16; 4];
        let mut targets = [u8::MAX; 4];
        for (slot, branch) in self.branches.iter().enumerate() {
            let Some(branch) = branch else {
                continue;
            };
            targets[slot] = branch.target as u8;
            if let Some(condition) = &branch.condition {
                conditions.extend(condition.encode());
                guards[slot] = (conditions.len() / CONDITION_SIZE) as u16;
            }
        }

        let flags = match self.exit {
            Exit::None => 0,
            Exit::Return => FLAGS_RETURN,
            Exit::Scene => FLAGS_SCENE,
        };
        let call = self.call.unwrap_or(u16::MAX);

        let mut record = Vec::with_capacity(SEGMENT_SIZE);
        for word in [group as u16, self.route, 0, 0].into_iter().chain(guards) {
            record.extend(word.to_le_bytes());
        }
        record.extend(u16::MAX.to_le_bytes());
        record.extend(call.to_le_bytes());
        record.extend(targets);
        record.extend([position as u8, flags, 0, 0]);
        record
    }
}

struct Reader<'data>(&'data [u8]);

impl<'data> Reader<'data> {
    fn bytes(&self, offset: usize, length: usize) -> Result<&'data [u8], DecompError> {
        let bytes = self.0.get(offset..offset + length);
        bytes.ok_or(DecompError::Truncated)
    }

    fn count(&self, offset: usize) -> Result<usize, DecompError> {
        let bytes = self.bytes(offset, 4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    }

    /// Returns a string. Offset zero stands for an empty one.
    fn text(&self, offset: usize) -> Result<&'data [u8], DecompError> {
        if offset == 0 {
            return Ok(&[]);
        }
        let mut parts = self
            .bytes(offset, 0)
            .map(|_| self.0[offset..].split(|byte| *byte == 0))?;
        parts.next().ok_or(DecompError::Truncated)
    }

    fn label(&self, offset: usize) -> Result<String, DecompError> {
        let field = self.bytes(offset, LABEL_SIZE)?;
        let text = field.split(|byte| *byte == 0).next().unwrap_or_default();
        Ok(SHIFT_JIS.decode_without_bom_handling(text).0.into_owned())
    }
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn encode_label(text: &str) -> Result<[u8; LABEL_SIZE], DecompError> {
    let (bytes, _, has_unknown) = SHIFT_JIS.encode(text);
    if has_unknown || bytes.len() >= LABEL_SIZE {
        let message = format!("the name “{text}” is too long, or has unknown characters");
        return Err(DecompError::Incomplete(message));
    }

    let mut field = [0; LABEL_SIZE];
    field[..bytes.len()].copy_from_slice(&bytes);
    Ok(field)
}

/// Turns a full-width Latin character into a common one.
fn narrow(character: char) -> char {
    match character {
        '\u{ff01}'..='\u{ff5e}' => {
            char::from_u32(u32::from(character) - 0xfee0).unwrap_or(character)
        }
        _ => character,
    }
}

/// Turns a Latin character into a full-width one.
fn widen(character: char) -> char {
    match character {
        '!'..='~' => char::from_u32(u32::from(character) + 0xfee0).unwrap_or(character),
        _ => character,
    }
}
