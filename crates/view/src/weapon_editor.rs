use std::{collections::BTreeMap, sync::Arc};

use perihelion_fixed::sine_cosine;
use perihelion_game::{
    Area, Button, DrawerStage, Face, Game, GameData, Light, WEAPON_CLASS_COUNT, WeaponEditor,
    WeaponLabels, WeaponQuestion, WeaponRow, WeaponSlot, WeaponTraits,
};
use perihelion_graphics::{
    Backdrop, Camera, Command, Lens, Matrix, MatrixMode, Picture, Plane, Primitive, Skin,
};

use crate::{
    Shot, ViewError,
    panel::{Digits, PairDigits, number, paint, pairs},
    props::{Prop, Shelf, aim, load_prop, look_through, reset, stand},
    sheets::{Sheets, handle},
    showroom::{BACKING, SHIFTS, Sign, question},
    sky::{Sky, UPPER, WHOLE_SCREEN},
    station::clock,
};

const CHART_LENS: Lens = Lens {
    angle: [0x165, 0xff0],
    range: [0x200, 0x6_4000],
    scale: 0x1000,
    aspect: 0x1555,
    shift: 0,
};
/// Where the camera in front of the chart looks, and how far away it is.
const CHART_TARGET: [i32; 3] = [0x15ff, -0xf6c, 0xb160];
const CHART_DISTANCE: i32 = 0x100;
const CHART_AT: [i32; 3] = [0x1dd0, -0x10f0, 0];

/// Where the upper screen shows the model of a weapon, and how.
const MODEL_VIEW: [u8; 4] = [3, 111, 107, 179];
const MODEL_LENS: Lens = Lens {
    angle: [711, 0xfc2],
    range: [0x800, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};
const MODEL_DISTANCE: i32 = 0x100;
const MODEL_AT: [i32; 3] = [0, 0, -0x8000];

/// Colours on the chart: of the weapon in the slot, and of the one from the list.
const SLOT_COLOUR: [u16; 3] = [0xc, 0x1c, 0x1f];
const OFFER_COLOUR: [u16; 3] = [0x17, 0x1f, 0xf];

/// Everything in space.
#[derive(Debug)]
struct Cast {
    sky: Box<Sky>,
    light: Light,
    /// The weapon whose model is there, and where the textures of such models go.
    weapon: i32,
    skin: Skin,
}

impl Cast {
    const CHART: usize = 0;
    const GRID: usize = 1;
    const WEAPON: usize = 2;

    fn load(data: &GameData, area: Area, light: Light) -> Result<Self, ViewError> {
        const MODELS: [&str; 3] = ["A:A01", "A002", "Q001"];
        const EFFECTS: [&str; 5] = ["E000", "E001", "E002", "E003", "E004"];

        let mut sky = Sky::load(data, area, &MODELS, &EFFECTS)?;
        sky.shifts = SHIFTS;
        sky.light(light);

        Ok(Self {
            skin: sky.props[Self::WEAPON].skin,
            sky: Box::new(sky),
            light,
            weapon: 1,
        })
    }

    /// Loads the model of a weapon in place of the last one, unless it is there.
    fn swap(&mut self, data: &GameData, weapon: i32) -> Result<(), ViewError> {
        if self.weapon == weapon {
            return Ok(());
        }

        let mut shelf = Shelf {
            texels: self.skin.texels(),
            palette: self.skin.colours(),
            is_reversed: false,
        };
        let memory = Arc::make_mut(&mut self.sky.memory);
        let skins = &mut BTreeMap::new();
        let name = format!("Q{weapon:03}");
        self.sky.props[Self::WEAPON] = load_prop(data, &name, false, memory, &mut shelf, skins)?;
        self.weapon = weapon;
        Ok(())
    }

    /// Adds the commands that draw the chart, which compares two weapons.
    fn show_chart(&self, editor: &WeaponEditor, commands: &mut Vec<Command>) {
        /// The original moves the chart to its place after it has drawn the first lines.
        const FIRST_PASSES: u32 = 2;

        let camera = Camera::around(CHART_TARGET, [0; 2], CHART_DISTANCE);
        commands.extend(reset());
        commands.push(Command::Viewport(WHOLE_SCREEN));
        commands.extend(aim(&camera));
        commands.extend(look_through(&CHART_LENS));

        let place = if editor.passes <= FIRST_PASSES {
            [0; 3]
        } else {
            CHART_AT
        };
        commands.extend(prepare_lines(&camera, place));
        let equipped = editor.slots[editor.slot].weapon;
        let equipped = equipped.map_or_else(WeaponTraits::default, |weapon| weapon.traits);
        draw_traits(measure(equipped), SLOT_COLOUR, commands);
        if editor.drawer.stage == DrawerStage::Open {
            let offer = editor
                .subject()
                .map_or([0; 4], |weapon| measure(weapon.traits));
            draw_traits(offer, OFFER_COLOUR, commands);
        }

        commands.extend(reset());
        commands.extend(aim(&camera));
        show(&self.sky.props[Self::CHART], CHART_AT, 0, &camera, commands);
    }

    /// Adds the commands that draw the model of a weapon.
    fn show_model(&self, editor: &WeaponEditor, commands: &mut Vec<Command>) {
        let camera = Camera::around([0; 3], [0; 2], MODEL_DISTANCE);
        commands.extend(aim(&camera));
        commands.push(Command::Viewport(MODEL_VIEW));
        commands.extend(look_through(&MODEL_LENS));

        if editor.subject().is_some() {
            let angle = editor.model.angle;
            show(
                &self.sky.props[Self::WEAPON],
                MODEL_AT,
                angle,
                &camera,
                commands,
            );
        }
        show(&self.sky.props[Self::GRID], [0; 3], 0, &camera, commands);
    }
}

fn show(prop: &Prop, position: [i32; 3], angle: u16, camera: &Camera, commands: &mut Vec<Command>) {
    let poses = stand(prop, None, position, angle);
    prop.model.draw(&poses, camera, prop.skin, None, commands);
}

/// Returns the commands before lines around a place.
fn prepare_lines(camera: &Camera, [x, y, z]: [i32; 3]) -> [Command; 11] {
    let look = Matrix::from_rows(&camera.rows);
    let mut shift = Matrix::IDENTITY;
    shift.0[3][..3].copy_from_slice(&[x, y, z]);

    [
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Mode(MatrixMode::Position),
        Command::Load(look),
        Command::Store(0),
        Command::Texture(0),
        Command::DiffuseAmbient(0xd294),
        Command::Attributes(0x10_00c0),
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Mode(MatrixMode::Position),
        Command::Load(look.then(&shift)),
        Command::Store(0),
    ]
}

/// Returns how far the corners for a weapon are from the middle of the chart.
fn measure(traits: WeaponTraits) -> [i32; 4] {
    const LONGEST: i32 = 2000;
    const RANGES: [[i32; 2]; 4] = [[10, 1200], [0, 100], [-500, 2000], [100, 5000]];

    let values = [
        traits.power * traits.shots,
        traits.accuracy,
        traits.min_range,
        traits.max_range,
    ];
    let mut lengths = std::array::from_fn(|at| {
        let [least, most] = RANGES[at];
        (values[at] - least) * LONGEST / (most - least)
    });
    // Weapons that also hit what is near are better.
    lengths[2] = LONGEST - lengths[2];
    lengths
}

/// Adds the commands that draw lines between the corners for a weapon.
fn draw_traits(lengths: [i32; 4], [red, green, blue]: [u16; 3], commands: &mut Vec<Command>) {
    const ANGLES: [u16; 4] = [0, 0xc000, 0x8000, 0x4000];
    const OPAQUE: u32 = 0x8000;

    let colour = u32::from(red | green << 5 | blue << 10);
    commands.push(Command::DiffuseAmbient(colour | colour << 16 | OPAQUE));
    commands.push(Command::SpecularEmission(colour | colour << 16));

    let corners: [[i32; 2]; 4] = std::array::from_fn(|at| {
        let [sine, cosine] = sine_cosine(ANGLES[at]);
        [sine, cosine].map(|share| (lengths[at] * share) >> 12)
    });
    for (at, corner) in corners.into_iter().enumerate() {
        draw_line(corner, corners[(at + 1) % corners.len()], commands);
    }
}

/// Adds the commands that draw a line, which is as thick in each direction.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the original writes coordinates with 16 bits"
)]
fn draw_line(from: [i32; 2], to: [i32; 2], commands: &mut Vec<Command>) {
    const WIDTH: i32 = 5;

    commands.push(Command::Begin(Primitive::Quads));
    for [across, up, deep] in [[0, WIDTH, 0], [WIDTH, 0, 0], [0, 0, WIDTH]] {
        for ([x, y], side) in [(from, 1), (to, 1), (to, -1), (from, -1)] {
            let point = [x + side * across, y + side * up, side * deep];
            commands.push(Command::Vertex(point.map(|value| Some(value as i16))));
        }
    }
    commands.push(Command::End);
}

/// Draws the screen on which the player changes the weapons of a ship.
#[derive(Debug)]
pub struct WeaponEditorView {
    sheets: Sheets,
    cast: Option<Cast>,
}

impl WeaponEditorView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const BANKS: [u8; 3] = [0, 6, 9];

        Ok(Self {
            sheets: Sheets::load(data, "L000", BANKS)?,
            cast: None,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        editor: &WeaponEditor,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, game, editor, layer)?;
        let picture = if layer == UPPER {
            self.upper(editor)
        } else {
            self.lower(editor)
        };
        // The original draws a scene for the lower screen too, but does not show it.
        let cast = self.cast.as_mut().filter(|_| layer == UPPER);
        let scene = cast.map(|cast| cast.sky.record(commands));

        Ok(Shot::new(scene, picture))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        editor: &WeaponEditor,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let area = game.world.area;
        let light = game.world.site.orbit.light;
        let mut cast = match self.cast.take() {
            Some(cast) if cast.sky.area == area && cast.light == light => cast,
            _ => Cast::load(data, area, light)?,
        };

        let clock = clock(&game.world, layer);
        let mut commands = cast.sky.commands(editor.passes, clock, layer);
        if layer == UPPER {
            cast.swap(data, editor.model.number)?;
            cast.show_chart(editor, &mut commands);
            cast.show_model(editor, &mut commands);
        }
        commands.push(Command::Swap);
        self.cast = Some(cast);
        Ok(commands)
    }

    /// Returns what the upper screen says about a weapon.
    fn upper(&self, editor: &WeaponEditor) -> Picture {
        let [mut text, frame] = self.sheets.upper();
        if let Some(labels) = &editor.labels {
            describe(&self.sheets.list, &mut text, labels);
        }

        self.sheets.picture([text, frame], [])
    }

    /// Returns the list, the slots, and what is in front of them.
    fn lower(&self, editor: &WeaponEditor) -> Picture {
        let [mut list, mut menu, mut frame] = self.sheets.lower(&editor.drawer);
        if let Some(labels) = &editor.labels {
            write_frame(&self.sheets.frame, &mut frame, labels);
            write_menu(&self.sheets.menu, &mut menu, labels);
        }
        write_rows(&self.sheets.list, &mut list, editor);

        let mut picture = self.sheets.picture([list, menu, frame], signs(editor));
        picture.plane_palette.load(0, &[BACKING]);
        picture
    }
}

/// Writes what is known of a weapon.
fn describe(backdrop: &Backdrop, plane: &mut Plane, labels: &WeaponLabels) {
    const PRICE: Digits = Digits {
        zero: 590,
        blank: 600,
    };
    const PRICE_AT: [i32; 2] = [5, 12];
    const PRICE_WIDTH: usize = 6;
    const TRAITS: PairDigits = PairDigits {
        zeros: 440,
        blank: Some(601),
        minus: None,
    };
    /// The first of several pictures of a kind, of which the last row here depends on the level.
    const CLASSES: (i32, [i32; 2]) = (1485, [2, 14]);
    const DRAWINGS: (i32, [i32; 2]) = (1695, [2, 16]);
    const NAMES: (i32, [i32; 2]) = (1494, [16, 1]);
    const REMARKS: (i32, [i32; 2]) = (1906, [2, 10]);
    const LEVELS: (i32, [i32; 2]) = (1896, [30, 1]);
    const SHOTS: (i32, [i32; 2]) = (613, [23, 7]);
    const NO_CLASS: i32 = 5;
    const UNIT: i32 = 10;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    if let Some(last) = labels.last {
        let (first, at) = NAMES;
        show(first + last, at);
    }

    let weapon = labels.subject;
    let row = weapon.map_or(0, |weapon| weapon.number);
    let class = weapon.map_or(NO_CLASS, |weapon| index(weapon.class));
    let traits = weapon.map_or_else(WeaponTraits::default, |weapon| weapon.traits);
    let level = weapon.map_or(0, |weapon| weapon.level);
    if let Some(weapon) = weapon {
        number(&mut show, weapon.price, PRICE_WIDTH, PRICE, PRICE_AT);
    } else {
        for x in (PRICE_AT[0]..).take(PRICE_WIDTH) {
            show(PRICE.blank, [x, PRICE_AT[1]]);
        }
    }
    for ((first, at), value) in [
        (CLASSES, class),
        (DRAWINGS, row),
        (NAMES, row),
        (REMARKS, row),
        (LEVELS, level),
        (SHOTS, traits.shots),
    ] {
        show(first + value, at);
    }
    for (value, at) in [
        (traits.power, [20, 7]),
        (traits.accuracy, [14, 13]),
        (traits.min_range * UNIT, [21, 20]),
        (traits.max_range * UNIT, [28, 13]),
    ] {
        pairs(&mut show, value, 6, TRAITS, at);
    }
}

fn index(value: usize) -> i32 {
    i32::try_from(value).unwrap_or_default()
}

/// Returns the animation of a button, if those for ready, pressed, and off come in this order.
const fn look(ready: i32, button: Button) -> i32 {
    match button.face {
        Face::Ready => ready,
        Face::Pressed => ready + 1,
        Face::Off => ready + 2,
    }
}

/// Writes what is around the slots, and the slots.
fn write_frame(backdrop: &Backdrop, plane: &mut Plane, labels: &WeaponLabels) {
    const TOP: i32 = 32;
    const PRESSED: [i32; 2] = [12, 15];
    const CLEAR: i32 = 16;
    const DIGITS: Digits = Digits { zero: 0, blank: 10 };

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    for (sum, y) in labels.sums.into_iter().zip((TOP..).step_by(2)) {
        number(&mut show, sum, 8, DIGITS, [5, y]);
    }
    for (slot, at) in labels.slots.iter().zip(0..) {
        write_slot(&mut show, slot, at, at == index(labels.slot));
    }

    for (age, animation) in labels.pressed.into_iter().zip(PRESSED) {
        if let Some(age) = age {
            paint(backdrop, plane, animation, age, [0, TOP]);
        }
    }
    let [clear, _] = labels.clear;
    paint(backdrop, plane, look(CLEAR, clear), clear.age, [0, TOP]);
}

/// Writes a slot by its number, if the ship has it.
fn write_slot(
    show: &mut impl FnMut(i32, [i32; 2]),
    slot: &WeaponSlot,
    number: i32,
    is_selected: bool,
) {
    const TOP: i32 = 42;
    const NO_CLASS: i32 = 5;
    const POWER_UNIT: i32 = 10;
    /// Pictures of slots that the player can empty, and of others.
    const OPEN: SlotLooks = SlotLooks {
        panel: 707,
        number: 643,
        name: 711,
        level: [580, 590],
        digits: [30, 140],
        blank: 470,
        class: 1572,
        size: 1540,
    };
    const FIXED: SlotLooks = SlotLooks {
        panel: 709,
        number: 1517,
        name: 713,
        level: [600, 610],
        digits: [250, 360],
        blank: 472,
        class: 1574,
        size: 1542,
    };

    let looks = match slot.size {
        0 => return,
        1 => FIXED,
        _ => OPEN,
    };
    let look = i32::from(is_selected);
    let class = match slot.weapon {
        Some(weapon) => index(weapon.class),
        None if slot.size > 1 => NO_CLASS,
        None => 0,
    };
    let [name, level, power, size] = slot.weapon.map_or([0; 4], |weapon| {
        [weapon.name, weapon.level, weapon.traits.power, weapon.size]
    });
    let digits = PairDigits {
        zeros: looks.digits[usize::from(is_selected)],
        blank: Some(looks.blank + look),
        minus: None,
    };

    let y = TOP + 2 * number;
    show(looks.panel + look, [1, y]);
    show(looks.number + 4 * number + look, [1, y]);
    show(looks.name + 4 * name + look, [2, y]);
    show(looks.level[usize::from(is_selected)] + level, [10, y + 1]);
    pairs(show, power / POWER_UNIT, 4, digits, [12, y + 1]);
    show(looks.class + 4 * class + look, [15, y]);
    show(looks.size + 4 * size + look, [9, y]);
}

/// The first pictures for the parts of a slot. The next ones are for the chosen slot.
#[derive(Debug, Clone, Copy)]
struct SlotLooks {
    panel: i32,
    number: i32,
    name: i32,
    level: [i32; 2],
    digits: [i32; 2],
    blank: i32,
    class: i32,
    size: i32,
}

/// Writes what is around the list: the buttons and the menu.
fn write_menu(backdrop: &Backdrop, plane: &mut Plane, labels: &WeaponLabels) {
    const EQUIP: i32 = 0;
    const CLEAR: i32 = 5;
    const PANEL: i32 = 11;
    const NO_PANEL: [i32; 2] = [12, 13];
    const NAMES: i32 = 14;
    const ENTRIES: i32 = 20;

    if !labels.has_list {
        return;
    }

    let mut show =
        |animation: i32, age: u32, at: [i32; 2]| paint(backdrop, plane, animation, age, at);
    let [_, clear] = labels.clear;
    let class = labels.class.unwrap_or(WEAPON_CLASS_COUNT);

    show(look(EQUIP, labels.equip), labels.equip.age, [0, 0]);
    match labels.has_menu {
        Some(true) => {
            show(PANEL, 0, [0, 0]);
            for (at, animation) in (0..=WEAPON_CLASS_COUNT).zip((ENTRIES..).step_by(2)) {
                show(animation + i32::from(at == class), 0, [0, 0]);
            }
        }
        Some(false) => {
            for animation in NO_PANEL {
                show(animation, 0, [0, 0]);
            }
        }
        None => {}
    }
    show(look(CLEAR, clear), clear.age, [0, 0]);
    show(NAMES + index(class), 0, [19, 2]);
}

/// Writes the part of the list that is in view.
fn write_rows(backdrop: &Backdrop, plane: &mut Plane, editor: &WeaponEditor) {
    const TOP: i32 = 0x24;
    const HEIGHT: usize = 3;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    for (row, y) in editor.rows.iter().zip((TOP..).step_by(HEIGHT)) {
        write_row(&mut show, row, y);
    }
}

/// Writes a row of the list.
fn write_row(show: &mut impl FnMut(i32, [i32; 2]), row: &WeaponRow, y: i32) {
    const LEFT: i32 = 20;
    const PANELS: i32 = 673;
    const NOTHING: [i32; 2] = [675, 683];
    const NAMES: i32 = 681;
    const LEVELS: [i32; 4] = [550, 560, 570, 580];
    const NEW_SIGNS: i32 = 605;
    const DIGITS_SIZE: i32 = 110;

    let Some(weapon) = row.weapon else {
        let [panel, name] = NOTHING;
        show(panel, [LEFT, y]);
        show(name, [LEFT + 2, y]);
        return;
    };
    let look = usize::from(row.is_selected) + 2 * usize::from(!row.is_affordable);
    let level = LEVELS[look] + weapon.level;
    let look = index(look);
    let digits = PairDigits {
        zeros: look * DIGITS_SIZE,
        blank: None,
        minus: None,
    };

    show(PANELS + look, [LEFT, y]);
    show(NAMES + 4 * weapon.name + look, [LEFT + 2, y]);
    show(level, [LEFT + 2, y + 2]);
    show(NEW_SIGNS + 4 * i32::from(weapon.is_known) + look, [LEFT, y]);
    pairs(show, weapon.price, 6, digits, [LEFT + 6, y + 2]);
}

/// Lists a question to the player, and the knob of the list, from front to back.
fn signs(editor: &WeaponEditor) -> Vec<Sign> {
    const ANSWERS: usize = 8;

    let text = |question: WeaponQuestion| match question {
        WeaponQuestion::Accept => 2,
        WeaponQuestion::Abandon => 3,
    };

    editor
        .inquiry
        .iter()
        .flat_map(|inquiry| question(inquiry, text(inquiry.question), ANSWERS))
        .chain(handle(&editor.drawer))
        .collect()
}
