use perihelion_game::{
    Blueprint, BlueprintKind, BlueprintShop, Button, Face, Game, GameData, Light, ShopQuestion,
    ShopRow,
};
use perihelion_graphics::{
    Backdrop, Command, Fade, Finish, List, Picture, Plane, SpriteSheet, Window,
};

use crate::{
    Shot, ViewError,
    panel::{PairDigits, number, paint, pairs, play},
    preview::{self, LENS, Preview, Stance, near},
    props::{aim, look_through, shine},
    showroom::{ANSWERS, DIGITS, Sign, knob, question},
    sky::UPPER,
    stage::load,
};

const LIST_PRIORITY: u8 = 1;
const FRAME_PRIORITY: u8 = 2;
const FRAME_BANK: u8 = 0;
const GRID_BANK: u8 = 7;
const LIST_BANK: u8 = 8;
/// The first of ten digits in the sums.
const ZERO: i32 = 1;

/// Draws a shop for blueprints.
#[derive(Debug)]
pub struct BlueprintsView {
    frame: Backdrop,
    grid: Backdrop,
    signs: SpriteSheet,
    /// The list of the last kind of blueprints.
    list: Option<(BlueprintKind, Backdrop)>,
    preview: Preview,
}

impl BlueprintsView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/X000OBJ.obd";

        Ok(Self {
            frame: load(data, "X000BG1")?,
            grid: load(data, "X000BG2")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            list: None,
            preview: Preview::new(data)?,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        shop: &BlueprintShop,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        if self.list.as_ref().is_none_or(|(old, _)| *old != shop.kind) {
            let name = format!("X00{}BG3", shop.kind as u8);
            self.list = Some((shop.kind, load(data, &name)?));
        }

        let commands = self.commands(data, game, shop, layer)?;
        let scene = self.preview.record(game, commands);
        Ok(Shot::new(Some(scene), self.picture(shop, layer)))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        shop: &BlueprintShop,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        /// What is not ticked has no light, so that only the lines around it show.
        const OUTLINED: Finish = Finish {
            alpha: None,
            group: 8,
            has_fog: false,
        };

        // Nothing is there in an empty shop, not even what is far away.
        let Some(blueprint) = shop.chosen() else {
            return Ok(vec![Command::Swap]);
        };
        let mut commands = shine(0, light(blueprint)).to_vec();
        if layer != UPPER {
            commands.push(Command::Swap);
            return Ok(commands);
        }

        let row = blueprint.row;
        let (name, is_ship) = match shop.kind {
            BlueprintKind::Ships => (format!("S{row:03}"), true),
            BlueprintKind::Fighters => (format!("R{row:03}"), false),
            BlueprintKind::Modules => (format!("T{row:03}"), false),
        };
        self.preview.load(data, name, is_ship)?;

        let stance = Stance {
            distance: shop.distance,
            spin: shop.spin,
            scale: blueprint.scale,
            finish: (!blueprint.is_ticked).then_some(OUTLINED),
        };

        commands.extend(preview::start());
        self.preview.show_space(shop.upper_passes, &mut commands);
        commands.extend(aim(&near()));
        commands.extend(look_through(&LENS));
        if !shop.is_loading {
            self.preview.show_model(game, stance, &mut commands);
        }
        commands.push(Command::Swap);
        Ok(commands)
    }

    fn picture(&self, shop: &BlueprintShop, layer: usize) -> Picture {
        let mut picture = Picture::default();
        let Some((_, backdrop)) = &self.list else {
            return picture;
        };
        let mut list = backdrop.plane(LIST_PRIORITY, LIST_BANK);

        if layer == UPPER {
            if let Some(blueprint) = &shop.labels.chosen {
                describe(backdrop, &mut list, shop.kind, blueprint);
            }
            picture.planes.push((self.grid(shop), Fade::default()));
        } else {
            write_rows(backdrop, &mut list, shop);
            picture.planes.push((self.frame(shop), Fade::default()));
            picture.object_tiles.clone_from(&self.signs.tiles);
            picture.objects = signs(shop)
                .into_iter()
                .flat_map(|(animation, age, at)| self.signs.objects(animation, age, at))
                .collect();
            picture.object_palette.load(0, &self.signs.palette);
        }

        let palette = &mut picture.plane_palette;
        palette.load(FRAME_BANK, &self.frame.palette);
        palette.load(GRID_BANK, &self.grid.palette);
        palette.load(LIST_BANK, &backdrop.palette);
        picture.planes.push((list, Fade::default()));
        picture
    }

    /// Returns the lines over space.
    fn grid(&self, shop: &BlueprintShop) -> Plane {
        const ANIMATIONS: [usize; 2] = [0, 8];

        let mut plane = self.grid.plane(FRAME_PRIORITY, GRID_BANK);
        plane.glow = Some([10, 16]);
        for animation in ANIMATIONS {
            play(&self.grid, &mut plane, animation, shop.passes - 1, [0, 0]);
        }
        plane
    }

    /// Writes the buttons and the sums.
    fn frame(&self, shop: &BlueprintShop) -> Plane {
        const HEADINGS: i32 = 0x18;
        const PICTURES: i32 = 0x15;
        const SIGNS: [usize; 2] = [0x1b, 0x1c];
        const LEFT: i32 = 5;
        const LIMIT: i32 = 99_999_999;

        let mut plane = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        let labels = &shop.labels;
        let buttons = &labels.buttons;
        let age = shop.passes - 1;

        // Signs that start again are a pass behind.
        for animation in SIGNS {
            play(
                &self.frame,
                &mut plane,
                animation,
                age.saturating_sub(1),
                [0, 0],
            );
        }

        let mut show = |animation: i32, age: u32, at: [i32; 2]| {
            paint(&self.frame, &mut plane, animation, age, at);
        };
        for animation in [HEADINGS, PICTURES] {
            show(animation + shop.kind as i32, age, [0, 0]);
        }
        let mut press = |[ready, pressed, off]: [i32; 3], button: Button| {
            let animation = match button.face {
                Face::Ready => ready,
                Face::Pressed => pressed,
                Face::Off => off,
            };
            show(animation, button.age, [0, 0]);
        };
        press([0xb, 0xc, 0xd], buttons.buy);
        press([0xe, 0xf, 0xe], buttons.back);
        press([0x10, 0x11, 0x10], buttons.tick_all);
        press([0x12, 0x13, 0x12], buttons.clear);

        let left = (shop.credits - labels.total).clamp(0, LIMIT);
        let mut show = |animation: i32, at: [i32; 2]| show(animation, 0, at);
        for (sum, y) in [shop.credits, labels.total, left]
            .into_iter()
            .zip([0xf, 0x11, 0x13])
        {
            number(&mut show, sum, 8, ZERO, [LEFT, y]);
        }
        plane
    }
}

/// Returns the light on a blueprint.
fn light(blueprint: &Blueprint) -> Light {
    if blueprint.is_ticked {
        Light::new([0x999, -0xb33, -0x199], [31; 3])
    } else {
        Light::new([0, 0xef4, 0x5b1], [0; 3])
    }
}

/// Lists a question to the player and the knob of the list, from front to back.
fn signs(shop: &BlueprintShop) -> Vec<Sign> {
    let text = |question: ShopQuestion| match question {
        ShopQuestion::Buy => 2,
        ShopQuestion::Leave => 3,
        ShopQuestion::TooExpensive => 4,
    };
    let asked = shop.inquiry.iter();
    asked
        .flat_map(|inquiry| question(inquiry, text(inquiry.question), ANSWERS))
        .chain([knob(&shop.scroller)])
        .collect()
}

/// Writes the name of a blueprint, and what is known of it.
fn describe(backdrop: &Backdrop, plane: &mut Plane, kind: BlueprintKind, blueprint: &Blueprint) {
    const NAMES: i32 = 0x5ff;
    const CLASSES: i32 = 0xe;
    const LEVELS: i32 = 0x6fb;
    const SIZE_LEFT: i32 = 0x19;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    show(NAMES + blueprint.row, [1, 1]);
    match kind {
        BlueprintKind::Ships => show(CLASSES + blueprint.rank, [0xd, 1]),
        BlueprintKind::Fighters => {}
        BlueprintKind::Modules => {
            show(LEVELS + blueprint.rank, [0xf, 1]);
            return;
        }
    }
    for (value, y) in blueprint.size.into_iter().zip(0x12..) {
        number(&mut show, value, 4, DIGITS, [SIZE_LEFT, y]);
    }
}

/// Writes the part of the list that is in view.
fn write_rows(backdrop: &Backdrop, plane: &mut Plane, shop: &BlueprintShop) {
    const LOWER_TOP: i32 = 256;
    const ROW_HEIGHT: i32 = 24;
    const TOP: i32 = 0x23;
    const HEIGHT: usize = 3;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    for (row, y) in shop.rows.iter().zip((TOP..).step_by(HEIGHT)) {
        write_row(&mut show, shop.kind, row, y);
    }

    let scroll = shop.scroller.position % ROW_HEIGHT;
    plane.scroll[1] = LOWER_TOP + scroll;
    plane.window = Some(Window::Within([0x70..0xf0, 0x18..0xa8]));
    plane.list = Some(List {
        passed: shop.scroller.position - scroll,
        start: LOWER_TOP,
    });
}

/// Writes a row of the list.
fn write_row(show: &mut impl FnMut(i32, [i32; 2]), kind: BlueprintKind, row: &ShopRow, y: i32) {
    const LEFT: i32 = 0xe;
    const PANELS: i32 = 0x20d;
    const NOTHING: i32 = 0x20f;
    const BOXES: [i32; 4] = [0x205, 0x206, 0x208, 0x208];
    const EMPTY_BOX: i32 = 4;
    const CLASSES: i32 = 0x18;
    const NAMES: i32 = 0x213;
    const NAME_COUNT: i32 = 0xfb;
    /// Pairs of digits, which stand for levels as well.
    const PAIRS: i32 = 0x40;
    const PAIR_COUNT: i32 = 110;

    let Some(blueprint) = &row.blueprint else {
        show(NOTHING, [LEFT, y]);
        return;
    };
    let look = i32::from(row.is_selected) + 2 * i32::from(!row.is_affordable);
    let zeros = PAIRS + look * PAIR_COUNT;
    let empty = if blueprint.is_ticked { 0 } else { EMPTY_BOX };

    show(PANELS + look, [LEFT, y]);
    show(BOXES[look as usize] + empty, [LEFT, y]);
    match kind {
        BlueprintKind::Ships => show(CLASSES + look + 4 * blueprint.rank, [LEFT + 3, y + 2]),
        BlueprintKind::Fighters => {}
        BlueprintKind::Modules => show(zeros + blueprint.rank, [LEFT + 4, y + 2]),
    }
    show(NAMES + look * NAME_COUNT + blueprint.row, [LEFT + 2, y]);
    let digits = PairDigits {
        zeros,
        blank: None,
        minus: None,
    };
    pairs(show, blueprint.price, 6, digits, [LEFT + 12, y + 2]);
}
