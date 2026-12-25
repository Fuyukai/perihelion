use perihelion_game::{
    DrawerStage, Game, GameData, WEAPON_CLASS_COUNT, WeaponEditor, WeaponLabels, WeaponQuestion,
    WeaponRow, WeaponSlot, WeaponTraits,
};
use perihelion_graphics::{Backdrop, Command, Picture, Plane};

use crate::{
    Shot, ViewError,
    chart::{Chart, ChartPlan, Figure, LONGEST, OFFER_COLOUR, OWN_COLOUR, reach},
    panel::{Digits, PairDigits, look, number, paint, pairs},
    sheets::{Sheets, handle},
    showroom::{BACKING, Sign, question},
    sky::UPPER,
};

const PLAN: ChartPlan = ChartPlan {
    models: ["A:A01", "A002", "Q001"],
    exhibit: 2,
    grid: 1,
    number: 1,
    letter: 'Q',
    target: [0x15ff, -0xf6c, 0xb160],
    angles: &[0, 0xc000, 0x8000, 0x4000],
};

/// Returns how far the corners for a weapon are from the middle of the chart.
fn measure(traits: WeaponTraits) -> Vec<i32> {
    vec![
        reach(traits.power * traits.shots, [10, 1200]),
        reach(traits.accuracy, [0, 100]),
        // Weapons that also hit what is near are better.
        LONGEST - reach(traits.min_range, [-500, 2000]),
        reach(traits.max_range, [100, 5000]),
    ]
}

/// Draws the screen on which the player changes the weapons of a ship.
#[derive(Debug)]
pub struct WeaponEditorView {
    sheets: Sheets,
    chart: Chart,
}

impl WeaponEditorView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const BANKS: [u8; 3] = [0, 6, 9];

        Ok(Self {
            sheets: Sheets::load(data, "L000", BANKS)?,
            chart: Chart::new(&PLAN),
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

        Ok(Shot::new(self.chart.record(commands, layer), picture))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        editor: &WeaponEditor,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let subject = editor.subject();
        let own = editor.slots[editor.slot].weapon;
        let mut figures = vec![Figure {
            lengths: measure(own.map_or_else(WeaponTraits::default, |weapon| weapon.traits)),
            colour: OWN_COLOUR,
        }];
        if editor.drawer.stage == DrawerStage::Open {
            figures.push(Figure {
                lengths: subject.map_or_else(|| vec![0; 4], |weapon| measure(weapon.traits)),
                colour: OFFER_COLOUR,
            });
        }

        let model = (editor.model, subject.is_some());
        self.chart
            .commands(data, game, editor.passes, model, &figures, layer)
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
