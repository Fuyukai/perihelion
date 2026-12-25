use std::fmt::{self, Display, Formatter};

use perihelion_script::Table;

use crate::{
    Button, Buttons, Choice, Face, GameData, Input, World,
    button::hit,
    scroller::{Scroller, TOP, Track},
    sounds::{Reply, Sounds},
};

const ROW_HEIGHT: i32 = 24;
/// Rows that the list has at least, and that fit on the screen.
const FEWEST_ROWS: usize = 5;
/// How fast a model turns when it appears, besides its usual speed.
const PUSH: i32 = 0x2_ffff;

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
    /// Every category, in the order of the list.
    pub(crate) const ALL: [Self; 4] = [Self::Ships, Self::Fighters, Self::People, Self::Places];

    /// Returns the category with a number.
    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL.get(usize::from(number)).copied()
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
    pub(crate) fn has_entries(self, data: &GameData, world: &World) -> bool {
        let (table, column) = self.source();
        let rows = i32::try_from(world.table(table).rows()).unwrap_or(i32::MAX);

        (1..rows).any(|row| world.cell(data, table, row, column) != 0)
    }
}

/// What is known of a record in the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Details {
    /// It is a ship.
    Ship {
        /** Number of its class. */
        kind: i32,
        /** Length, width, and height. */
        size: [i32; 3],
        /** How large its model is shown, where 4096 stands for its own size. */
        scale: i32,
    },
    /// It is a fighter.
    Fighter {
        /** Length, width, and height. */
        size: [i32; 3],
    },
    /// It is a person.
    Person {
        /** Number of the sign for their sex. */
        sex: i32,
        /** Their age. */
        years: i32,
        /** Number of their portrait. */
        portrait: i32,
    },
    /// It is something in space.
    Place,
}

/// Something in the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    /// Its row in the table of its category.
    pub row: i32,
    /// What is known of it.
    pub details: Details,
}

impl Record {
    fn read(data: &GameData, world: &World, category: Category, row: i32) -> Self {
        let (table, _) = category.source();
        let cell = |column: usize| world.cell(data, table, row, column);

        let details = match category {
            Category::Ships => Details::Ship {
                kind: cell(416),
                size: [240, 395, 394].map(cell),
                scale: ship_scale(world.cell(data, Table::Model, row, 619)),
            },
            Category::Fighters => Details::Fighter {
                size: [1054, 1053, 1052].map(cell),
            },
            Category::People => Details::Person {
                sex: cell(324),
                years: cell(321),
                portrait: cell(315),
            },
            Category::Places => Details::Place,
        };
        Self { row, details }
    }

    /// Returns by what the list is sorted, from the lowest to the highest.
    fn order(&self, data: &GameData, world: &World) -> i32 {
        const NAME_ORDER: usize = 310;

        match self.details {
            Details::Ship { size, .. } | Details::Fighter { size } => -size[0],
            Details::Person { .. } => world.cell(data, Table::Character, self.row, NAME_ORDER),
            Details::Place => -self.row,
        }
    }
}

/// Where the player was in a category of the database.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bookmark {
    /// Position of the chosen record in the list.
    pub selected: usize,
    /// How far the list was to move.
    pub scroll: i32,
}

/// What the player did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LibraryWish {
    /// To read more about the chosen record.
    Read,
    Back,
}

/// How the player moves a model closer or away.
struct Zoom {
    start: i32,
    step: i32,
    limits: [i32; 2],
}

impl Zoom {
    const fn of(category: Category) -> Self {
        match category {
            Category::Ships => Self {
                start: -0x5f00,
                step: 0x100,
                limits: [-0xa000, -0x3600],
            },
            Category::Fighters => Self {
                start: -0x2_3530,
                step: 0x400,
                limits: [-0x2_5000, -0x1_0000],
            },
            Category::People | Category::Places => Self {
                start: -0x8000,
                step: 0,
                limits: [-0x1_8000, -0x8000],
            },
        }
    }
}

/// A category of the database of what the player has seen (LIBRARY).
#[derive(Debug, Clone, PartialEq)]
pub struct Library {
    /// Which category it is.
    pub category: Category,
    /// What the player has seen, in the order of the list.
    pub records: Vec<Record>,
    /// How much of everything that is, in percent.
    pub share: i32,
    /// Position of the chosen record in the list.
    pub selected: usize,
    /// The chosen record when the lower screen was drawn last.
    pub listed: usize,
    /// The record whose name and values the upper screen shows.
    pub named: usize,
    /// The record whose model or picture is loaded.
    pub shown: Option<usize>,
    /// Whether that is still being loaded.
    pub is_loading: bool,
    /// How far the list has moved.
    pub scroller: Scroller,
    /// Where the model is, along the line of sight.
    pub distance: i32,
    /// Where the player has moved it to, for the next pass.
    pub next_distance: i32,
    /// How far the model is turned, besides its usual motion.
    pub spin: i32,
    /// Number of the button that the player touched in the last pass, or zero.
    touched: u8,
    /// The button that opens a text about the chosen record.
    pub info: Button,
    /// The button that goes back.
    pub back: Button,
    /// Passes so far.
    pub passes: u32,
    /// Passes so far that drew the upper screen.
    pub upper_passes: u32,
}

impl Library {
    /// Opens the category that the world says.
    pub(crate) fn open(data: &GameData, world: &World) -> Self {
        let category = world.category;
        let (table, column) = category.source();
        let rows = i32::try_from(world.table(table).rows()).unwrap_or(i32::MAX);
        // The last two ships are left out.
        let rows = rows - if table == Table::Ship { 2 } else { 0 };

        let mut records: Vec<_> = (1..rows)
            .filter(|row| world.cell(data, table, *row, column) != 0)
            .map(|row| Record::read(data, world, category, row))
            .map(|record| (record.order(data, world), record))
            .collect();
        sort(&mut records);
        let records: Vec<_> = records.into_iter().map(|(_, record)| record).collect();

        let seen = i32::try_from(records.len()).unwrap_or(i32::MAX);
        let length = (seen - FEWEST_ROWS as i32).max(0) * ROW_HEIGHT;
        let track = Track {
            length,
            span: 96,
            grip: 24,
            bottom: 0x98,
            step: 2,
        };
        let bookmark = world.bookmarks[category as usize];
        let button = Button {
            face: Face::Ready,
            age: u32::MAX,
        };

        Self {
            category,
            share: (seen * 100 / (rows - 1).max(1)).clamp(1, 100),
            records,
            selected: bookmark.selected,
            listed: bookmark.selected,
            named: bookmark.selected,
            shown: None,
            is_loading: false,
            scroller: Scroller::new(track, bookmark.scroll),
            distance: Zoom::of(category).start,
            next_distance: Zoom::of(category).start,
            spin: 0,
            touched: 0,
            info: button,
            back: button,
            passes: 0,
            upper_passes: 0,
        }
    }

    /// Returns the number of rows in the list, of which some can be empty.
    pub fn row_count(&self) -> usize {
        self.records.len().max(FEWEST_ROWS)
    }

    /// Lists the positions of the rows that are in view, and how far the first is out of it.
    pub fn rows(&self) -> (Vec<usize>, i32) {
        let count = self.row_count();
        let first = (self.scroller.position / ROW_HEIGHT) as usize;
        let visible = if self.scroller.is_fixed() {
            FEWEST_ROWS
        } else {
            FEWEST_ROWS + 1
        };
        let rows = (first..first + visible).map(|row| row % count).collect();

        (rows, self.scroller.position % ROW_HEIGHT)
    }

    /// Returns where the player is.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the original drops the fraction"
    )]
    pub(crate) const fn bookmark(&self) -> Bookmark {
        Bookmark {
            selected: self.selected,
            scroll: self.scroller.target as i32,
        }
    }

    /// Lists what the player can do.
    pub(crate) fn choices(&self) -> Vec<Choice> {
        let rows = self.records.iter().map(|record| record.row);
        let read = rows
            .filter_map(|row| u16::try_from(row).ok())
            .map(Choice::Read);
        read.chain([Choice::Back]).collect()
    }

    /// Chooses the record with a row of the table, if the player has seen it.
    pub(crate) fn select(&mut self, row: i32) {
        let position = self.records.iter().position(|record| record.row == row);
        self.selected = position.unwrap_or(self.selected);
    }

    /// Goes through one pass of the main loop, and returns what the player wants.
    ///
    /// Buttons on the screen only work while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        input: Input,
        is_open: bool,
        lower: bool,
        sounds: &mut Sounds,
    ) -> Option<LibraryWish> {
        const INFO: u8 = 1;
        const BACK: u8 = 2;
        const STEADY: u32 = 5;
        const FASTEST: i32 = 0xf_ffff;

        self.passes += 1;
        self.scroller.scroll(input);
        if lower {
            self.listed = self.selected;
        }

        self.touch_row(input, sounds);
        self.spin = (self.spin - (self.spin >> 5)).clamp(0, FASTEST);
        if lower {
            self.named = self.selected;
        } else {
            self.upper_passes += 1;
            self.is_loading = self.shown != Some(self.selected);
            self.shown = Some(self.selected);
        }

        // The buttons light up one pass after the touch.
        for (button, number) in [(&mut self.info, INFO), (&mut self.back, BACK)] {
            let face = if self.touched == number {
                Face::Pressed
            } else {
                Face::Ready
            };
            button.show(face, STEADY);
        }

        let tap = input.tap.filter(|_| is_open);
        let touched = tap.map_or(0, |tap| hit(data, "ZA000", 0, tap));
        self.touched = touched;
        let wish = match touched {
            INFO => Some(LibraryWish::Read),
            BACK => Some(LibraryWish::Back),
            _ => None,
        };
        if wish.is_some() {
            sounds.reply(Reply::Press);
        }

        self.distance = self.next_distance;
        self.zoom(input);
        wish
    }

    fn touch_row(&mut self, input: Input, sounds: &mut Sounds) {
        let row = input
            .tap
            .filter(|[x, y]| (0x71..0xf0).contains(x) && (TOP + 1..0x98).contains(y))
            .and_then(|[_, y]| {
                usize::try_from((self.scroller.position - TOP + y) / ROW_HEIGHT).ok()
            });

        if let Some(row) = row.filter(|row| *row < self.records.len() && *row != self.selected) {
            self.selected = row;
            self.spin = PUSH;
            sounds.reply(Reply::Press);
        }
    }

    fn zoom(&mut self, input: Input) {
        let Zoom { step, limits, .. } = Zoom::of(self.category);

        if input.held.any(Buttons::R) {
            self.next_distance += step;
        }
        if input.held.any(Buttons::L) {
            self.next_distance -= step;
        }
        self.next_distance = self.next_distance.clamp(limits[0], limits[1]);
    }
}

/// Returns the group and the segment within it that tell more about a record.
pub(crate) fn text(category: Category, row: i32) -> Option<(u16, usize)> {
    const GROUP_SIZE: usize = 30;
    const GROUPS: [&[u16]; 4] = [
        &[939, 236, 938, 940, 930, 842, 935],
        &[499],
        &[681, 692, 664, 364, 716],
        &[845],
    ];

    let row = usize::try_from(row - 1).ok()?;
    let group = GROUPS[category as usize].get(row / GROUP_SIZE)?;
    Some((*group, row % GROUP_SIZE + 1))
}

/// Returns how large a ship is shown, from the length of its model.
///
/// Small ones are not shown as small as they are.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
fn ship_scale(length: i32) -> i32 {
    let length = length as f32;
    (345.0 * (4608.0 / length) + length * 0.01) as i32
}

/// Sorts records by the number that comes with each of them.
///
/// This leaves those with the same number in the order in which the original does.
fn sort(records: &mut [(i32, Record)]) {
    /// Size of a record in the original, which finds the middle of a list with it.
    const RECORD_SIZE: usize = 44;
    const ROUNDED_SIZE: usize = 64;

    let last = match records.len() {
        0 | 1 => return,
        count => count - 1,
    };
    if last == 1 {
        if records[0].0 > records[1].0 {
            records.swap(0, 1);
        }
        return;
    }

    records.swap(0, last * RECORD_SIZE / ROUNDED_SIZE);
    let pivot = records[0].0;
    let [mut low, mut high] = [1, last];
    loop {
        while low < last && records[low].0 < pivot {
            low += 1;
        }
        while records[high].0 > pivot {
            high -= 1;
        }
        if high <= low {
            break;
        }

        records.swap(low, high);
        low += 1;
        high -= 1;
        if low > high {
            break;
        }
    }

    records.swap(0, high);
    let (before, after) = records.split_at_mut(high);
    sort(before);
    sort(&mut after[1..]);
}
