use std::{collections::BTreeMap, sync::Arc};

use perihelion_game::{
    DockRow, DockShip, Game, GameData, Inquiry, Light, Menu, Order, Scroller, Showroom,
};
use perihelion_graphics::{
    Backdrop, Camera, Command, Fade, Lens, List, Object, Picture, Plane, SpriteSheet, Window,
};

use crate::{
    Shot, ViewError,
    glimmer::Glimmer,
    panel::{Digits, PairDigits, number, paint, pairs},
    props::{Prop, Shelf, aim, fitting_size, load_prop, look_through, reset, stand},
    sky::{Sky, UPPER},
    stage::load,
};

const LIST_PRIORITY: u8 = 0;
const PAGE_PRIORITY: u8 = 1;
const FRAME_PRIORITY: u8 = 2;
const FRAME_BANK: u8 = 0;
const PAGE_BANK: u8 = 6;
const LIST_BANK: u8 = 9;
/// Position of the lower screen among the blends.
const LOWER: usize = 0;

/// The grid behind a ship, and effects, which take up memory.
pub const STAGE: &str = "A001";
const EFFECTS: [&str; 5] = ["E000", "E001", "E002", "E003", "E004"];
/// How far what is far away moves on the lower and the upper screen.
pub const SHIFTS: [i32; 2] = [-0x188, 0x188];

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
const SCALE: f32 = 4.0;

/// The colour of a screen where nothing else is.
pub const BACKING: u16 = 0x1880;

pub const DIGITS: Digits = Digits { zero: 0, blank: 10 };

/// A part of a question or something else on the lower screen: its animation, how old that is, and
/// where it is.
pub type Sign = (usize, u32, [i32; 2]);

/// Something that is loaded for a ship.
#[derive(Debug)]
struct Exhibit {
    kind: i32,
    prop: Prop,
    glimmer: Glimmer,
}

/// Draws a list of ships and the upper screen that belongs to it.
#[derive(Debug)]
pub struct ShowroomView {
    /// Both pages about a ship.
    pages: [Backdrop; 2],
    list: Backdrop,
    signs: SpriteSheet,
    /// The models that load before space. The last one is the grid.
    stages: &'static [&'static str],
    sky: Option<Box<Sky>>,
    /// The light on ships, which is that of the space port.
    light: Light,
    exhibit: Option<Exhibit>,
}

impl ShowroomView {
    /// Loads the pictures. Those of the list and of what is in front of it differ among scenes.
    pub fn new(
        data: &GameData,
        list: &str,
        signs: &str,
        stages: &'static [&'static str],
    ) -> Result<Self, ViewError> {
        let signs = format!("/data/Cg/obd/{signs}.obd");

        Ok(Self {
            pages: [load(data, "N000BG2")?, load(data, "N001BG2")?],
            list: load(data, list)?,
            signs: SpriteSheet::parse(data.file(&signs)?).ok_or(ViewError::Format(signs))?,
            stages,
            sky: None,
            light: Light::default(),
            exhibit: None,
        })
    }

    /// Returns what a screen shows, with a `picture` in front of space.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        room: &Showroom,
        layer: usize,
        picture: Picture,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, game, room, layer)?;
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
        room: &Showroom,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let area = game.world.area;
        let light = game.world.site.orbit.light;
        let mut sky = match self.sky.take() {
            Some(sky) if sky.area == area && self.light == light => sky,
            _ => {
                let mut sky = Sky::load(data, area, self.stages, &EFFECTS)?;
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
            let ship = room.shown.as_ref().filter(|_| !room.is_loading);
            if let Some((ship, kind)) = ship.zip(room.model) {
                self.load(data, &mut sky, kind)?;
                self.show(room, Some(ship), &sky, &mut commands);
            } else {
                self.show(room, None, &sky, &mut commands);
            }
        }

        commands.extend(sky.commands(room.passes, clock, layer));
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
        // A ship takes the place of the one that was loaded first, if there was one.
        let mut shelf = if self.stages.len() > 1 {
            Shelf {
                texels: 0,
                palette: 0,
                is_reversed: false,
            }
        } else {
            sky.shelf
        };
        let memory = Arc::make_mut(&mut sky.memory);
        let skins = &mut BTreeMap::new();
        let prop = load_prop(data, &name, false, memory, &mut shelf, skins)?;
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
        room: &Showroom,
        ship: Option<&DockShip>,
        sky: &Sky,
        commands: &mut Vec<Command>,
    ) {
        let camera = Camera::around([0; 3], [0; 2], DISTANCE);
        commands.extend(reset());
        commands.extend(aim(&camera));
        commands.push(Command::Viewport(WINDOW));
        commands.extend(look_through(&LENS));

        if let Some((ship, Exhibit { prop, .. })) = ship.zip(self.exhibit.as_ref()) {
            let mut poses = stand(prop, None, [0, 0, room.distance], room.angle);
            if let Some(root) = poses.first_mut() {
                root.scale = [(SCALE * fitting_size(ship.length)) as i32; 3];
            }
            prop.model.draw(&poses, &camera, prop.skin, None, commands);
        }

        let stage = &sky.props[self.stages.len() - 1];
        let poses = stand(stage, None, [0; 3], 0);
        stage
            .model
            .draw(&poses, &camera, stage.skin, None, commands);
    }

    /// Returns the colours of what is in front of the list.
    pub fn sign_palette(&self) -> &[u16] {
        &self.signs.palette
    }

    /// Returns the page about the chosen ship, and its name as the original has it so far.
    pub fn upper(&self, room: &Showroom, title: Option<(&DockShip, [u8; 12])>) -> Picture {
        let page = &self.pages[usize::from(room.shows_drawing)];
        let mut plane = page.plane(PAGE_PRIORITY, PAGE_BANK);
        plane.glow = Some(blend(room.blends[UPPER]));
        describe(page, &mut plane, room);

        let mut names = self.list.plane(LIST_PRIORITY, LIST_BANK);
        write_title(&self.list, &mut names, title);

        let mut picture = Picture {
            planes: vec![(names, Fade::default()), (plane, Fade::default())],
            ..Picture::default()
        };
        let palette = &mut picture.plane_palette;
        palette.load(FRAME_BANK, &[BACKING]);
        palette.load(PAGE_BANK, &page.palette);
        palette.load(LIST_BANK, &self.list.palette);
        picture
    }

    /// Returns the lower screen: what is behind the list, the list if there is one, and what is in
    /// front of both, from front to back.
    pub fn lower(
        &self,
        room: &Showroom,
        frame: &Backdrop,
        write_frame: impl FnOnce(&mut Plane),
        write_list: Option<impl FnOnce(&Backdrop, &mut Plane)>,
        signs: impl IntoIterator<Item = Sign>,
    ) -> Picture {
        let glow = Some(blend(room.blends[LOWER]));
        let mut picture = Picture {
            object_tiles: self.signs.tiles.clone(),
            object_glow: glow,
            glows_alone: true,
            ..Picture::default()
        };

        if let Some(write_list) = write_list {
            let mut list = self.list.plane(LIST_PRIORITY, LIST_BANK);
            list.glow = glow;
            write_list(&self.list, &mut list);
            picture.planes.push((list, Fade::default()));
        }

        let mut plane = frame.plane(FRAME_PRIORITY, FRAME_BANK);
        plane.glow = glow;
        write_frame(&mut plane);
        picture.planes.push((plane, Fade::default()));

        picture.objects = signs
            .into_iter()
            .flat_map(|(animation, age, at)| self.signs.objects(animation, age, at))
            .collect::<Vec<Object>>();
        picture.object_palette.load(0, &self.signs.palette);

        let palette = &mut picture.plane_palette;
        palette.load(FRAME_BANK, &frame.palette);
        palette.load(FRAME_BANK, &[BACKING]);
        palette.load(LIST_BANK, &self.list.palette);
        picture
    }
}

/// Returns the brightness of something that fades, and that of what is behind it.
pub fn blend(value: i32) -> [i32; 2] {
    const FULL: i32 = 16;
    const WHOLE: i32 = 31;

    [value.min(FULL), (WHOLE - value).min(FULL)]
}

/// The first of the animations with the buttons for the answers to a question, in most scenes.
pub const ANSWERS: usize = 0xb;

/// Lists the parts of a question whose text is an animation, from front to back.
///
/// The buttons for the answers are animations as well, from the number `answers` on.
pub fn question<Question>(inquiry: &Inquiry<Question>, text: usize, answers: usize) -> Vec<Sign> {
    /// Passes from one picture of a screen to the next.
    const PERIOD: u32 = 2;

    let [yes, no, accept] = [answers, answers + 2, answers + 4];
    if !inquiry.is_visible {
        return Vec::new();
    }

    let press = |button: usize, is_pressed: bool| match inquiry.leaving {
        Some(passes) if is_pressed => (button + 1, passes / PERIOD),
        _ => (button, 0),
    };
    let mut parts = vec![(text, 0)];
    if inquiry.is_open {
        parts.push(press(yes, inquiry.answer == Some(true)));
        parts.push(press(no, inquiry.answer == Some(false)));
    } else {
        parts.push(press(accept, true));
    }

    parts
        .into_iter()
        .map(|(animation, age)| (animation, age, [inquiry.offset, 0]))
        .collect()
}

/// Returns the knob beside a list.
pub fn knob(scroller: &Scroller) -> Sign {
    const LEFT: i32 = 0xf0;

    let animation = usize::from(scroller.is_fixed());
    (animation, 0, [LEFT, scroller.knob()])
}

/// Writes the name of a ship, and what it is.
fn write_title(backdrop: &Backdrop, plane: &mut Plane, title: Option<(&DockShip, [u8; 12])>) {
    const NOTHING: i32 = 0x27c;
    const KINDS: i32 = 0x27c;
    const CLASSES: i32 = 0x276;
    const FIXED: i32 = 5;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    let Some((ship, name)) = title else {
        show(NOTHING, [0, 0]);
        return;
    };

    let class = if ship.is_fixed { FIXED } else { ship.class };
    show(CLASSES + class, [0xd, 1]);
    show(KINDS + ship.kind, [1, 1]);
    for (code, x) in name.into_iter().zip(0x13..) {
        show(code.into(), [x, 1]);
    }
}

/// Writes what is known of the chosen ship.
fn describe(backdrop: &Backdrop, plane: &mut Plane, room: &Showroom) {
    const NOTHING: [i32; 2] = [0xc, 0xd];
    const DRAWINGS: i32 = 0xf;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    let Some(ship) = &room.shown else {
        for animation in NOTHING {
            show(animation, [0, 0]);
        }
        return;
    };

    if room.shows_drawing {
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

/// Writes the part of a list that is in view, which starts at a place on the screen.
pub fn write_rows(
    backdrop: &Backdrop,
    plane: &mut Plane,
    room: &Showroom,
    left: usize,
    mut write: impl FnMut(&mut dyn FnMut(i32, [i32; 2]), &DockRow, i32),
) {
    const LOWER_TOP: i32 = 256;
    const ROW_HEIGHT: i32 = 24;
    const TOP: i32 = 0x24;
    const HEIGHT: usize = 3;
    const RIGHT: usize = 0xf0;
    const ROWS: std::ops::Range<usize> = 0x20..0x98;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    for (row, y) in room.rows.iter().zip((TOP..).step_by(HEIGHT)) {
        write(&mut show, row, y);
    }

    let scroll = room.scroller.position % ROW_HEIGHT;
    plane.window = Some(Window::Within([left..RIGHT, ROWS]));
    plane.scroll[1] = LOWER_TOP + scroll;
    plane.list = Some(List {
        passed: room.scroller.position - scroll,
        start: LOWER_TOP,
    });
}

/// Writes one of the player's ships.
pub fn write_own(show: &mut impl FnMut(i32, [i32; 2]), row: &DockRow, y: i32) {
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

/// Writes by what the list is sorted, and which ships it has. The panels are those of an open and
/// a closed menu with what it can be sorted by.
pub fn write_menus(show: &mut impl FnMut(i32, [i32; 2]), order: Order, key_panels: [i32; 2]) {
    const ALL_CLASSES: i32 = 5;

    let [open, closed] = key_panels;
    let class = order.class.unwrap_or(ALL_CLASSES);
    let key = order.key as i32;
    for (state, chosen, [open, closed, entries, heading]) in [
        (order.class_menu, class, [0x3b, 0x3d, 0x3f, 0x5a]),
        (order.key_menu, key, [open, closed, 0x25, 0x4f]),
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
