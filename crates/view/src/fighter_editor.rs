use perihelion_game::{
    Fighter, FighterEditor, FighterFilter, FighterLabels, FighterMenu, FighterQuestion, FighterRow,
    FighterTraits, Game, GameData, HANGAR_LIMIT,
};
use perihelion_graphics::{Backdrop, Command, Picture, Plane};

use crate::{
    Shot, ViewError,
    chart::{Chart, ChartPlan, Figure, OFFER_COLOUR, OWN_COLOUR, reach},
    panel::{Digits, PairDigits, look, number, paint, pairs},
    sheets::{Sheets, handle},
    showroom::{BACKING, Sign, question},
    sky::UPPER,
};

const PLAN: ChartPlan = ChartPlan {
    models: ["A:A00", "R000", "A002"],
    exhibit: 1,
    grid: 2,
    number: 0,
    letter: 'R',
    target: [0x1609, -0xf94, 0xb160],
    angles: &[5568, 16384, 27200, 38336, 49152, 59968],
};

/// Returns how far the corners for a fighter are from the middle of the chart.
fn measure(traits: FighterTraits) -> Vec<i32> {
    vec![
        reach(traits.speed, [90, 200]),
        reach(traits.durability, [80, 400]),
        reach(traits.anti_ship, [0, 100]),
        reach(traits.anti_air, [0, 100]),
        reach(traits.endurance, [40, 100]),
        reach(traits.size, [0, 3]),
    ]
}

/// Draws the screen on which the player changes the fighters of a ship.
#[derive(Debug)]
pub struct FighterEditorView {
    sheets: Sheets,
    chart: Chart,
}

impl FighterEditorView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const BANKS: [u8; 3] = [0, 6, 10];

        Ok(Self {
            sheets: Sheets::load(data, "K000", BANKS)?,
            chart: Chart::new(&PLAN),
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        editor: &FighterEditor,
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
        editor: &FighterEditor,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        const CORNERS: usize = 6;

        let lengths = editor
            .compared
            .map(|traits| traits.map_or_else(|| vec![0; CORNERS], measure));
        let figures: Vec<Figure> = lengths
            .into_iter()
            .zip([OWN_COLOUR, OFFER_COLOUR])
            .map(|(lengths, colour)| Figure { lengths, colour })
            .collect();

        let model = (editor.model, editor.subject().is_some());
        self.chart
            .commands(data, game, editor.passes, model, &figures, layer)
    }

    /// Returns what the upper screen says about a type of fighters.
    fn upper(&self, editor: &FighterEditor) -> Picture {
        let [mut text, frame] = self.sheets.upper();
        if let Some(labels) = &editor.labels {
            describe(&self.sheets.list, &mut text, labels.subject);
        }

        self.sheets.picture([text, frame], [])
    }

    /// Returns the list, the fighters on the ship, and what is in front of them.
    fn lower(&self, editor: &FighterEditor) -> Picture {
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

/// Writes what is known of a type of fighters.
fn describe(backdrop: &Backdrop, plane: &mut Plane, fighter: Option<Fighter>) {
    const PRICE: Digits = Digits {
        zero: 590,
        blank: 600,
    };
    const TRAITS: PairDigits = PairDigits {
        zeros: 440,
        blank: Some(795),
        minus: None,
    };
    /// The first of several pictures of a kind.
    const NAMES: i32 = 733;
    const WEAPONS: i32 = 837;
    const CLASSES: i32 = 764;
    const MODELS: i32 = 801;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    let row = fighter.map_or(0, |fighter| fighter.number);
    let price = fighter.map_or(0, |fighter| fighter.price);
    let [first, second] = fighter.map_or([0; 2], |fighter| fighter.weapons);
    let traits = fighter.map_or_else(FighterTraits::default, |fighter| fighter.traits);

    for (animation, at) in [
        (NAMES + row, [16, 1]),
        (WEAPONS + first, [2, 14]),
        (WEAPONS + second, [2, 16]),
        (CLASSES + row, [2, 18]),
        (MODELS + row, [0, 10]),
    ] {
        show(animation, at);
    }
    number(&mut show, price, 6, PRICE, [5, 12]);
    for (value, at) in [
        (traits.speed, [25, 8]),
        (traits.durability, [27, 13]),
        (traits.anti_ship, [25, 19]),
        (traits.anti_air, [16, 19]),
        (traits.endurance, [14, 13]),
        (traits.size, [16, 8]),
    ] {
        pairs(&mut show, value, 6, TRAITS, at);
    }
}

/// Writes the fighters on the ship, and what is around them.
fn write_frame(backdrop: &Backdrop, plane: &mut Plane, labels: &FighterLabels) {
    const TOP: i32 = 32;
    const DIGITS: Digits = Digits {
        zero: 42,
        blank: 52,
    };
    /// Digits that are larger, and nothing in their place.
    const LARGE_ZERO: i32 = 11;
    const LARGE_BLANK: i32 = 41;
    const NAMES: i32 = 79;
    const PRESSED: [i32; 3] = [54, 59, 57];
    const MORE: i32 = 63;
    const LESS: i32 = 66;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    let fighters = labels.fighters;
    let price = fighters.map_or(0, |fighter| fighter.price);
    let size = fighters.map_or(0, |fighter| fighter.traits.size);

    for (sum, y) in labels.sums.into_iter().zip((TOP..).step_by(2)) {
        number(&mut show, sum, 8, DIGITS, [5, y]);
    }
    number(&mut show, size, 1, DIGITS, [30, 40]);
    number(&mut show, price, 7, DIGITS, [24, 42]);
    show(
        NAMES + fighters.map_or(0, |fighter| fighter.number),
        [6, 41],
    );
    write_places(&mut show, labels, size);

    let tens = match labels.count / 10 {
        0 => LARGE_BLANK,
        tens => LARGE_ZERO + tens,
    };
    show(tens, [23, 45]);
    show(LARGE_ZERO + labels.count % 10, [25, 45]);

    let buttons = [(MORE, labels.more), (LESS, labels.less)];
    for (animation, button) in buttons {
        paint(
            backdrop,
            plane,
            look(animation, button),
            button.age,
            [0, TOP],
        );
    }
    for (age, animation) in labels.pressed.into_iter().zip(PRESSED) {
        if let Some(age) = age {
            paint(backdrop, plane, animation, age, [0, TOP]);
        }
    }
}

/// Writes the places for fighters, of which some are free. Those that the ship does not have look
/// different.
fn write_places(show: &mut impl FnMut(i32, [i32; 2]), labels: &FighterLabels, size: i32) {
    const COLUMNS: i32 = 12;
    const LEFT: i32 = 3;
    const TOP: i32 = 43;
    const FREE: i32 = 70;
    const MISSING: i32 = 69;
    /// What stands in front of the pictures of fighters by their size.
    const TAKEN: i32 = 70;
    const TAKEN_BEYOND: i32 = 74;

    for place in 0..HANGAR_LIMIT {
        let exists = place < labels.room;
        let is_taken = place < labels.count * size;
        if is_taken && place % size != 0 {
            continue;
        }

        let animation = match (is_taken, exists) {
            (true, true) => TAKEN + size,
            (true, false) => TAKEN_BEYOND + size,
            (false, true) => FREE,
            (false, false) => MISSING,
        };
        show(
            animation,
            [LEFT + place % COLUMNS, TOP + place / COLUMNS * 2],
        );
    }
}

/// Writes what is around the list: the buttons and the menus.
fn write_menu(backdrop: &Backdrop, plane: &mut Plane, labels: &FighterLabels) {
    const EQUIP: i32 = 0;
    const BUTTON_BY_SIZE: i32 = 3;
    const BUTTON_BY_CLASS: i32 = 5;
    const SIZES: i32 = 9;
    const NO_SIZES: i32 = 11;
    const CLASSES: i32 = 12;
    const NO_CLASSES: i32 = 14;
    /// The first pictures of the entries, and which entry stands for everything.
    const SIZE_ENTRIES: (i32, i32) = (21, 3);
    const CLASS_ENTRIES: (i32, i32) = (29, 2);
    const HEADING_SIZES: i32 = 15;
    const HEADING_CLASSES: i32 = 18;
    const HEADING_EVERYTHING: i32 = 20;

    if !labels.has_list {
        return;
    }

    let mut show =
        |animation: i32, age: u32, at: [i32; 2]| paint(backdrop, plane, animation, age, at);
    show(look(EQUIP, labels.equip), labels.equip.age, [0, 0]);

    let panels: &[i32] = match labels.menu {
        FighterMenu::Untouched => &[],
        FighterMenu::Closed => &[NO_CLASSES, BUTTON_BY_CLASS, NO_SIZES, BUTTON_BY_SIZE],
        FighterMenu::Sizes => &[NO_CLASSES, SIZES, BUTTON_BY_CLASS],
        FighterMenu::Classes => &[NO_SIZES, CLASSES, BUTTON_BY_SIZE],
    };
    for panel in panels {
        show(*panel, 0, [0, 0]);
    }

    let (heading, chosen) = match labels.filter {
        FighterFilter::Everything => (HEADING_EVERYTHING, None),
        FighterFilter::Size(size) => (HEADING_SIZES + size, Some(size)),
        FighterFilter::Class(class) => (HEADING_CLASSES + class, Some(class)),
    };
    show(heading, 0, [19, 2]);

    let (first, last) = match labels.menu {
        FighterMenu::Sizes => SIZE_ENTRIES,
        FighterMenu::Classes => CLASS_ENTRIES,
        FighterMenu::Untouched | FighterMenu::Closed => return,
    };
    let chosen = chosen.unwrap_or(last);
    for entry in 0..=last {
        show(first + 2 * entry + i32::from(entry == chosen), 0, [0, 0]);
    }
}

/// Writes the part of the list that is in view.
fn write_rows(backdrop: &Backdrop, plane: &mut Plane, editor: &FighterEditor) {
    const TOP: i32 = 0x24;
    const HEIGHT: usize = 3;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    for (row, y) in editor.rows.iter().zip((TOP..).step_by(HEIGHT)) {
        write_row(&mut show, row, y);
    }
}

/// Writes a row of the list.
fn write_row(show: &mut impl FnMut(i32, [i32; 2]), row: &FighterRow, y: i32) {
    const LEFT: i32 = 19;
    const NAMES: i32 = 609;
    const NOTHING: i32 = 611;
    const SIZES: i32 = 550;
    const SIZES_COUNT: i32 = 10;
    const NEW_SIGNS: i32 = 601;
    const DIGITS_SIZE: i32 = 110;

    let Some(fighter) = row.fighter else {
        show(NOTHING, [LEFT, y]);
        return;
    };
    let look = i32::from(row.is_selected) + 2 * i32::from(!row.is_affordable);
    let digits = PairDigits {
        zeros: look * DIGITS_SIZE,
        blank: None,
        minus: None,
    };

    show(NAMES + 4 * fighter.number + look, [LEFT, y]);
    show(
        SIZES + SIZES_COUNT * look + fighter.traits.size,
        [LEFT + 3, y + 2],
    );
    show(
        NEW_SIGNS + 4 * i32::from(fighter.is_known) + look,
        [LEFT, y],
    );
    pairs(show, fighter.price, 6, digits, [LEFT + 7, y + 2]);
}

/// Lists a question to the player, and the knob of the list, from front to back.
fn signs(editor: &FighterEditor) -> Vec<Sign> {
    const ANSWERS: usize = 8;

    let text = |question: FighterQuestion| match question {
        FighterQuestion::Accept => 2,
        FighterQuestion::Clear => 3,
        FighterQuestion::Abandon => 4,
    };

    editor
        .inquiry
        .iter()
        .flat_map(|inquiry| question(inquiry, text(inquiry.question), ANSWERS))
        .chain(handle(&editor.drawer))
        .collect()
}
