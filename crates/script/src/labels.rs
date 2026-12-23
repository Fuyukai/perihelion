use std::ops::Range;

use encoding_rs::SHIFT_JIS;

const GROUP_LABEL_SIZE: usize = 0x20;
const RECORD_SIZE: usize = 0x40;

/// The number of records in each part of the label block.
pub(crate) struct LabelCounts {
    pub groups: usize,
    pub variables: usize,
    pub cutscenes: usize,
    pub characters: usize,
    pub sounds: usize,
    pub music: usize,
}

/// The developers' Japanese labels for the things that scripts refer to.
#[derive(Debug, Clone, Default)]
pub struct Labels {
    groups: Vec<String>,
    cutscenes: Vec<String>,
    cutscene_files: Vec<CutsceneFiles>,
    characters: Vec<Character>,
    sounds: Vec<String>,
    music: Vec<String>,
}

/// Numbers of the files that make up a cutscene, each missing if it has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CutsceneFiles {
    /// Camera movement.
    pub camera: Option<i32>,
    /// Models and where they stand.
    pub cast: Option<i32>,
    /// Timed events.
    pub events: Option<i32>,
}

impl From<[i32; 3]> for CutsceneFiles {
    fn from(numbers: [i32; 3]) -> Self {
        let [camera, cast, events] = numbers.map(|id| (id != 0 && id != -1).then_some(id));
        Self {
            camera,
            cast,
            events,
        }
    }
}

/// A character portrait that dialogue can refer to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Character {
    /// The developers' label, which also describes the outfit or age.
    pub label: String,
    /// Number of the nameplate shown while the character speaks.
    pub nameplate: u16,
    /// Number of the portrait among those that share the nameplate.
    pub expression: u16,
}

impl Labels {
    /// Parses the label block, or returns nothing if it is truncated.
    pub(crate) fn parse(block: &[u8], counts: &LabelCounts) -> Option<Self> {
        let mut end = 0;
        let mut part = |count: usize, size: usize| -> Option<&[u8]> {
            let range: Range<usize> = end..end + count * size;
            end = range.end;
            block.get(range)
        };

        let groups = part(counts.groups, GROUP_LABEL_SIZE)?;
        part(counts.variables, RECORD_SIZE)?;
        let cutscenes = part(counts.cutscenes, RECORD_SIZE)?;
        let characters = part(counts.characters, RECORD_SIZE)?;
        let sounds = part(counts.sounds, RECORD_SIZE)?;
        let music = part(counts.music, RECORD_SIZE)?;

        Some(Self {
            groups: groups.chunks(GROUP_LABEL_SIZE).map(decode).collect(),
            cutscenes: record_labels(cutscenes),
            cutscene_files: cutscenes.chunks(RECORD_SIZE).map(cutscene_files).collect(),
            characters: characters
                .chunks(RECORD_SIZE)
                .map(Character::parse)
                .collect(),
            sounds: record_labels(sounds),
            music: record_labels(music),
        })
    }

    /// Returns the label of a script group.
    pub fn group(&self, id: u16) -> Option<&str> {
        find(&self.groups, id.into())
    }

    /// Replaces the label of a script group, if the group exists.
    pub fn rename_group(&mut self, id: u16, name: String) {
        if let Some(label) = self.groups.get_mut(usize::from(id)) {
            *label = name;
        }
    }

    /// Replaces the label of a cutscene, if the cutscene exists.
    pub fn rename_cutscene(&mut self, id: u16, name: String) {
        if let Some(label) = self.cutscenes.get_mut(usize::from(id)) {
            *label = name;
        }
    }

    /// Returns the label of a cutscene.
    pub fn cutscene(&self, id: i32) -> Option<&str> {
        find(&self.cutscenes, id)
    }

    /// Returns the files of a cutscene.
    pub fn cutscene_files(&self, id: i32) -> Option<CutsceneFiles> {
        self.cutscene_files.get(usize::try_from(id).ok()?).copied()
    }

    /// Returns the label of a sound effect played by dialogue.
    pub fn sound(&self, id: i32) -> Option<&str> {
        find(&self.sounds, id)
    }

    /// Returns the label of a piece of music.
    pub fn music(&self, id: i32) -> Option<&str> {
        find(&self.music, id)
    }

    /// Returns a character by the number used in dialogue.
    pub fn character(&self, id: i32) -> Option<&Character> {
        self.characters.get(usize::try_from(id).ok()?)
    }
}

impl Character {
    /// Returns the number that identifies both the nameplate and the portrait.
    pub const fn number(&self) -> u16 {
        self.nameplate * 100 + self.expression
    }

    fn parse(record: &[u8]) -> Self {
        let (label, value) = record.split_at(RECORD_SIZE / 2);
        let value: u16 = decode(value).parse().unwrap_or_default();

        Self {
            label: decode(label),
            nameplate: value / 100,
            expression: value % 100,
        }
    }
}

fn find(labels: &[String], id: i32) -> Option<&str> {
    labels
        .get(usize::try_from(id).ok()?)
        .map(String::as_str)
        .filter(|label| !label.is_empty())
}

fn cutscene_files(record: &[u8]) -> CutsceneFiles {
    let value = decode(&record[RECORD_SIZE / 2..]);
    let mut numbers = value
        .split(',')
        .map(|number| number.trim().parse().unwrap_or_default());

    [(); 3].map(|()| numbers.next().unwrap_or_default()).into()
}

fn record_labels(records: &[u8]) -> Vec<String> {
    records
        .chunks(RECORD_SIZE)
        .map(|record| decode(&record[..RECORD_SIZE / 2]))
        .collect()
}

/// Decodes a zero-terminated label, and narrows its full-width Latin characters.
fn decode(field: &[u8]) -> String {
    let length = field
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(field.len());
    let (text, _) = SHIFT_JIS.decode_without_bom_handling(&field[..length]);

    text.chars()
        .map(|character| match character {
            '\u{3000}' => ' ',
            '\u{ff01}'..='\u{ff5e}' => {
                char::from_u32(u32::from(character) - 0xfee0).unwrap_or(character)
            }
            _ => character,
        })
        .collect()
}
