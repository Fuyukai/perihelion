use serde::{Deserialize, Serialize};

use crate::{
    Buttons, DockShip, Input, SortKey,
    scroller::{Scroller, Track},
    sounds::{Reply, Sounds},
};

/// Where the list is on the screen.
const TOP: i32 = 32;
const BOTTOM: i32 = 0x98;
const ROW_HEIGHT: i32 = 24;
/// Rows that the list has at least, and that fit on the screen.
const FEWEST_ROWS: usize = 5;
/// Positions of the screens among the blends, and how fast these change.
pub(crate) const LOWER: usize = 0;
const UPPER: usize = 1;
pub(crate) const FADE: i32 = 2;
/// How far a model turns from one picture of the upper screen to the next.
pub(crate) const TURN: u16 = 0x32;
/// A blend that shows everything on a screen.
const SHOWN: i32 = 31;

/// A menu that opens over the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Menu {
    /// It has not been open since the page appeared.
    Untouched,
    /// It is open.
    Open,
    /// It has been closed.
    Closed,
}

impl Menu {
    /// Opens the menu or closes it, and tells whether it is open now.
    const fn toggle(&mut self) -> bool {
        let opens = !matches!(self, Self::Open);
        *self = if opens { Self::Open } else { Self::Closed };
        opens
    }

    /// Returns how it is after the page has appeared again.
    pub(crate) const fn reopened(self) -> Self {
        match self {
            Self::Open => Self::Open,
            Self::Untouched | Self::Closed => Self::Untouched,
        }
    }
}

/// What the player has chosen for the list, and the menus for that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    /// The class of the ships in the list, if it only has those of one class.
    pub class: Option<i32>,
    /// By what the list is sorted.
    pub key: SortKey,
    /// The menu with the classes.
    pub class_menu: Menu,
    /// The menu with what the list can be sorted by.
    pub key_menu: Menu,
}

impl Order {
    /// All ships, the most expensive ones first.
    pub(crate) const ALL: Self = Self {
        class: None,
        key: SortKey::Price,
        class_menu: Menu::Untouched,
        key_menu: Menu::Untouched,
    };

    /// Tells whether one of the menus covers the screen.
    pub(crate) fn has_open_menu(&self) -> bool {
        [self.class_menu, self.key_menu].contains(&Menu::Open)
    }
}

/// A row of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockRow {
    /// The ship in it, unless the row is empty.
    pub ship: Option<DockShip>,
    /// Whether the player has chosen it.
    pub is_selected: bool,
    /// Whether the player has enough money for it.
    pub is_affordable: bool,
}

/// How the page on the upper screen turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flip {
    /// The page disappears.
    Out,
    /// The other page appears.
    In,
}

/// A list of ships, and what the upper screen shows of the chosen one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Showroom {
    /// The ships in the list.
    pub ships: Vec<DockShip>,
    /// Position of the chosen ship in the list.
    pub selected: usize,
    /// The ship whose values the upper screen shows.
    pub shown: Option<DockShip>,
    /// Row of the ship whose model is loaded in the table of ships.
    pub model: Option<i32>,
    /// The model to load after the next picture of the upper screen.
    pub next_model: Option<i32>,
    /// Whether another model is still being loaded.
    pub is_loading: bool,
    /// The rows that are in view.
    pub rows: Vec<DockRow>,
    /// How far the list has moved.
    pub scroller: Scroller,
    /// Which ships the list has, and in what order.
    pub order: Order,
    /// Whether the upper screen shows the second page about a ship.
    pub shows_drawing: bool,
    /// How much of the pages on the lower and the upper screen shows, up to 31.
    pub blends: [i32; 2],
    /// Where the model is, along the line of sight.
    pub distance: i32,
    /// How far the model has turned.
    pub angle: u16,
    /// Passes so far.
    pub passes: u32,
    /// Position in the list of the last ship whose model was asked for.
    last: Option<usize>,
}

impl Showroom {
    /// Creates a list that no ships are in yet.
    pub(crate) fn new() -> Self {
        const START: i32 = -0x1_0000;

        let track = Track {
            length: 0,
            span: 96,
            grip: 24,
            top: TOP,
            bottom: BOTTOM,
            step: 2,
            row: ROW_HEIGHT,
        };

        Self {
            ships: Vec::new(),
            selected: 0,
            shown: None,
            model: None,
            next_model: None,
            is_loading: false,
            rows: Vec::new(),
            scroller: Scroller::new(track, 0),
            order: Order::ALL,
            shows_drawing: false,
            blends: [SHOWN; 2],
            distance: START,
            angle: 0,
            passes: 0,
            last: None,
        }
    }

    /// Returns the number of rows in the list, of which some can be empty.
    pub fn row_count(&self) -> usize {
        self.ships.len().max(FEWEST_ROWS)
    }

    /// Returns the chosen ship as it is in the list.
    pub(crate) fn chosen(&self) -> Option<&DockShip> {
        self.ships.get(self.selected)
    }

    /// Tells whether the whole of the lower screen shows.
    pub(crate) const fn is_ready(&self) -> bool {
        self.blends[LOWER] == SHOWN
    }

    /// Tells whether the whole of both screens shows.
    pub(crate) fn is_still(&self) -> bool {
        self.blends == [SHOWN; 2]
    }

    /// Changes how much of the pages on a screen shows, and returns it.
    pub(crate) fn fade(&mut self, screen: usize, step: i32) -> i32 {
        self.blends[screen] = (self.blends[screen] + step).clamp(0, SHOWN);
        self.blends[screen]
    }

    /// Turns the page on the upper screen, and returns how that goes on if it is not over.
    pub(crate) fn turn_page(&mut self, flip: Flip) -> Option<Flip> {
        match flip {
            Flip::Out if self.fade(UPPER, -FADE) == 0 => {
                self.shows_drawing = !self.shows_drawing;
                Some(Flip::In)
            }
            Flip::In if self.fade(UPPER, FADE) == SHOWN => None,
            _ => Some(flip),
        }
    }

    /// Puts ships into the list.
    pub(crate) fn fill(&mut self, ships: Vec<DockShip>) {
        self.ships = ships;
        let rows = i32::try_from(self.row_count() - FEWEST_ROWS).unwrap_or_default();
        self.scroller.stretch(rows * ROW_HEIGHT);
    }

    /// Looks at the chosen ship.
    pub(crate) fn look(&mut self) {
        self.shown = self.chosen().cloned();
        if self.last.replace(self.selected) != Some(self.selected)
            && let Some(ship) = &self.shown
        {
            self.next_model = Some(ship.kind);
        }
    }

    /// Chooses the first ship, whichever that is now.
    pub(crate) const fn start_over(&mut self) {
        self.selected = 0;
        self.last = None;
    }

    /// Lets the player look through the list, whose ships cost something if there is a `purse`.
    pub(crate) fn browse(
        &mut self,
        input: Input,
        lower: bool,
        purse: Option<i32>,
        sounds: &mut Sounds,
    ) {
        self.scroller.scroll(input);
        if lower {
            self.rows = self.visible_rows(purse);
        }

        let row = input
            .tap
            .filter(|[x, y]| (0x71..0xf0).contains(x) && (TOP + 1..BOTTOM).contains(y))
            .and_then(|[_, y]| {
                usize::try_from((self.scroller.position - TOP + y) / ROW_HEIGHT).ok()
            });
        if let Some(row) = row.filter(|row| *row < self.ships.len() && *row != self.selected) {
            self.selected = row;
            sounds.reply(Reply::Press);
        }
    }

    fn visible_rows(&self, purse: Option<i32>) -> Vec<DockRow> {
        let count = self.row_count();
        let first = (self.scroller.position / ROW_HEIGHT) as usize;
        let visible = if self.scroller.is_fixed() {
            FEWEST_ROWS
        } else {
            FEWEST_ROWS + 1
        };
        let is_affordable = |ship: &DockShip| purse.is_none_or(|purse| ship.price <= purse);

        (first..first + visible)
            .map(|row| row % count)
            .map(|row| DockRow {
                ship: self.ships.get(row).cloned(),
                is_selected: row == self.selected,
                is_affordable: self.ships.get(row).is_some_and(is_affordable),
            })
            .collect()
    }

    /// Opens or closes the menus of the list.
    pub(crate) fn open_menus(&mut self, touched: u8, sounds: &mut Sounds) {
        const SORT_MENU: u8 = 3;
        const CLASS_MENU: u8 = 4;

        let menu = match touched {
            SORT_MENU => &mut self.order.key_menu,
            CLASS_MENU => &mut self.order.class_menu,
            _ => return,
        };

        if menu.toggle() {
            self.scroller.reset();
        }
        self.selected = 0;
        sounds.reply(Reply::Press);
    }

    /// Lets the player choose in the menus of the list that are open.
    pub(crate) fn choose_order(&mut self, touched: u8, sounds: &mut Sounds) {
        const FIRST_KEY: u8 = 6;
        const FIRST_CLASS: u8 = 15;
        const CLASS_COUNT: u8 = 5;

        let class = touched.checked_sub(FIRST_CLASS);
        let class =
            class.filter(|class| self.order.class_menu == Menu::Open && *class <= CLASS_COUNT);
        let class = class.map(|class| (class < CLASS_COUNT).then_some(i32::from(class)));
        let key = touched.checked_sub(FIRST_KEY);
        let key = key.and_then(|key| SortKey::ALL.get(usize::from(key)));
        let key = key.filter(|_| self.order.key_menu == Menu::Open).copied();

        let class = class.filter(|class| *class != self.order.class);
        let key = key.filter(|key| *key != self.order.key);
        if class.is_none() && key.is_none() {
            return;
        }

        self.order.class = class.unwrap_or(self.order.class);
        self.order.key = key.unwrap_or(self.order.key);
        self.start_over();
        self.scroller.reset();
        sounds.reply(Reply::Press);
    }

    /// Finishes a pass that draws the upper screen, on which the player moves the model.
    pub(crate) fn finish(&mut self, input: Input) {
        const STEP: i32 = 0x1000;
        const LIMITS: [i32; 2] = [-0x3_0000, -0x8000];

        if input.held.any(Buttons::R) {
            self.distance += STEP;
        }
        if input.held.any(Buttons::L) {
            self.distance -= STEP;
        }
        self.distance = self.distance.clamp(LIMITS[0], LIMITS[1]);

        self.is_loading = self.next_model.is_some();
        self.model = self.next_model.take().or(self.model);
    }
}
