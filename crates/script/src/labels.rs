use std::ops::Range;

use serde::{Deserialize, Serialize};

const GROUP_LABEL_SIZE: usize = 0x20;
const RECORD_SIZE: usize = 0x40;

/// The number of records in each part of the label block.
pub(crate) struct LabelCounts {
    pub groups: usize,
    pub variables: usize,
    pub cutscenes: usize,
    pub characters: usize,
}

/// What the developers noted about the things that dialogue refers to.
#[derive(Debug, Clone, Default)]
pub struct Labels {
    cutscene_files: Vec<CutsceneFiles>,
    characters: Vec<Character>,
}

/// Numbers of the files that make up a cutscene, each missing if it has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

        part(counts.groups, GROUP_LABEL_SIZE)?;
        part(counts.variables, RECORD_SIZE)?;
        let cutscenes = part(counts.cutscenes, RECORD_SIZE)?;
        let characters = part(counts.characters, RECORD_SIZE)?;

        Some(Self {
            cutscene_files: cutscenes.chunks(RECORD_SIZE).map(cutscene_files).collect(),
            characters: characters
                .chunks(RECORD_SIZE)
                .map(Character::parse)
                .collect(),
        })
    }

    /// Returns the files of a cutscene.
    pub fn cutscene_files(&self, id: i32) -> Option<CutsceneFiles> {
        self.cutscene_files.get(usize::try_from(id).ok()?).copied()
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
        let value: u16 = read_numbers(&record[RECORD_SIZE / 2..])
            .parse()
            .unwrap_or_default();

        Self {
            nameplate: value / 100,
            expression: value % 100,
        }
    }
}

fn cutscene_files(record: &[u8]) -> CutsceneFiles {
    let value = read_numbers(&record[RECORD_SIZE / 2..]);
    let mut numbers = value
        .split(',')
        .map(|number| number.trim().parse().unwrap_or_default());

    [(); 3].map(|()| numbers.next().unwrap_or_default()).into()
}

/// Reads a zero-terminated number, or a list of them, whose characters may have their full width.
fn read_numbers(field: &[u8]) -> String {
    let mut bytes = field.iter().copied().take_while(|byte| *byte != 0);
    let mut text = String::new();

    while let Some(byte) = bytes.next() {
        // In Shift JIS, these begin a character of two bytes.
        let character = match byte {
            0x81..=0x9f | 0xe0..=0xfc => match (byte, bytes.next()) {
                (0x81, Some(0x40)) => ' ',
                (0x81, Some(0x43)) => ',',
                (0x81, Some(0x7b)) => '+',
                (0x81, Some(0x7c)) => '-',
                (0x82, Some(digit @ 0x4f..=0x58)) => char::from(digit - 0x4f + b'0'),
                _ => char::REPLACEMENT_CHARACTER,
            },
            0x80.. => char::REPLACEMENT_CHARACTER,
            _ => char::from(byte),
        };
        text.push(character);
    }

    text
}
