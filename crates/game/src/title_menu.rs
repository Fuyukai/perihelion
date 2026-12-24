use std::fmt::{self, Display, Formatter};

use perihelion_script::{ScriptState, Table};

use crate::{
    Button, Choice, Face, GameData, Input, World,
    map::hit,
    sounds::{Reply, Sounds},
};

/// Brightest that the database shows, in thirty-firsts.
const FULL: i32 = 31;
/// Passes after which the menu goes back to the title screen by itself.
const PATIENCE: u32 = 1800;

/// An entry of the main menu, in the order of the list.
const ENTRIES: [Entry; 4] = [
    Entry::NewGame,
    Entry::ExtraMode,
    Entry::LoadGame,
    Entry::Database,
];

/// The categories of the database, in the order of the list.
const CATEGORIES: [Category; 4] = [
    Category::Ships,
    Category::Fighters,
    Category::People,
    Category::Places,
];

/// An entry of the main menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    NewGame,
    ExtraMode,
    LoadGame,
    Database,
}

/// A part of the database of what the player has seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    /// Ships.
    Ships,
    /// Fighters.
    Fighters,
    /// People.
    People,
    /// Celestial objects.
    Places,
}

impl Display for Category {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ships => "ships",
            Self::Fighters => "fighters",
            Self::People => "people",
            Self::Places => "celestial objects",
        })
    }
}

impl Category {
    /// Returns the category with a number.
    pub fn from_number(number: u8) -> Option<Self> {
        CATEGORIES.get(usize::from(number)).copied()
    }

    /// Returns the table of everything that belongs to it, and the variable with the number of
    /// the column that says what the player has seen.
    pub(crate) const fn source(self) -> (Table, usize) {
        match self {
            Self::Ships => (Table::Ship, 585),
            Self::Fighters => (Table::Cv, 584),
            Self::People => (Table::Character, 589),
            Self::Places => (Table::Ss, 183),
        }
    }

    /// Tells whether the player has seen anything that belongs to it.
    fn has_entries(self, data: &GameData, world: &World) -> bool {
        let (table, column) = self.source();
        let rows = i32::try_from(world.table(table).rows()).unwrap_or(i32::MAX);

        (1..rows).any(|row| world.cell(data, table, row, column) != 0)
    }
}

/// Which list the menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The main menu.
    Main,
    /// The database is about to appear.
    Opening,
    /// The categories of the database.
    Database,
    /// The database disappears.
    Closing,
}

/// An entry of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Label {
    /// Its place in the list, from 1 to 5, if it is there.
    pub row: Option<u8>,
    /// How it looks.
    pub button: Button,
}

/// The menu after the title screen (TITMENU).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleMenu {
    /// Which list it shows.
    pub page: Page,
    /// How bright the database shows, from 0 to 31.
    pub blend: i32,
    /// Passes since the player has done something.
    pub idle: u32,
    /// New Game, Extra Mode, Load Game, and Database.
    pub entries: [Label; 4],
    /// Ships, fighters, people, celestial objects, and the way back.
    pub categories: [Label; 5],
    /// How far the model on the upper screen has turned.
    pub angle: u16,
    /// Passes so far.
    pub passes: u32,
}

impl TitleMenu {
    /// Opens the menu, with the database if the player comes from there.
    pub(crate) fn open(data: &GameData, world: &mut World, script: &ScriptState) -> Self {
        const HAS_FINISHED: usize = 1744;
        const HAS_SAVED: usize = 1745;

        let categories = CATEGORIES.map(|category| category.has_entries(data, world));
        let [ships, fighters, people, places] = categories;
        let entries = [
            true,
            script.variables[HAS_FINISHED].value != 0,
            script.variables[HAS_SAVED].value == 1,
            categories.contains(&true),
        ];
        let page = if std::mem::take(&mut world.opens_database) {
            Page::Opening
        } else {
            Page::Main
        };

        Self {
            page,
            blend: 0,
            idle: 0,
            entries: list(entries),
            categories: list([ships, fighters, people, places, true]),
            angle: 0,
            passes: 0,
        }
    }

    /// Tells whether nothing changes until the player does something.
    pub(crate) const fn is_still(&self) -> bool {
        matches!(
            (self.page, self.blend),
            (Page::Main, _) | (Page::Database, FULL)
        )
    }

    /// Lists what the player can do, on any page.
    pub(crate) fn choices(&self) -> Vec<Choice> {
        let entries = ENTRIES.into_iter().zip(&self.entries);
        let categories = CATEGORIES.into_iter().zip(&self.categories);

        entries
            .filter(|(_, label)| label.row.is_some())
            .filter_map(|(entry, _)| entry.choice())
            .chain(
                categories
                    .filter(|(_, label)| label.row.is_some())
                    .map(|(category, _)| Choice::Browse(category)),
            )
            .chain([Choice::Back])
            .collect()
    }

    /// Goes through one pass of the main loop, and returns how the player leaves.
    ///
    /// Buttons only work while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        input: Input,
        is_open: bool,
        lower: bool,
        sounds: &mut Sounds,
    ) -> Option<Choice> {
        const TURN: u16 = 0x32;

        self.passes += 1;
        if !lower {
            self.angle = self.angle.wrapping_add(TURN);
        }

        let is_over = self.idle > PATIENCE;
        let tap = input.tap.filter(|_| is_open && !is_over);
        let touched = tap.map_or(0, |tap| hit(data, "TITLE000", 0, tap));
        if is_open && !is_over {
            self.idle += 1;
        }

        let choice = match self.page {
            Page::Main => self.choose_entry(touched, sounds),
            Page::Opening | Page::Database => self.choose_category(touched, sounds),
            Page::Closing => {
                self.blend -= 1;
                if self.blend == 0 {
                    self.page = Page::Main;
                }
                self.choose_entry(0, sounds)
            }
        };

        if is_over {
            return is_open.then_some(Choice::Back);
        }
        choice
    }

    fn choose_entry(&mut self, touched: u8, sounds: &mut Sounds) -> Option<Choice> {
        const STEADY: u32 = 2;

        wait(&mut self.categories);
        let entry = ENTRIES[press(&mut self.entries, touched, STEADY)?];
        sounds.reply(Reply::Choose);
        if entry == Entry::Database {
            self.page = Page::Opening;
        }
        entry.choice()
    }

    fn choose_category(&mut self, touched: u8, sounds: &mut Sounds) -> Option<Choice> {
        const STEADY: u32 = 5;

        self.page = Page::Database;
        self.blend = (self.blend + 1).min(FULL);
        self.idle = 0;

        wait(&mut self.entries);
        let pressed = press(&mut self.categories, touched, STEADY)?;
        sounds.reply(Reply::Choose);
        let Some(category) = CATEGORIES.get(pressed) else {
            self.page = Page::Closing;
            return None;
        };
        Some(Choice::Browse(*category))
    }
}

impl Entry {
    /// Returns the choice that leaves the menu with this entry, if it does that.
    const fn choice(self) -> Option<Choice> {
        match self {
            Self::NewGame => Some(Choice::NewGame),
            Self::ExtraMode => Some(Choice::ExtraMode),
            Self::LoadGame => Some(Choice::LoadGame),
            Self::Database => None,
        }
    }
}

/// Puts entries into a list, whose last one is always in the same place.
fn list<const COUNT: usize>(shown: [bool; COUNT]) -> [Label; COUNT] {
    const LAST_ROW: u8 = 5;

    let mut row = LAST_ROW;
    let mut labels = shown.map(|_| Label {
        row: None,
        button: Button {
            face: Face::Ready,
            age: u32::MAX,
        },
    });

    for (label, _) in labels
        .iter_mut()
        .zip(shown)
        .rev()
        .filter(|(_, shown)| *shown)
    {
        label.row = Some(row);
        row -= 1;
    }
    labels
}

/// Moves the labels of a list on, and returns which of them the player has pressed.
fn press(labels: &mut [Label], touched: u8, steady: u32) -> Option<usize> {
    let mut pressed = None;

    for (at, label) in labels.iter_mut().enumerate() {
        let is_pressed = label.row == Some(touched);
        if is_pressed {
            pressed = Some(at);
        }

        let face = if is_pressed {
            Face::Pressed
        } else {
            Face::Ready
        };
        label.button.show(face, steady);
    }
    pressed
}

/// Moves the labels of the other list on.
fn wait(labels: &mut [Label]) {
    for label in labels {
        label.button.wait();
    }
}
