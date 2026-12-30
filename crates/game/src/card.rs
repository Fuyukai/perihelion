use std::{iter, ops::Range, sync::Arc};

use perihelion_script::{ScriptState, Table, Variable, VariableKind};
use serde::{Deserialize, Serialize};

use crate::{World, world::SHIP_SIZE};

/// Number of saves that fit on a card.
pub const SLOT_COUNT: usize = 6;
/// Number of saves that there can be beside the card.
pub const MORE_SLOT_COUNT: usize = 25;
/// The slot in which the game saves by itself when the fleet leaves a space port.
pub(crate) const AUTOMATIC_SLOT: usize = SLOT_COUNT - 1;
/// A place in which a save can only be loaded from the title.
pub(crate) const SEALED_PLACE: i32 = 0x1cf;

const PROGRESS_SIZE: usize = 0x358;
const SLOT_SIZE: usize = 0xaa1c;
/// What the memory holds where nothing was ever written.
const BLANK: u8 = 0xff;
const NAME_SIZE: usize = 16;
const SLOT_NAME: &[u8; NAME_SIZE] = b"###SPACESHIP###\0";
const PROGRESS_NAME: &[u8; NAME_SIZE] = b"###SPACE SYS###\0";

// Where the parts of a slot are.
const SUMMARY_SUM: usize = 0x10;
const SLOT_SUM: usize = 0x14;
const SUMMARY: usize = 0x18;
const SUMMARY_SIZE: usize = 0x10;
const SHIPS: usize = 0x28;
const UNIDENTIFIED: usize = 0xeb0;
const VARIABLES: usize = 0xf3c;
const VARIABLE_COUNT: usize = 2096;

// Where the parts of the progress are that all saves share.
const PROGRESS_SUM: usize = 0x10;
const SETTINGS: usize = 0x14;

// Script variables.
const NEW_GAME_PLUS: usize = 241;
const CHAPTER_NAME: usize = 915;
const HERE: usize = 1165;
const PART: usize = 1079;
const HAS_WON: usize = 2065;
const HAS_SAVED: usize = 1745;
const SETTING_VARIABLES: [usize; 7] = [1744, 1745, 1743, 2059, 2060, 1680, 2061];
/// What a new game takes over from a finished one, besides the crew.
const KEPT_VARIABLES: [usize; 4] = [1744, 2065, 824, 825];

/// Columns of a table that a slot holds, for each row.
struct Extract {
    table: Table,
    at: usize,
    rows: usize,
    columns: &'static [u8],
}

/// The crew comes first. A new game after a finished one takes over nothing else.
const EXTRACTS: [Extract; 10] = [
    Extract {
        table: Table::Character,
        at: 0x2ffc,
        rows: 148,
        columns: &[
            1, 3, 4, 5, 6, 7, 10, 12, 13, 15, 16, 18, 19, 21, 22, 24, 25, 27, 28, 30, 31, 33, 34,
            36, 37, 39, 40, 42, 43, 44, 45,
        ],
    },
    Extract {
        table: Table::Ship,
        at: 0x53d4,
        rows: 197,
        columns: &[7, 12, 13, 4, 5, 6, 1, 2, 3, 32, 33, 41, 42],
    },
    Extract {
        table: Table::Weapon,
        at: 0x67d6,
        rows: 133,
        columns: &[11, 12],
    },
    Extract {
        table: Table::Module,
        at: 0x69ea,
        rows: 237,
        columns: &[10, 11, 13],
    },
    Extract {
        table: Table::Cv,
        at: 0x6f78,
        rows: 29,
        columns: &[14, 15, 16],
    },
    Extract {
        table: Table::MapS,
        at: 0x7026,
        rows: 481,
        columns: &[0, 2, 5, 6, 7, 8, 9, 10, 13, 14, 15, 16, 17],
    },
    Extract {
        table: Table::MapL,
        at: 0xa100,
        rows: 70,
        columns: &[2, 3, 4, 5, 6],
    },
    Extract {
        table: Table::Rank,
        at: 0xa3bc,
        rows: 103,
        columns: &[0, 1],
    },
    Extract {
        table: Table::Ss,
        at: 0xa558,
        rows: 31,
        columns: &[0],
    },
    Extract {
        table: Table::Encounter,
        at: 0xa596,
        rows: 34,
        columns: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
    },
];

/// Tables with a column that says what was ever seen, and where the progress holds it.
const SEEN: [(Table, i32, usize, usize); 5] = [
    (Table::Character, 45, 0x22, 148),
    (Table::Ship, 42, 0xb6, 197),
    (Table::Cv, 16, 0x17b, 29),
    (Table::Ss, 0, 0x198, 31),
    (Table::Module, 13, 0x1b7, 237),
];

/// What the list of saves shows about one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// Seconds that it took to get there.
    pub seconds: i32,
    /// Number of the chapter's name.
    pub chapter: i32,
    /// Row of the place in the table of places.
    pub place: i32,
    /// Look of the entry: 0 in the first part of the story, 1 there once the game has been
    /// won, and 2 in the second part.
    pub kind: i32,
}

/// A place on the card for a save.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    /// There is nothing in it.
    Empty,
    /// Its contents make no sense.
    Damaged,
    /// There is a save in it.
    Filled(Summary),
}

/// What a save turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loaded {
    /// A game to go on with.
    Game,
    /// The end of a finished game, from which a new one takes over a few things.
    Legacy,
}

/// The saves: the memory on the game card, as the original writes it, and more slots beside it.
///
/// Slots from [`SLOT_COUNT`] on are beside the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    memory: Vec<u8>,
    /// Contents of the other slots, if anything was ever saved in them.
    more: [Option<Arc<Vec<u8>>>; MORE_SLOT_COUNT],
}

impl Default for Card {
    /// Returns a card that nothing was ever saved on.
    fn default() -> Self {
        Self::from_bytes(&[])
    }
}

impl Card {
    /// Size of the memory in bytes.
    pub const SIZE: usize = 0x4_0000;

    /// Takes over the contents of a card. What is missing at the end counts as never written.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut memory = bytes[..bytes.len().min(Self::SIZE)].to_vec();
        memory.resize(Self::SIZE, BLANK);
        Self {
            memory,
            more: Default::default(),
        }
    }

    /// Takes over the slots beside the card, as [`Self::more_bytes`] returns them.
    pub fn with_more(mut self, bytes: &[u8]) -> Self {
        for (slot, bytes) in self.more.iter_mut().zip(bytes.chunks(SLOT_SIZE)) {
            let mut contents = bytes.to_vec();
            contents.resize(SLOT_SIZE, BLANK);
            *slot = contents
                .iter()
                .any(|byte| *byte != BLANK)
                .then(|| Arc::new(contents));
        }
        self
    }

    /// Returns the contents of the card.
    pub fn bytes(&self) -> &[u8] {
        &self.memory
    }

    /// Returns the contents of the slots beside the card, up to the last one that is used.
    pub fn more_bytes(&self) -> Vec<u8> {
        let count = self.more.iter().rposition(Option::is_some);
        let used = &self.more[..count.map_or(0, |last| last + 1)];

        used.iter()
            .flat_map(|slot| match slot {
                Some(contents) => contents.to_vec(),
                None => vec![BLANK; SLOT_SIZE],
            })
            .collect()
    }

    /// Tells whether the slots beside the card are the same as those of another.
    pub fn has_same_more(&self, other: &Self) -> bool {
        self.more == other.more
    }

    /// Lists the saves, with those beside the card at the end.
    pub fn slots(&self) -> Vec<Slot> {
        let slots = (0..SLOT_COUNT + MORE_SLOT_COUNT).map(|number| {
            let slot = self.slot(number);
            if !slot.starts_with(SLOT_NAME) {
                return Slot::Empty;
            }
            if number_at(slot, SUMMARY_SUM) != checksum(&slot[SUMMARY..][..SUMMARY_SIZE]) {
                return Slot::Damaged;
            }

            let [seconds, chapter, place, kind] =
                [0, 4, 8, 12].map(|at| number_at(slot, SUMMARY + at));
            match seconds {
                0 => Slot::Empty,
                -1 => Slot::Damaged,
                _ => Slot::Filled(Summary {
                    seconds,
                    chapter,
                    place,
                    kind,
                }),
            }
        });
        slots.collect()
    }

    /// Copies whatever has changed between two states of another card.
    pub fn adopt(&mut self, before: &Self, after: &Self) {
        let parts = (0..SLOT_COUNT)
            .map(slot_start)
            .map(|start| start..start + SLOT_SIZE)
            .chain(iter::once(0..PROGRESS_SIZE));

        for part in parts {
            if before.memory[part.clone()] != after.memory[part.clone()] {
                self.memory[part.clone()].copy_from_slice(&after.memory[part]);
            }
        }

        for (slot, (before, after)) in self
            .more
            .iter_mut()
            .zip(before.more.iter().zip(&after.more))
        {
            if before != after {
                slot.clone_from(after);
            }
        }
    }

    /// Saves the game in a slot.
    pub(crate) fn save(&mut self, number: usize, script: &mut ScriptState, world: &World) {
        const LAST_CHAPTER: i32 = 100;

        let value = |id: usize| i32::from(script.variables[id].value);
        let kind = match (value(PART), value(HAS_WON)) {
            (2, _) => 2,
            (_, 1) => 1,
            _ => 0,
        };
        let summary = [
            world.played.seconds(),
            value(CHAPTER_NAME).clamp(0, LAST_CHAPTER),
            value(HERE),
            kind,
        ];

        let mut slot = vec![0; SLOT_SIZE];
        slot[..NAME_SIZE].copy_from_slice(SLOT_NAME);
        put(&mut slot[SUMMARY..], summary.map(i32::to_le_bytes));
        put(&mut slot[SHIPS..], *world.ships);
        put(&mut slot[UNIDENTIFIED..], world.crew.map(i32::to_le_bytes));
        let variables = script.variables.iter().take(VARIABLE_COUNT);
        put(
            &mut slot[VARIABLES..],
            variables.flat_map(|Variable { kind, value }| {
                [u16::from(*kind).to_le_bytes(), value.to_le_bytes()]
            }),
        );
        for extract in &EXTRACTS {
            let table = world.table(extract.table);
            let cells = extract
                .cells()
                .map(|(row, column)| table.get(row, column).to_le_bytes());
            put(&mut slot[extract.at..], cells);
        }

        seal(&mut slot, SUMMARY_SUM, SUMMARY..SUMMARY + SUMMARY_SIZE);
        seal(&mut slot, SLOT_SUM, SUMMARY..SLOT_SIZE);
        match number.checked_sub(SLOT_COUNT) {
            None => self.memory[slot_start(number)..][..SLOT_SIZE].copy_from_slice(&slot),
            Some(number) => self.more[number] = Some(Arc::new(slot)),
        }

        script.variables[HAS_SAVED].value = 1;
        self.save_progress(script, world);
    }

    /// Saves the settings, and what was ever seen.
    fn save_progress(&mut self, script: &ScriptState, world: &World) {
        let mut progress = vec![0; PROGRESS_SIZE];
        progress[..NAME_SIZE].copy_from_slice(PROGRESS_NAME);

        let settings = SETTING_VARIABLES.map(|id| script.variables[id].value.to_le_bytes());
        put(&mut progress[SETTINGS..], settings);
        for (table, column, at, rows) in SEEN {
            let table = world.table(table);
            let cells = (0..).take(rows).map(|row| {
                let [low, _] = table.get(row, column).to_le_bytes();
                [low]
            });
            put(&mut progress[at..], cells);
        }

        seal(&mut progress, PROGRESS_SUM, SETTINGS..PROGRESS_SIZE);
        self.memory[..PROGRESS_SIZE].copy_from_slice(&progress);
    }

    /// Tells whether everything in a slot makes sense.
    pub(crate) fn is_intact(&self, number: usize) -> bool {
        let slot = self.slot(number);

        slot.starts_with(SLOT_NAME)
            && number_at(slot, SUMMARY_SUM) == checksum(&slot[SUMMARY..][..SUMMARY_SIZE])
            && number_at(slot, SLOT_SUM) == checksum(&slot[SUMMARY..])
    }

    /// Loads the game from an intact slot.
    pub(crate) fn load(
        &self,
        number: usize,
        script: &mut ScriptState,
        world: &mut World,
    ) -> Loaded {
        let slot = self.slot(number);
        let saved = slot[VARIABLES..].as_chunks::<4>().0;
        let value = |id: usize| i16::from_le_bytes([saved[id][2], saved[id][3]]);
        let variable = |id: usize| Variable {
            kind: VariableKind::from(u16::from_le_bytes([saved[id][0], saved[id][1]])),
            value: value(id),
        };
        world.played = PlayTime::new(number_at(slot, SUMMARY));

        if value(NEW_GAME_PLUS) == 1 {
            for id in KEPT_VARIABLES {
                script.variables[id] = variable(id);
            }
            EXTRACTS[0].restore(slot, world);
            return Loaded::Legacy;
        }

        let variables = script.variables.iter_mut().take(VARIABLE_COUNT);
        for (id, target) in variables.enumerate() {
            *target = variable(id);
        }

        let ships = slot[SHIPS..].as_chunks::<SHIP_SIZE>().0;
        let kept = Arc::make_mut(&mut world.ships);
        for (target, ship) in kept.iter_mut().zip(ships) {
            *target = *ship;
        }
        for (target, at) in world.crew.iter_mut().zip((UNIDENTIFIED..).step_by(4)) {
            *target = number_at(slot, at);
        }
        for extract in &EXTRACTS {
            extract.restore(slot, world);
        }

        Loaded::Game
    }

    /// Loads the settings, and adds what was ever seen to what the game knows.
    pub(crate) fn load_progress(&self, script: &mut ScriptState, world: &mut World) {
        let progress = &self.memory[..PROGRESS_SIZE];
        if !progress.starts_with(PROGRESS_NAME) {
            let has_saved = self
                .slots()
                .iter()
                .any(|slot| matches!(slot, Slot::Filled(_)));
            if has_saved {
                script.set(HAS_SAVED, 1);
            }
            return;
        }
        if number_at(progress, PROGRESS_SUM) != checksum(&progress[SETTINGS..]) {
            script.set(HAS_SAVED, 1);
            return;
        }

        let settings = progress[SETTINGS..].as_chunks().0;
        for (id, bytes) in SETTING_VARIABLES.into_iter().zip(settings) {
            script.set(id, u16::from_le_bytes(*bytes).into());
        }
        for (table, column, at, rows) in SEEN {
            let table = world.table_mut(table);
            for (row, seen) in (0..).zip(&progress[at..at + rows]) {
                let known = table.get(row, column);
                table.set(row, column, known.max((*seen).into()));
            }
        }
    }

    /// Returns the contents of a slot, which are empty if nothing was ever saved beside the card there.
    fn slot(&self, number: usize) -> &[u8] {
        match number.checked_sub(SLOT_COUNT) {
            None => &self.memory[slot_start(number)..][..SLOT_SIZE],
            Some(number) => self.more[number].as_ref().map_or(&[], |slot| slot),
        }
    }
}

impl Extract {
    /// Iterates over the rows and columns of the cells, in the order in which they are saved.
    fn cells(&self) -> impl Iterator<Item = (i32, i32)> {
        (0..).take(self.rows).flat_map(|row| {
            self.columns
                .iter()
                .map(move |column| (row, (*column).into()))
        })
    }

    fn restore(&self, slot: &[u8], world: &mut World) {
        let table = world.table_mut(self.table);
        let values = slot[self.at..].as_chunks().0;

        for ((row, column), value) in self.cells().zip(values) {
            table.set(row, column, u16::from_le_bytes(*value));
        }
    }
}

/// How long the player has been playing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayTime {
    /// Seconds until the game was last loaded.
    before: i32,
    /// Frames since then.
    frames: u32,
}

impl PlayTime {
    const fn new(seconds: i32) -> Self {
        Self {
            before: seconds,
            frames: 0,
        }
    }

    /// Counts a frame.
    pub(crate) const fn tick(&mut self) {
        self.frames = self.frames.saturating_add(1);
    }

    /// Returns the whole seconds.
    pub fn seconds(self) -> i32 {
        /// Frames in ten thousand seconds.
        const RATE: u64 = 598_261;

        let seconds = u64::from(self.frames) * 10_000 / RATE;
        self.before
            .wrapping_add(i32::try_from(seconds).unwrap_or(i32::MAX))
    }
}

const fn slot_start(number: usize) -> usize {
    PROGRESS_SIZE + number * SLOT_SIZE
}

/// Writes items one after another.
fn put<const SIZE: usize>(target: &mut [u8], items: impl IntoIterator<Item = [u8; SIZE]>) {
    for (target, item) in target.as_chunks_mut().0.iter_mut().zip(items) {
        *target = item;
    }
}

fn number_at(bytes: &[u8], at: usize) -> i32 {
    bytes[at..]
        .first_chunk()
        .map_or(0, |bytes| i32::from_le_bytes(*bytes))
}

/// Writes the checksum of a part of a block.
fn seal(block: &mut [u8], at: usize, part: Range<usize>) {
    let sum = checksum(&block[part]);
    block[at..at + 4].copy_from_slice(&sum.to_le_bytes());
}

/// Computes the sum with which the original recognises damage, a CRC of eight bits.
fn checksum(bytes: &[u8]) -> i32 {
    const POLYNOMIAL: u8 = 7;

    let sum = bytes.iter().fold(0, |sum, byte| {
        (0..8).fold(sum ^ byte, |sum: u8, _| {
            let shifted = sum << 1;
            if sum & 0x80 == 0 {
                shifted
            } else {
                shifted ^ POLYNOMIAL
            }
        })
    });
    sum.into()
}

#[cfg(test)]
mod tests {
    use super::{BLANK, Card, SLOT_COUNT, SLOT_NAME, SLOT_SIZE, Slot};

    #[test]
    fn more_slots_survive_being_kept() {
        let mut bytes = vec![BLANK; SLOT_SIZE * 2];
        bytes[SLOT_SIZE..][..SLOT_NAME.len()].copy_from_slice(SLOT_NAME);
        let card = Card::default().with_more(&bytes);

        assert_eq!(card.more_bytes(), bytes);
        assert_eq!(card.slots()[SLOT_COUNT], Slot::Empty);
        assert_eq!(card.slots()[SLOT_COUNT + 1], Slot::Damaged);
        assert_eq!(card.bytes(), Card::default().bytes());
        assert!(Card::default().more_bytes().is_empty());
    }

    #[test]
    fn a_card_only_adopts_what_has_changed() {
        let filled = |slot: usize| {
            let mut bytes = vec![BLANK; SLOT_SIZE * (slot + 1)];
            bytes[SLOT_SIZE * slot] = 1;
            Card::default().with_more(&bytes)
        };
        let mut card = filled(0);
        card.adopt(&Card::default(), &filled(2));

        let bytes = card.more_bytes();
        assert_eq!(
            [bytes[0], bytes[SLOT_SIZE], bytes[SLOT_SIZE * 2]],
            [1, BLANK, 1]
        );
    }
}
