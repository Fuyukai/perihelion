use perihelion_game::{
    Bill, Button, Cursor, DockPage, DockRow, Face, Game, GameData, Labels, Question, ShipMenu,
};
use perihelion_graphics::{Backdrop, Command, Picture, Plane, Window};

use crate::{
    Shot, ViewError,
    panel::{PairDigits, number, paint, pairs},
    showroom::{
        ANSWERS, DIGITS, STAGE, ShowroomView, Sign, knob, question, write_menus, write_own,
        write_rows,
    },
    sky::UPPER,
    stage::load,
};

/// Draws the shipyard.
#[derive(Debug)]
pub struct ShipMenuView {
    /// What is behind the list, the keyboard, and the changes to a ship.
    frames: [Backdrop; 3],
    room: ShowroomView,
}

impl ShipMenuView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            frames: [
                load(data, "N000BG1")?,
                load(data, "N001BG1")?,
                load(data, "N003BG1")?,
            ],
            room: ShowroomView::new(data, "N000BG3", "N000OBJ", &[STAGE])?,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        menu: &ShipMenu,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let picture = if layer == UPPER {
            self.upper(menu)
        } else {
            self.lower(game, menu)
        };
        self.room.arrange(data, game, &menu.room, layer, picture)
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        menu: &ShipMenu,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        self.room.commands(data, game, &menu.room, layer)
    }

    fn upper(&self, menu: &ShipMenu) -> Picture {
        let title = menu.labels.ship.as_ref().map(|ship| {
            let name = match menu.page {
                DockPage::Yard | DockPage::Naming => menu.naming.name,
                DockPage::Fleet | DockPage::Refit => ship.name,
            };
            (ship, name)
        });
        self.room.upper(&menu.room, title)
    }

    fn lower(&self, game: &Game, menu: &ShipMenu) -> Picture {
        let frame = match menu.page {
            DockPage::Yard | DockPage::Fleet => &self.frames[0],
            DockPage::Naming => &self.frames[1],
            DockPage::Refit => &self.frames[2],
        };
        let has_list = menu.page != DockPage::Refit;

        self.room.lower(
            &menu.room,
            frame,
            |plane| write_frame(frame, plane, menu),
            has_list.then_some(|list: &Backdrop, plane: &mut Plane| write_list(list, plane, menu)),
            signs(game, menu),
        )
    }
}

/// Lists a question to the player, and the knob of the list or the cursor in a name.
fn signs(game: &Game, menu: &ShipMenu) -> Vec<Sign> {
    const CURSOR: usize = 0x11;
    const NAME_LEFT: i32 = 0x50;
    const NAME_TOP: i32 = 0x10;
    const LETTER: i32 = 8;

    let mark = match menu.page {
        DockPage::Yard | DockPage::Fleet if !game.is_leaving() => Some(knob(&menu.room.scroller)),
        DockPage::Naming => menu.naming.cursor.map(|Cursor { place, age }| {
            let left = NAME_LEFT + i32::try_from(place).unwrap_or_default() * LETTER;
            (CURSOR, age, [left, NAME_TOP])
        }),
        _ => None,
    };

    let asked = menu.inquiry.iter();
    asked
        .flat_map(|inquiry| question(inquiry, text(inquiry.question), ANSWERS))
        .chain(mark)
        .collect()
}

/// Returns the animation with the text of a question.
const fn text(question: Question) -> usize {
    match question {
        Question::Buy => 2,
        Question::Leave => 3,
        Question::AcceptName => 4,
        Question::FinishRefit => 5,
        Question::CancelRefit => 6,
        Question::CancelNaming => 7,
        Question::Clear => 8,
        Question::Sell => 9,
    }
}

/// Writes the part of the list that is in view, or the name of a ship above the keyboard.
fn write_list(backdrop: &Backdrop, plane: &mut Plane, menu: &ShipMenu) {
    const LOWER_TOP: i32 = 256;
    const NAME_AT: [i32; 2] = [10, 0x22];
    const OFFERS_LEFT: usize = 0x70;
    const OWN_LEFT: usize = 0x78;

    let room = &menu.room;
    match menu.page {
        DockPage::Yard => write_rows(backdrop, plane, room, OFFERS_LEFT, |mut show, row, y| {
            write_offer(&mut show, row, y);
        }),
        DockPage::Naming => {
            let [left, y] = NAME_AT;
            for (code, x) in menu.naming.name.into_iter().zip(left..) {
                paint(backdrop, plane, code.into(), 0, [x, y]);
            }
            plane.scroll[1] = LOWER_TOP;
            plane.window = Some(Window::Within([0x50..0xb0, 0x10..0x20]));
        }
        DockPage::Fleet | DockPage::Refit => {
            write_rows(backdrop, plane, room, OWN_LEFT, |mut show, row, y| {
                write_own(&mut show, row, y);
            });
        }
    }
}

/// Writes a ship that is for sale.
fn write_offer(show: &mut impl FnMut(i32, [i32; 2]), row: &DockRow, y: i32) {
    const LEFT: i32 = 0xe;
    const PANELS: i32 = 0x51f;
    const NOTHING: i32 = 0x521;
    const NAMES: i32 = 0x52e;
    const NAME_COUNT: i32 = 0xc9;
    const NEW_SIGNS: i32 = 0x503;
    const CLASSES: i32 = 0x853;
    const PRICES: i32 = 838;
    const PRICE_COUNT: i32 = 110;

    let Some(ship) = &row.ship else {
        show(NOTHING, [LEFT, y]);
        return;
    };
    let look = i32::from(row.is_selected) + 2 * i32::from(!row.is_affordable);
    let digits = PairDigits {
        zeros: PRICES + look * PRICE_COUNT,
        blank: None,
        minus: None,
    };

    show(PANELS + look, [LEFT, y]);
    show(NAMES + look * NAME_COUNT + ship.kind, [LEFT + 2, y]);
    show(NEW_SIGNS + look + 4 * i32::from(!ship.is_new), [LEFT, y]);
    show(CLASSES + look + 4 * ship.class, [LEFT + 2, y + 2]);
    pairs(show, ship.price, 8, digits, [LEFT + 11, y + 2]);
}

/// Writes the buttons and the sums of the lower screen.
fn write_frame(backdrop: &Backdrop, plane: &mut Plane, menu: &ShipMenu) {
    let mut show =
        |animation: i32, age: u32, at: [i32; 2]| paint(backdrop, plane, animation, age, at);
    let mut press = |animations: [i32; 3], button: Button| {
        let animation = match button.face {
            Face::Ready => animations[0],
            Face::Pressed => animations[1],
            Face::Off => animations[2],
        };
        show(animation, button.age, [0, 0]);
    };
    let labels = &menu.labels;
    let buttons = &labels.buttons;

    match menu.page {
        DockPage::Yard => {
            press([0x10, 0x11, 0x12], buttons.buy);
            press([0x16, 0x17, 0x16], buttons.back);
        }
        DockPage::Fleet => {
            const HEADINGS: [i32; 2] = [0xf, 0xe];

            press([0x13, 0x14, 0x15], buttons.remodel);
            press([0x1e, 0x1f, 0x20], buttons.sell);
            press([0x1c, 0x1d, 0x1c], buttons.flip);
            // This button stays as it is while the scene disappears.
            press(
                [0x16, 0x17, 0x16],
                Button {
                    age: 0,
                    ..buttons.back
                },
            );
            for heading in HEADINGS {
                show(heading, 0, [0, 0]);
            }
        }
        DockPage::Naming => {
            const TABS: std::ops::Range<i32> = 0..4;
            const VARIANTS: [i32; 2] = [0x18, 0x1f];

            let naming = &labels.naming;
            press([8, 9, 0x10], naming.accept);
            press([0xa, 0xb, 0xa], naming.back);
            press([0xc, 0xd, 0xc], naming.clear);
            press([0xe, 0xf, 0xe], naming.flip);
            for animation in TABS.chain(VARIANTS) {
                show(animation, 0, [0, 0]);
            }
            if let Some((number, age)) = naming.key {
                show(key(number), age, [0, 0]);
            }
        }
        DockPage::Refit => {
            press([0xe, 0xf, 0xe], buttons.finish);
            press([0x10, 0x11, 0x10], buttons.cancel);
            press([0x12, 0x13, 0x12], buttons.clear);
            press([0x14, 0x15, 0x14], buttons.flip);
            for (animation, button) in (0x1a..).step_by(2).zip(buttons.parts) {
                press([animation, animation + 1, 0x20], button);
            }
        }
    }

    let mut show = |animation: i32, at: [i32; 2]| show(animation, 0, at);
    match menu.page {
        DockPage::Yard | DockPage::Fleet => {
            const KEY_PANELS: [i32; 2] = [0x21, 0x23];

            write_menus(&mut show, labels.order, KEY_PANELS);
        }
        DockPage::Naming => return,
        DockPage::Refit => write_changes(&mut show, labels.bill),
    }
    write_sums(&mut show, menu.page, labels);
}

/// Returns the animation of a key that has been pressed.
fn key(number: usize) -> i32 {
    const ERASE: usize = 9;
    const SPACE: usize = 10;
    const KEYS: i32 = 0x1b;

    match number {
        ERASE => 0x20,
        SPACE => 0x21,
        _ => KEYS + i32::try_from(number).unwrap_or_default(),
    }
}

/// Writes what the changes to each part of a ship cost.
fn write_changes(show: &mut impl FnMut(i32, [i32; 2]), bill: Bill) {
    const LEFT: i32 = 0x1a;
    const BLANK: i32 = 0x100;
    const ZERO: i32 = 0xff;

    for ((spent, returned), y) in bill.spent.into_iter().zip(bill.returned).zip([8, 12, 16]) {
        let change = spent - returned;
        if change == 0 {
            for (animation, x) in [BLANK, BLANK, BLANK, ZERO].into_iter().zip(LEFT..) {
                show(animation, [x, y]);
            }
            continue;
        }

        let digits = PairDigits {
            zeros: if change < 0 { 0x90 } else { 0x21 },
            blank: Some(BLANK),
            minus: Some(0xfe),
        };
        pairs(show, change, 8, digits, [LEFT, y]);
    }
}

/// Writes how much money the player has, and what is left of it after the deal.
fn write_sums(show: &mut impl FnMut(i32, [i32; 2]), page: DockPage, labels: &Labels) {
    const LEFT: i32 = 5;
    const LIMIT: i32 = 99_999_999;

    let &Labels {
        credits,
        price,
        bill,
        ..
    } = labels;
    let value = labels.ship.as_ref().map_or(0, |ship| ship.price);
    let spent = bill.spent.iter().sum::<i32>() + price;
    let returned: i32 = bill.returned.iter().sum();

    let sums = match page {
        DockPage::Yard => vec![credits, spent, credits - spent],
        DockPage::Fleet => vec![credits, value, credits - spent + value],
        DockPage::Naming => Vec::new(),
        DockPage::Refit => vec![credits, spent, returned, credits + returned - spent],
    };
    for (sum, y) in sums.into_iter().zip((0..).step_by(2)) {
        number(show, sum.clamp(0, LIMIT), 8, DIGITS, [LEFT, y]);
    }
}
