use std::sync::Arc;

use perihelion_game::{
    Area, CATEGORY_COUNT, Face, Game, GameData, Hold, Light, Module, ModuleEditor, ModuleLabels,
    ModuleQuestion, ModuleRow, ModuleStage, SHAPE_COUNT, Trait,
};
use perihelion_graphics::{
    Backdrop, Camera, Command, Fade, Lens, List, Picture, Plane, SpriteSheet, Window,
};

use crate::{
    Shot, ViewError,
    glimmer::Glimmer,
    panel::{Digits, PairDigits, number, paint, pairs},
    props::{Prop, aim, look_through, reset, stand},
    showroom::{SHIFTS, Sign, blend, knob, question},
    sky::{Sky, UPPER, WHOLE_SCREEN},
    stage::load,
    station::{clock, turn},
};

const LIST_PRIORITY: u8 = 0;
const MENU_PRIORITY: u8 = 1;
const FRAME_PRIORITY: u8 = 2;
const FRAME_BANK: u8 = 0;
const MENU_BANK: u8 = 5;
const LIST_BANK: u8 = 11;

/// Which of the drawings each category of modules has.
const DRAWINGS: [usize; CATEGORY_COUNT] = [0, 0, 0, 1, 2, 2, 2, 3, 3, 3, 3, 3, 3, 4];
const DRAWING_COUNT: usize = 5;
/// The first letters of the names of drawings that are loose, that are built in, and that the
/// player holds.
const SERIES: [char; 3] = ['K', 'J', 'I'];
const SERIES_SIZE: usize = DRAWING_COUNT * SHAPE_COUNT;

const PLAN_LENS: Lens = Lens {
    angle: [0x165, 0xff0],
    range: [0x200, 0x6_4000],
    scale: 0x1000,
    aspect: 0x1555,
    shift: 0,
};
/// The lens that the original chooses before that one, which nothing shows through.
const IDLE_LENS: Lens = Lens {
    angle: [0x92d, 0xd1b],
    range: [0x800, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};
/// Where the camera in front of the plan looks, and how far away it is.
const PLAN_TARGET: [i32; 3] = [0x14b4, -0xf6c, 0xb160];
const PLAN_DISTANCE: i32 = 0x100;

/// Where the upper screen shows a drawing of a module, and how.
const DRAWING_VIEW: [u8; 4] = [3, 111, 107, 179];
const DRAWING_LENS: Lens = Lens {
    angle: [711, 0xfc2],
    range: [0x200, 0xa000],
    scale: 0x1000,
    aspect: 0x1878,
    shift: 0,
};
const DRAWING_DISTANCE: i32 = 0x1000;
const DRAWING_AT: [i32; 3] = [-496, 496, 0];

/// Everything in space, for one ship at one station.
#[derive(Debug)]
struct Cast {
    sky: Box<Sky>,
    light: Light,
    ship: i32,
    station: u32,
    glimmer: Glimmer,
}

impl Cast {
    fn load(
        data: &GameData,
        area: Area,
        light: Light,
        station: u32,
        ship: i32,
    ) -> Result<Self, ViewError> {
        const GRID: &str = "A002";

        let numbers = (0..DRAWING_COUNT * 20).step_by(20);
        let numbers = numbers.flat_map(|first| first..first + SHAPE_COUNT);
        let drawings: Vec<_> = SERIES
            .iter()
            .flat_map(|series| {
                numbers
                    .clone()
                    .map(move |number| format!("{series}{number:02}"))
            })
            .collect();
        let drawings: Vec<_> = drawings.iter().map(String::as_str).collect();
        let hull = format!("D:D{ship:03}");
        let station_name = format!("U{station:03}");

        let mut sky = Sky::load(data, area, &[&hull, &station_name, GRID], &drawings)?;
        sky.shifts = SHIFTS;
        sky.light(light);

        Ok(Self {
            glimmer: Glimmer::ship(&sky.memory, sky.props[1].skin),
            sky: Box::new(sky),
            light,
            ship,
            station,
        })
    }

    /// Returns a drawing of a module.
    fn drawing(&self, module: &Module, series: usize) -> Option<&Prop> {
        const FIRST: usize = 3;

        let number = DRAWINGS.get(module.category)? * SHAPE_COUNT + module.shape;
        self.sky.props.get(FIRST + series * SERIES_SIZE + number)
    }

    /// Adds the commands that draw the chosen module.
    fn show_module(&self, editor: &ModuleEditor, commands: &mut Vec<Command>) {
        const FIXED: usize = 1;

        let camera = Camera::around([0; 3], [0; 2], DRAWING_DISTANCE);
        commands.push(Command::Viewport(DRAWING_VIEW));
        commands.extend(look_through(&DRAWING_LENS));
        commands.extend(reset());
        commands.extend(aim(&camera));

        let subject = editor.subject();
        let drawing = subject.and_then(|module| self.drawing(&module, FIXED));
        if let Some(drawing) = drawing {
            show(drawing, DRAWING_AT, &camera, commands);
        }
        show(&self.sky.props[2], [0; 3], &camera, commands);
    }

    /// Adds the commands that draw the plan of the hull with all modules on it.
    fn show_plan(&self, editor: &ModuleEditor, commands: &mut Vec<Command>) {
        const HELD_DEPTH: i32 = 81;
        const LOOSE_DEPTH: i32 = 41;
        const FIXED_DEPTH: i32 = 1;

        let camera = Camera::around(PLAN_TARGET, [0; 2], PLAN_DISTANCE);
        commands.push(Command::Viewport(WHOLE_SCREEN));
        for lens in [IDLE_LENS, PLAN_LENS] {
            commands.extend(look_through(&lens));
            commands.extend(reset());
            commands.extend(aim(&camera));
        }
        show(&self.sky.props[0], [editor.shift, 0, 0], &camera, commands);

        for (fitting, order) in editor.fittings.iter().zip(0..) {
            let (series, depth) = match fitting.hold {
                Hold::Loose => (0, order + LOOSE_DEPTH),
                Hold::Fixed => (1, FIXED_DEPTH),
                Hold::Held => (2, HELD_DEPTH),
            };
            if let Some(drawing) = self.drawing(&fitting.module, series) {
                let [x, y] = place(fitting.position, editor.shift);
                show(drawing, [x, y, depth], &camera, commands);
            }
        }
    }
}

fn show(prop: &Prop, position: [i32; 3], camera: &Camera, commands: &mut Vec<Command>) {
    let poses = stand(prop, None, position, 0);
    prop.model.draw(&poses, camera, prop.skin, None, commands);
}

/// Returns where a place on the plan is in space.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
fn place([x, y]: [i32; 2], shift: i32) -> [i32; 2] {
    const SCREEN: f32 = 10_573.0;
    const SCREEN_WIDTH: f32 = 256.0;

    let distance = |pixels: i32| SCREEN * pixels as f32 / SCREEN_WIDTH;
    [
        (shift as f32 + distance(x)) as i32,
        (0.0 - distance(y)) as i32,
    ]
}

/// Draws the screen on which the player builds modules into a ship.
#[derive(Debug)]
pub struct ModuleEditorView {
    frame: Backdrop,
    menu: Backdrop,
    list: Backdrop,
    signs: SpriteSheet,
    cast: Option<Cast>,
}

impl ModuleEditorView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/J000OBJ.obd";

        Ok(Self {
            frame: load(data, "J000BG1")?,
            menu: load(data, "J000BG2")?,
            list: load(data, "J000BG3")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            cast: None,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        editor: &ModuleEditor,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, game, editor, layer)?;
        let picture = if layer == UPPER {
            self.upper(editor)
        } else {
            self.lower(editor)
        };
        let scene = self.cast.as_mut().map(|cast| {
            let clock = clock(&game.world, layer);
            cast.glimmer
                .show(Arc::make_mut(&mut cast.sky.memory), Some(clock));
            cast.sky.record(commands)
        });

        Ok(Shot::new(scene, picture))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        editor: &ModuleEditor,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let area = game.world.area;
        let light = game.world.site.orbit.light;
        let station = game.world.site.orbit.station;
        let cast = match self.cast.take() {
            Some(cast)
                if cast.sky.area == area
                    && cast.light == light
                    && cast.station == station
                    && cast.ship == editor.ship =>
            {
                cast
            }
            _ => Cast::load(data, area, light, station, editor.ship)?,
        };

        let mut commands = cast
            .sky
            .commands(editor.passes, clock(&game.world, layer), layer);
        turn(&cast.sky.props[1], editor.passes, &mut commands);
        if layer == UPPER {
            cast.show_module(editor, &mut commands);
        } else {
            cast.show_plan(editor, &mut commands);
        }
        commands.push(Command::Swap);
        self.cast = Some(cast);
        Ok(commands)
    }

    /// Returns what the upper screen says about a module.
    fn upper(&self, editor: &ModuleEditor) -> Picture {
        const CASE: usize = 14;

        let mut frame = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        let mut name = self.list.plane(LIST_PRIORITY, LIST_BANK);
        if let Some(labels) = &editor.fresh {
            describe(&self.frame, &mut frame, labels);
            write_sums(&self.frame, &mut frame, labels.sums);
        }
        if let Some(labels) = &editor.labels {
            let number = labels.subject.map_or(0, |module| module.number);
            paint(&self.list, &mut name, NAMES + number, 0, [0x12, 1]);
        }

        self.picture(
            vec![(name, Fade::default()), (frame, Fade::default())],
            vec![(CASE, 0, [0, 0])],
        )
    }

    /// Returns the list, the buttons, and what is in front of them.
    fn lower(&self, editor: &ModuleEditor) -> Picture {
        let glow = Some(blend(editor.fade));

        let mut frame = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        frame.scroll[1] = LOWER_TOP;
        let mut menu = self.menu.plane(MENU_PRIORITY, MENU_BANK);
        menu.glow = glow;
        menu.window = Some(Window::Outside(LIST_WINDOW));
        if let Some(labels) = &editor.labels {
            write_frame(&self.frame, &mut frame, labels);
            write_menu(&self.menu, &mut menu, labels);
        }
        let mut list = self.list.plane(LIST_PRIORITY, LIST_BANK);
        list.glow = glow;
        write_rows(&self.list, &mut list, editor);

        self.picture(
            [list, menu, frame]
                .map(|plane| (plane, Fade::default()))
                .to_vec(),
            signs(editor),
        )
    }

    fn picture(&self, planes: Vec<(Plane, Fade)>, signs: Vec<Sign>) -> Picture {
        let mut picture = Picture {
            planes,
            object_tiles: self.signs.tiles.clone(),
            objects: signs
                .into_iter()
                .flat_map(|(animation, age, at)| self.signs.objects(animation, age, at))
                .collect(),
            ..Picture::default()
        };
        picture.object_palette.load(0, &self.signs.palette);

        let palette = &mut picture.plane_palette;
        palette.load(FRAME_BANK, &self.frame.palette);
        palette.load(MENU_BANK, &self.menu.palette);
        palette.load(LIST_BANK, &self.list.palette);
        picture
    }
}

/// Where the lower screen starts on planes for both, and where the list is on it.
const LOWER_TOP: i32 = 256;
const LIST_WINDOW: [std::ops::Range<usize>; 2] = [0xa0..0xf0, 0x20..0x80];

/// The first of the names on the upper screen, which stands for nothing.
const NAMES: i32 = 0x66a;

/// Writes what is known of a module.
fn describe(backdrop: &Backdrop, plane: &mut Plane, labels: &ModuleLabels) {
    const BLANK: i32 = 0xd9;
    const NO_CATEGORY: i32 = 0x73;
    const CATEGORIES: i32 = 0x65;
    const EFFECTS: i32 = 0x8c;
    const LAMPS: i32 = 0x2c;
    const NO_AMOUNT: i32 = 135;
    const DIGITS: Digits = Digits { zero: 0, blank: 10 };
    const AMOUNTS: Digits = Digits {
        zero: 125,
        blank: NO_AMOUNT,
    };
    const PRICE_UNIT: i32 = 10;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    if labels.was_blank {
        show(BLANK, [0x1e, 1]);
    }
    for (lamp, is_lit) in (LAMPS..).step_by(2).zip(labels.categories) {
        show(lamp + i32::from(!is_lit), [0, 0]);
    }

    let effects = labels.subject.map_or([(0, 0); 2], |module| module.effects);
    for ((effect, _), y) in effects.into_iter().zip([6, 8]) {
        show(EFFECTS + effect, [0x10, y]);
    }
    let Some(module) = labels.subject else {
        show(remark(None), [0x10, 10]);
        number(&mut show, 0, 6, DIGITS, [0x18, 4]);
        show(NO_CATEGORY, [0, 0]);
        for (x, y) in [6, 8]
            .into_iter()
            .flat_map(|y| (0x1b..0x1f).map(move |x| (x, y)))
        {
            show(NO_AMOUNT, [x, y]);
        }
        return;
    };

    let category = i32::try_from(module.category).unwrap_or_default();
    let price = module.price / PRICE_UNIT * PRICE_UNIT;
    show(remark(Some(module.kind)), [0x10, 10]);
    number(&mut show, price, 6, DIGITS, [0x18, 4]);
    show(CATEGORIES + category, [0, 0]);
    for (amount, y) in labels.amounts.into_iter().zip([6, 8]) {
        number(&mut show, amount, 4, AMOUNTS, [0x1b, y]);
    }
}

/// Returns the animation that says what a kind of module is for.
const fn remark(kind: Option<i32>) -> i32 {
    match kind {
        Some(0) => 78,
        Some(8) => 79,
        Some(9) => 77,
        Some(11) => 80,
        Some(13 | 15) => 81,
        _ => 76,
    }
}

fn write_sums(backdrop: &Backdrop, plane: &mut Plane, sums: [i32; 4]) {
    const LEFT: i32 = 0x16;
    const DIGITS: Digits = Digits { zero: 0, blank: 10 };

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    for (sum, y) in sums.into_iter().zip((16..).step_by(2)) {
        number(&mut show, sum, 8, DIGITS, [LEFT, y]);
    }
}

/// Writes the buttons beside the plan, and how much crew the ship needs.
fn write_frame(backdrop: &Backdrop, plane: &mut Plane, labels: &ModuleLabels) {
    const TOP: i32 = 0x20;
    const PRESSED: i32 = 23;
    const ARROWS: [i32; 2] = [32, 35];
    const DIGITS: Digits = Digits {
        zero: 90,
        blank: 100,
    };
    const RED: Digits = Digits {
        zero: 190,
        blank: 200,
    };

    for (age, animation) in labels.pressed.into_iter().zip((PRESSED..).step_by(2)) {
        if let Some(age) = age {
            paint(backdrop, plane, animation, age, [0, TOP]);
        }
    }

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    for (face, arrow) in labels.arrows.into_iter().zip(ARROWS) {
        let look = match face {
            Face::Ready => 0,
            Face::Pressed => 1,
            Face::Off => 2,
        };
        show(arrow + look, [0, TOP]);
    }

    let [needed, room] = labels.crew;
    number(&mut show, needed, 6, DIGITS, [1, TOP + 2]);
    let digits = if needed > room { RED } else { DIGITS };
    number(&mut show, room, 6, digits, [8, TOP + 2]);
}

/// Writes what is around the list: the buttons, a menu, and the shape of the chosen module.
fn write_menu(backdrop: &Backdrop, plane: &mut Plane, labels: &ModuleLabels) {
    const SHAPE_MENU: ([i32; 5], i32) = ([125, 126, 127, 119, 5], 57);
    const CATEGORY_MENU: ([i32; 5], i32) = ([120, 121, 122, 124, 3], 81);
    /// An entry after all others, which is empty.
    const NO_ENTRY: i32 = 111;
    const SHAPES: i32 = 25;
    const CATEGORIES: i32 = 39;
    const EMPTY_CELL: i32 = 10;
    const CELLS: [i32; 2] = [0x10, 5];

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    show(if labels.can_install { 0 } else { 2 }, [0, 0]);

    let (names, count) = match labels.selection.by {
        Trait::Shape => (SHAPES, SHAPE_COUNT),
        Trait::Category => (CATEGORIES, CATEGORY_COUNT),
    };
    let entry = labels.selection.value.unwrap_or(count);
    if let Some(menu) = labels.menu {
        let (panels, entries) = match menu {
            Trait::Shape => SHAPE_MENU,
            Trait::Category => CATEGORY_MENU,
        };
        for panel in panels {
            show(panel, [0, 0]);
        }
        for (at, animation) in (0..=count).zip((entries..).step_by(2)) {
            show(animation + i32::from(at == entry), [0, 0]);
        }
        if menu == Trait::Category {
            show(NO_ENTRY, [0, 0]);
        }
    }
    show(names + i32::try_from(entry).unwrap_or_default(), [0x11, 2]);

    let cells = labels.offer.map(|module| (module.cells(), cell(&module)));
    let (cells, colour) = cells.unwrap_or(([false; 9], EMPTY_CELL));
    for (is_part, at) in cells.into_iter().zip(0..) {
        let [left, top] = CELLS;
        let animation = if is_part { colour } else { EMPTY_CELL };
        show(animation, [left + at % 3, top + at / 3]);
    }
}

/// Returns the animation of a cell of a module, which has a colour for each kind of drawing.
fn cell(module: &Module) -> i32 {
    const COLOURS: i32 = 11;

    let drawing = DRAWINGS.get(module.category).copied().unwrap_or_default();
    COLOURS + i32::try_from(drawing).unwrap_or_default()
}

/// Writes the part of the list that is in view.
fn write_rows(backdrop: &Backdrop, plane: &mut Plane, editor: &ModuleEditor) {
    const ROW_HEIGHT: i32 = 24;
    const TOP: i32 = 0x24;
    const HEIGHT: usize = 3;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    for (row, y) in editor.rows.iter().zip((TOP..).step_by(HEIGHT)) {
        write_row(&mut show, row, y);
    }

    let scroll = editor.scroller.position % ROW_HEIGHT;
    plane.scroll[1] = LOWER_TOP + scroll;
    plane.window = Some(Window::Within(LIST_WINDOW));
    plane.list = Some(List {
        passed: editor.scroller.position - scroll,
        start: LOWER_TOP,
    });
}

/// Writes a row of the list.
fn write_row(show: &mut impl FnMut(i32, [i32; 2]), row: &ModuleRow, y: i32) {
    const LEFT: i32 = 0x14;
    const NOTHING: i32 = 0x209;
    const PANELS: i32 = 0x1f2;
    const NAMES: i32 = 0x206;
    const NEW_SIGNS: i32 = 0x1ea;
    const DIGITS_SIZE: i32 = 110;

    let Some(module) = row.module else {
        show(NOTHING, [LEFT, y]);
        return;
    };
    let look = i32::from(row.is_selected) + 2 * i32::from(!row.is_available);
    let digits = PairDigits {
        zeros: look * DIGITS_SIZE,
        blank: None,
        minus: None,
    };

    show(PANELS + look, [LEFT, y]);
    show(NAMES + 4 * module.name + look, [LEFT + 1, y]);
    show(module.level + look * DIGITS_SIZE, [LEFT + 3, y + 2]);
    show(NEW_SIGNS + 4 * i32::from(module.is_known) + look, [LEFT, y]);
    pairs(show, module.price, 6, digits, [LEFT + 6, y + 2]);
}

/// Lists a question to the player, and the knob of the list, from front to back.
fn signs(editor: &ModuleEditor) -> Vec<Sign> {
    const ANSWERS: usize = 8;

    let text = |question: ModuleQuestion| match question {
        ModuleQuestion::Accept => 2,
        ModuleQuestion::Clear => 3,
        ModuleQuestion::Abandon => 4,
        ModuleQuestion::IsLoose => 5,
        ModuleQuestion::NeedsBridge => 6,
        ModuleQuestion::NeedsEngine => 7,
    };
    let asked = editor.inquiry.iter();
    let has_list = editor.stage != ModuleStage::Plan;

    asked
        .flat_map(|inquiry| question(inquiry, text(inquiry.question), ANSWERS))
        .chain(has_list.then(|| knob(&editor.scroller)))
        .collect()
}
