use std::{collections::BTreeMap, sync::Arc};

use perihelion_game::{
    Bill, Button, Cursor, DockPage, DockRow, DockShip, Face, Game, GameData, Inquiry, Labels,
    Light, Menu, Order, Question, ShipMenu,
};
use perihelion_graphics::{
    Backdrop, Camera, Command, Fade, Lens, List, Object, Picture, Plane, SpriteSheet,
};

use crate::{
    Shot, ViewError,
    glimmer::Glimmer,
    panel::{Digits, PairDigits, number, paint, pairs},
    props::{Prop, aim, fitting_size, load_prop, look_through, reset, stand},
    sky::{Sky, UPPER},
    stage::load,
};

const LIST_PRIORITY: u8 = 0;
const PAGE_PRIORITY: u8 = 1;
const FRAME_PRIORITY: u8 = 2;
const FRAME_BANK: u8 = 0;
const PAGE_BANK: u8 = 6;
const LIST_BANK: u8 = 9;

/// The grid behind a ship, and effects, which take up memory.
const STAGE: &str = "A001";
const EFFECTS: [&str; 5] = ["E000", "E001", "E002", "E003", "E004"];
/// How far what is far away moves on the lower and the upper screen.
const SHIFTS: [i32; 2] = [-0x188, 0x188];

const DISTANCE: i32 = 256;
const LENS: Lens = Lens {
    angle: [0x2c7, 0xfc2],
    range: [0x800, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1e9b,
    shift: 0,
};
/// The part of the upper screen in which a ship shows.
const WINDOW: [u8; 4] = [4, 0x60, 0x88, 0xa5];
/// How far a ship turns with the clock.
const TURN: u16 = 0x32;
const SCALE: f32 = 4.0;

/// The colour of a screen where nothing else is.
const BACKING: u16 = 0x1880;

const DIGITS: Digits = Digits { zero: 0, blank: 10 };

/// Something that is loaded for a ship.
#[derive(Debug)]
struct Exhibit {
    kind: i32,
    prop: Prop,
    glimmer: Glimmer,
}

/// Draws the shipyard.
#[derive(Debug)]
pub struct ShipMenuView {
    /// What is behind the list, the keyboard, and the changes to a ship.
    frames: [Backdrop; 3],
    /// Both pages about a ship.
    pages: [Backdrop; 2],
    list: Backdrop,
    signs: SpriteSheet,
    sky: Option<Box<Sky>>,
    /// The light on ships, which is that of the space port.
    light: Light,
    exhibit: Option<Exhibit>,
}

impl ShipMenuView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/N000OBJ.obd";

        Ok(Self {
            frames: [
                load(data, "N000BG1")?,
                load(data, "N001BG1")?,
                load(data, "N003BG1")?,
            ],
            pages: [load(data, "N000BG2")?, load(data, "N001BG2")?],
            list: load(data, "N000BG3")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            sky: None,
            light: Light::default(),
            exhibit: None,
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
        let commands = self.commands(data, game, menu, layer)?;
        let picture = self.picture(game, menu, layer);
        // The original draws a scene for the lower screen too, but does not show it.
        let sky = self.sky.as_mut().filter(|_| layer == UPPER);
        let scene = sky.map(|sky| {
            if let Some(exhibit) = &self.exhibit {
                let clock = game.world.clock.wrapping_sub(1);
                let memory = Arc::make_mut(&mut sky.memory);
                exhibit.glimmer.show(memory, Some(clock));
            }
            sky.record(commands)
        });

        Ok(Shot::new(scene, picture))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        menu: &ShipMenu,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let area = game.world.area;
        let light = game.world.site.orbit.light;
        let mut sky = match self.sky.take() {
            Some(sky) if sky.area == area && self.light == light => sky,
            _ => {
                let mut sky = Sky::load(data, area, &[STAGE], &EFFECTS)?;
                sky.shifts = SHIFTS;
                sky.light(light);
                self.light = light;
                self.exhibit = None;
                Box::new(sky)
            }
        };

        // The original counts a picture of the upper screen after it has drawn it.
        let clock = game.world.clock.wrapping_sub(u32::from(layer == UPPER));
        let mut commands = Vec::new();
        if layer == UPPER {
            let ship = menu.shown.as_ref().filter(|_| !menu.is_loading);
            if let Some((ship, kind)) = ship.zip(menu.model) {
                self.load(data, &mut sky, kind)?;
                self.show(menu, Some(ship), &sky, clock, &mut commands);
            } else {
                self.show(menu, None, &sky, clock, &mut commands);
            }
        }

        commands.extend(sky.commands(menu.passes, clock, layer));
        commands.push(Command::Swap);
        self.sky = Some(sky);
        Ok(commands)
    }

    /// Loads the model of a ship, unless it is there.
    fn load(&mut self, data: &GameData, sky: &mut Sky, kind: i32) -> Result<(), ViewError> {
        if self.exhibit.as_ref().is_some_and(|old| old.kind == kind) {
            return Ok(());
        }

        let name = format!("S{kind:03}");
        let memory = Arc::make_mut(&mut sky.memory);
        let skins = &mut BTreeMap::new();
        let prop = load_prop(data, &name, false, memory, &mut sky.shelf.clone(), skins)?;
        self.exhibit = Some(Exhibit {
            kind,
            glimmer: Glimmer::ship(memory, prop.skin),
            prop,
        });
        Ok(())
    }

    /// Adds the commands that draw a ship and the grid behind it.
    fn show(
        &self,
        menu: &ShipMenu,
        ship: Option<&DockShip>,
        sky: &Sky,
        clock: u32,
        commands: &mut Vec<Command>,
    ) {
        let camera = Camera::around([0; 3], [0; 2], DISTANCE);
        commands.extend(reset());
        commands.extend(aim(&camera));
        commands.push(Command::Viewport(WINDOW));
        commands.extend(look_through(&LENS));

        if let Some((ship, Exhibit { prop, .. })) = ship.zip(self.exhibit.as_ref()) {
            let angle = (clock as u16).wrapping_mul(TURN);
            let mut poses = stand(prop, None, [0, 0, menu.distance], angle);
            if let Some(root) = poses.first_mut() {
                root.scale = [(SCALE * fitting_size(ship.length)) as i32; 3];
            }
            prop.model.draw(&poses, &camera, prop.skin, None, commands);
        }

        let stage = &sky.props[0];
        let poses = stand(stage, None, [0; 3], 0);
        stage
            .model
            .draw(&poses, &camera, stage.skin, None, commands);
    }

    fn picture(&self, game: &Game, menu: &ShipMenu, layer: usize) -> Picture {
        let mut picture = Picture::default();
        let frame = match menu.page {
            DockPage::Yard | DockPage::Fleet => &self.frames[0],
            DockPage::Naming => &self.frames[1],
            DockPage::Refit => &self.frames[2],
        };
        let page = &self.pages[usize::from(menu.shows_drawing)];
        let glow = blend(menu.blends[layer]);
        let mut list = self.list.plane(LIST_PRIORITY, LIST_BANK);

        if layer == UPPER {
            let mut plane = page.plane(PAGE_PRIORITY, PAGE_BANK);
            plane.glow = Some(glow);
            describe(page, &mut plane, menu);
            name(&self.list, &mut list, menu);
            picture.planes = vec![(list, Fade::default()), (plane, Fade::default())];
        } else {
            let mut plane = frame.plane(FRAME_PRIORITY, FRAME_BANK);
            plane.glow = Some(glow);
            write_frame(frame, &mut plane, menu);
            if menu.page != DockPage::Refit {
                list.glow = Some(glow);
                write_list(&self.list, &mut list, menu);
                picture.planes.push((list, Fade::default()));
            }

            picture.planes.push((plane, Fade::default()));
            picture.object_tiles.clone_from(&self.signs.tiles);
            picture.objects = self.signs(game, menu);
            picture.object_palette.load(0, &self.signs.palette);
            picture.object_glow = Some(glow);
            picture.glows_alone = true;
        }

        let palette = &mut picture.plane_palette;
        palette.load(FRAME_BANK, &frame.palette);
        palette.load(FRAME_BANK, &[BACKING]);
        palette.load(PAGE_BANK, &page.palette);
        palette.load(LIST_BANK, &self.list.palette);
        picture
    }

    /// Returns a question to the player, and the knob of the list or the cursor in a name.
    fn signs(&self, game: &Game, menu: &ShipMenu) -> Vec<Object> {
        const KNOB_LEFT: i32 = 0xf0;
        const CURSOR: usize = 0x11;
        const NAME_LEFT: i32 = 0x50;
        const NAME_TOP: i32 = 0x10;
        const LETTER: i32 = 8;

        let inquiry = menu.inquiry.filter(|inquiry| inquiry.is_visible);
        let mark = match menu.page {
            DockPage::Yard | DockPage::Fleet if !game.is_leaving() => {
                let knob = usize::from(menu.scroller.is_fixed());
                Some((knob, 0, [KNOB_LEFT, menu.scroller.knob()]))
            }
            DockPage::Naming => menu.naming.cursor.map(|Cursor { place, age }| {
                let left = NAME_LEFT + i32::try_from(place).unwrap_or_default() * LETTER;
                (CURSOR, age, [left, NAME_TOP])
            }),
            _ => None,
        };

        let place = inquiry.map_or(0, |inquiry| inquiry.offset);
        inquiry
            .map(parts)
            .into_iter()
            .flatten()
            .map(|(animation, age)| (animation, age, [place, 0]))
            .chain(mark)
            .flat_map(|(animation, age, at)| self.signs.objects(animation, age, at))
            .collect()
    }
}

/// Returns the brightness of something that fades, and that of what is behind it.
fn blend(value: i32) -> [i32; 2] {
    const FULL: i32 = 16;
    const WHOLE: i32 = 31;

    [value.min(FULL), (WHOLE - value).min(FULL)]
}

/// Lists the animations that make up a question, from front to back, and how old they are.
fn parts(inquiry: Inquiry) -> [(usize, u32); 3] {
    /// Passes from one picture of a screen to the next.
    const PERIOD: u32 = 2;
    const YES: usize = 0xb;
    const NO: usize = 0xd;

    let press = |button: usize, answer: bool| match inquiry.leaving {
        Some(passes) if inquiry.answer == Some(answer) => (button + 1, passes / PERIOD),
        _ => (button, 0),
    };
    let text = match inquiry.question {
        Question::Buy => 2,
        Question::Leave => 3,
        Question::AcceptName => 4,
        Question::FinishRefit => 5,
        Question::CancelRefit => 6,
        Question::CancelNaming => 7,
        Question::Clear => 8,
        Question::Sell => 9,
    };

    [(text, 0), press(YES, true), press(NO, false)]
}

/// Writes the name of the chosen ship, and what it is.
fn name(backdrop: &Backdrop, plane: &mut Plane, menu: &ShipMenu) {
    const NOTHING: i32 = 0x27c;
    const KINDS: i32 = 0x27c;
    const CLASSES: i32 = 0x276;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    let Some(ship) = &menu.labels.ship else {
        show(NOTHING, [0, 0]);
        return;
    };

    show(CLASSES + ship.class, [0xd, 1]);
    show(KINDS + ship.kind, [1, 1]);
    let name = match menu.page {
        DockPage::Yard | DockPage::Naming => menu.naming.name,
        DockPage::Fleet | DockPage::Refit => ship.name,
    };
    for (code, x) in name.into_iter().zip(0x13..) {
        show(code.into(), [x, 1]);
    }
}

/// Writes what is known of the chosen ship.
fn describe(backdrop: &Backdrop, plane: &mut Plane, menu: &ShipMenu) {
    const NOTHING: [i32; 2] = [0xc, 0xd];
    const DRAWINGS: i32 = 0xf;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    let Some(ship) = &menu.shown else {
        for animation in NOTHING {
            show(animation, [0, 0]);
        }
        return;
    };

    if menu.shows_drawing {
        show(DRAWINGS + ship.kind, [6, 0xe]);
        for (value, y) in ship.size.into_iter().zip([6, 8, 10]) {
            number(&mut show, value, 5, DIGITS, [0x18, y]);
        }
    } else {
        write_values(&mut show, ship);
    }
}

fn write_values(show: &mut impl FnMut(i32, [i32; 2]), ship: &DockShip) {
    const FIGHTERS: i32 = 0xfe;
    const RED: Digits = Digits {
        zero: 0x122,
        blank: 300,
    };
    /// Positions of the values and of their differences, and how many digits these have.
    const LEFT: ([i32; 2], usize) = ([8, 0xc], 4);
    const RIGHT: ([i32; 2], usize) = ([0x16, 0x1b], 5);
    const PLACES: [(([i32; 2], usize), i32); 9] = [
        (LEFT, 0xe),
        (LEFT, 0x10),
        (([9, 0xc], 3), 0x12),
        (([9, 0xc], 3), 0x14),
        (([9, 0xc], 3), 0x16),
        (RIGHT, 0xe),
        (RIGHT, 0x10),
        (RIGHT, 0x12),
        (RIGHT, 0x14),
    ];
    const FIRST_RIGHT: usize = 5;

    let [mounts, large_mounts] = ship
        .mounts
        .map(|count| i32::try_from(count).unwrap_or_default());
    let [needed, room] = ship.crew;
    number(show, mounts, 1, DIGITS, [0x1d, 5]);
    number(show, large_mounts, 1, DIGITS, [0x1b, 5]);
    number(show, ship.hangars, 2, DIGITS, [0x1c, 7]);
    number(show, needed, 5, DIGITS, [0x19, 9]);
    let digits = if room < needed { RED } else { DIGITS };
    number(show, room, 5, digits, [0x19, 0xb]);
    number(show, ship.fighter_count, 2, DIGITS, [0x1c, 0x16]);
    show(FIGHTERS + ship.fighters, [0x13, 0x16]);

    for (index, (pair, place)) in ship.values.into_iter().zip(PLACES).enumerate() {
        let [usual, own] = pair;
        let (([x, change_x], width), y) = place;
        number(show, own, width, DIGITS, [x, y]);

        let (arrows, width) = if index < FIRST_RIGHT {
            (0xf5, 4)
        } else {
            (0xf6, 6)
        };
        let look = match own - usual {
            0 => 2,
            1.. => 0,
            _ => 1,
        };
        show(arrows + look * 2, [change_x, y]);
        let digits = PairDigits {
            zeros: look * 0x71 + 0xf,
            ..PairDigits::from(0xe)
        };
        pairs(show, own - usual, width, digits, [change_x, y + 1]);
    }
}

/// Writes the part of the list that is in view, or the name of a ship above the keyboard.
fn write_list(backdrop: &Backdrop, plane: &mut Plane, menu: &ShipMenu) {
    const LOWER_TOP: i32 = 256;
    const ROW_HEIGHT: i32 = 24;
    const TOP: i32 = 0x24;
    const HEIGHT: i32 = 3;
    const ROWS: std::ops::Range<usize> = 0x20..0x98;
    const NAME_AT: [i32; 2] = [10, 0x22];

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    if menu.page == DockPage::Naming {
        let [left, y] = NAME_AT;
        for (code, x) in menu.naming.name.into_iter().zip(left..) {
            show(code.into(), [x, y]);
        }
        plane.scroll[1] = LOWER_TOP;
        plane.window = Some([0x50..0xb0, 0x10..0x20]);
        return;
    }

    for (row, y) in menu.rows.iter().zip((TOP..).step_by(HEIGHT as usize)) {
        if menu.page == DockPage::Yard {
            write_offer(&mut show, row, y);
        } else {
            write_own(&mut show, row, y);
        }
    }

    let left = if menu.page == DockPage::Yard {
        0x70
    } else {
        0x78
    };
    let scroll = menu.scroller.position % ROW_HEIGHT;
    plane.window = Some([left..0xf0, ROWS]);
    plane.scroll[1] = LOWER_TOP + scroll;
    plane.list = Some(List {
        passed: menu.scroller.position - scroll,
        start: LOWER_TOP,
    });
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

/// Writes one of the player's ships.
fn write_own(show: &mut impl FnMut(i32, [i32; 2]), row: &DockRow, y: i32) {
    const LEFT: i32 = 0xf;
    const PANELS: i32 = 0x523;
    const NOTHING: i32 = 0x525;
    const NUMBERS: i32 = 0x507;
    const CLASSES: i32 = 0x853;
    const FIXED: i32 = 0x867;
    const LETTERS: i32 = 0x7e;

    let Some(ship) = &row.ship else {
        show(NOTHING, [LEFT, y]);
        return;
    };
    let look = i32::from(row.is_selected);
    let class = if ship.is_fixed {
        FIXED
    } else {
        CLASSES + 4 * ship.class
    };

    show(PANELS + look, [LEFT, y]);
    show(class + look, [LEFT + 2, y + 2]);
    show(NUMBERS + look + 4 * ship.order, [LEFT, y]);
    for (code, x) in ship.name.into_iter().zip(LEFT + 2..) {
        show(LETTERS * (look + 1) + i32::from(code), [x, y]);
    }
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
        DockPage::Yard | DockPage::Fleet => write_menus(&mut show, labels.order),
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

/// Writes by what the list is sorted, and which ships it has.
fn write_menus(show: &mut impl FnMut(i32, [i32; 2]), order: Order) {
    const ALL_CLASSES: i32 = 5;

    let class = order.class.unwrap_or(ALL_CLASSES);
    let key = order.key as i32;
    for (state, chosen, [open, closed, entries, heading]) in [
        (order.class_menu, class, [0x3b, 0x3d, 0x3f, 0x5a]),
        (order.key_menu, key, [0x21, 0x23, 0x25, 0x4f]),
    ] {
        let panels = match state {
            Menu::Untouched => None,
            Menu::Open => Some(open),
            Menu::Closed => Some(closed),
        };
        for panel in panels.into_iter().flat_map(|panel| [panel, panel + 1]) {
            show(panel, [0, 0]);
        }
        if state == Menu::Open {
            for (entry, animation) in (0..6).zip((entries..).step_by(2)) {
                show(animation + i32::from(entry == chosen), [0, 0]);
            }
        }
        show(heading + chosen, [0, 0]);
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
