use std::fmt::{self, Display, Formatter};

use perihelion_script::{ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{
    Button, Buttons, Choice, Face, GameData, Input, Inquiry, World,
    button::hit,
    inquiry::Answers,
    library::ship_scale,
    naming::STEADY,
    purse,
    scroller::{Scroller, Track},
    sounds::{Reply, Sounds},
};

/// The file that says where the buttons are, and the part of it with the answers to a question.
const HIT_MAP: &str = "X000";
const ANSWERS: Answers = Answers {
    file: HIT_MAP,
    layer: 1,
    yes: 1,
};
/// Where the list is on the screen.
const TOP: i32 = 24;
const BOTTOM: i32 = 0xa8;
const ROW_HEIGHT: i32 = 24;
/// Rows that the list has at least, and that fit on the screen.
const FEWEST_ROWS: usize = 6;
/// What a table says of a blueprint that is in stock, and of one that the player has.
const IN_STOCK: i32 = 1;
const OWNED: u16 = 2;

/// What a blueprint is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub enum BlueprintKind {
    Ships,
    Fighters,
    Modules,
}

impl Display for BlueprintKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ships => "ship type",
            Self::Fighters => "fighter",
            Self::Modules => "module",
        })
    }
}

impl BlueprintKind {
    /// Returns the kind with a number.
    pub(crate) const fn from_number(number: u8) -> Self {
        match number {
            0 => Self::Ships,
            1 => Self::Fighters,
            _ => Self::Modules,
        }
    }

    /// Returns the table with everything of this kind.
    pub const fn table(self) -> Table {
        match self {
            Self::Ships => Table::Ship,
            Self::Fighters => Table::Cv,
            Self::Modules => Table::Module,
        }
    }

    /// Returns the variables with the numbers of the columns that say who has a blueprint, and
    /// whether the player has seen what it is for.
    const fn marks(self) -> [usize; 2] {
        match self {
            Self::Ships => [418, 585],
            Self::Fighters => [198, 584],
            Self::Modules => [222, 1774],
        }
    }
}

/// A blueprint that is for sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blueprint {
    /// The row in the table of its kind.
    pub row: i32,
    /// The class of a ship, or the level of a module.
    pub rank: i32,
    /// What it costs.
    pub price: i32,
    /// Length, width, and height of a ship or fighter.
    pub size: [i32; 3],
    /// How large a ship is shown, where 4096 stands for its own size.
    pub scale: Option<i32>,
    /// Whether the player has ticked it.
    pub is_ticked: bool,
}

impl Blueprint {
    fn read(data: &GameData, world: &World, kind: BlueprintKind, row: i32) -> Self {
        const MODEL_LENGTH: usize = 619;
        const GROWTH: f32 = 0.2;

        let cell = |column: usize| world.cell(data, kind.table(), row, column);
        let (rank, price, size) = match kind {
            BlueprintKind::Ships => (
                cell(416),
                share(cell(419) * 100, 0.01),
                [240, 395, 394].map(cell),
            ),
            BlueprintKind::Fighters => (0, share(cell(199), 0.1), [1054, 1053, 1052].map(cell)),
            BlueprintKind::Modules => (cell(228), share(cell(231), 0.1), [0; 3]),
        };
        let length = world.cell(data, Table::Model, row, MODEL_LENGTH);

        Self {
            row,
            rank,
            price,
            size,
            scale: (kind == BlueprintKind::Ships).then(|| ship_scale(length, GROWTH)),
            is_ticked: false,
        }
    }
}

/// Returns a part of a price.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the original calculates with small floating-point numbers"
)]
fn share(price: i32, part: f32) -> i32 {
    (price as f32 * part) as i32
}

/// What the shop asks the player, or tells them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopQuestion {
    /// Whether to buy the blueprints.
    Buy,
    /// Whether to leave without buying any.
    Leave,
    /// That there is not enough money for all of them.
    TooExpensive,
}

/// What the lower screen does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopStage {
    /// It lets the player do something.
    Idle,
    /// A question appears, and waits for an answer.
    Ask,
    /// The question disappears.
    Answer,
    /// The player has decided to leave.
    Over,
}

/// The buttons on the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub struct ShopButtons {
    pub buy: Button,
    pub back: Button,
    pub tick_all: Button,
    pub clear: Button,
}

impl ShopButtons {
    const NEW: Self = {
        let button = Button {
            face: Face::Ready,
            age: STEADY,
        };

        Self {
            buy: button,
            back: button,
            tick_all: button,
            clear: button,
        }
    };

    fn wait(&mut self) {
        let Self {
            buy,
            back,
            tick_all,
            clear,
        } = self;
        for button in [buy, back, tick_all, clear] {
            button.wait();
        }
    }
}

/// What the screens show, which is how everything was at the end of the pass before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopLabels {
    /// The buttons.
    pub buttons: ShopButtons,
    /// What the ticked blueprints cost.
    pub total: i32,
    /// The chosen blueprint.
    pub chosen: Option<Blueprint>,
}

/// A row of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopRow {
    /// The blueprint in it, unless the row is empty.
    pub blueprint: Option<Blueprint>,
    /// Whether the player has chosen it.
    pub is_selected: bool,
    /// Whether the player has ticked it, or has enough money left for it.
    pub is_affordable: bool,
}

/// A shop that sells blueprints (PLAN).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlueprintShop {
    /// What the blueprints are for.
    pub kind: BlueprintKind,
    /// The player's money.
    pub credits: i32,
    /// Everything that is for sale.
    pub stock: Vec<Blueprint>,
    /// Position of the chosen blueprint.
    pub selected: usize,
    /// What the ticked ones cost.
    pub total: i32,
    /// The rows that are in view.
    pub rows: Vec<ShopRow>,
    /// How far the list has moved.
    pub scroller: Scroller,
    /// What the screens show of all this.
    pub labels: ShopLabels,
    /// The buttons.
    pub buttons: ShopButtons,
    /// A question to the player.
    pub inquiry: Option<Inquiry<ShopQuestion>>,
    /// What the lower screen does.
    pub stage: ShopStage,
    /// Position of the blueprint whose model is loaded.
    pub shown: Option<usize>,
    /// Whether that is still being loaded.
    pub is_loading: bool,
    /// Where the model is, along the line of sight.
    pub distance: i32,
    /// Where the player has moved it to, for the next pass.
    pub next_distance: i32,
    /// How far the model is turned, besides its usual motion.
    pub spin: i32,
    /// Passes so far.
    pub passes: u32,
    /// Passes so far that drew the upper screen.
    pub upper_passes: u32,
}

impl BlueprintShop {
    /// Opens the shop for the kind of blueprints that the world says.
    pub(crate) fn open(data: &GameData, world: &World, script: &ScriptState) -> Self {
        const START: i32 = -0x1_0000;

        let kind = world.blueprints;
        let [owner, _] = kind.marks();
        let rows = i32::try_from(world.table(kind.table()).rows()).unwrap_or(i32::MAX);
        let stock: Vec<_> = (1..rows)
            .filter(|row| world.cell(data, kind.table(), *row, owner) == IN_STOCK)
            .map(|row| Blueprint::read(data, world, kind, row))
            .collect();

        let hidden = stock.len().saturating_sub(FEWEST_ROWS);
        let track = Track {
            length: i32::try_from(hidden).unwrap_or_default() * ROW_HEIGHT,
            span: 120,
            grip: 24,
            top: TOP,
            bottom: BOTTOM,
            step: 2,
            row: ROW_HEIGHT,
        };
        let buttons = ShopButtons::NEW;

        Self {
            kind,
            credits: purse::credits(script),
            labels: ShopLabels {
                buttons,
                total: 0,
                chosen: None,
            },
            stock,
            selected: 0,
            total: 0,
            rows: Vec::new(),
            scroller: Scroller::new(track, 0),
            buttons,
            inquiry: None,
            stage: ShopStage::Idle,
            shown: None,
            is_loading: false,
            distance: START,
            next_distance: START,
            spin: 0,
            passes: 0,
            upper_passes: 0,
        }
    }

    /// Returns the chosen blueprint, unless there is none for sale.
    pub fn chosen(&self) -> Option<&Blueprint> {
        self.stock.get(self.selected)
    }

    /// Tells whether nothing changes until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        self.stage == ShopStage::Idle
            || self.stage == ShopStage::Ask
                && self.inquiry.is_some_and(|inquiry| inquiry.is_still())
    }

    /// Lists what the player can do.
    pub(crate) fn choices(&self) -> Vec<Choice> {
        let can_tick = |blueprint: &&Blueprint| blueprint.is_ticked || self.can_add(blueprint);
        let mut choices: Vec<_> = self
            .stock
            .iter()
            .filter(can_tick)
            .filter_map(|blueprint| self.tick_choice(blueprint))
            .collect();

        if self
            .stock
            .iter()
            .any(|blueprint| !blueprint.is_ticked && self.can_add(blueprint))
        {
            choices.push(Choice::TickAll);
        }
        if self.stock.iter().any(|blueprint| blueprint.is_ticked) {
            choices.extend([Choice::Clear, Choice::Done]);
        }
        choices.push(Choice::Back);
        choices
    }

    fn tick_choice(&self, blueprint: &Blueprint) -> Option<Choice> {
        let row = u16::try_from(blueprint.row).ok()?;
        Some(Choice::Tick(self.kind, row))
    }

    /// Tells whether the player has enough money for another blueprint.
    const fn can_add(&self, blueprint: &Blueprint) -> bool {
        self.credits >= self.total + blueprint.price
    }

    /// Ticks blueprints or clears them, as a choice says.
    pub(crate) fn mark(&mut self, choice: Choice) {
        match choice {
            Choice::Tick(_, row) => {
                let row = i32::from(row);
                let position = self.stock.iter().position(|blueprint| blueprint.row == row);
                if let Some(position) = position {
                    self.selected = position;
                    self.stock[position].is_ticked ^= true;
                }
            }
            Choice::TickAll => {
                self.tick_all();
            }
            Choice::Clear => self.clear(),
            _ => return,
        }
        self.add_up();
    }

    /// Ticks blueprints from the first one on until one is too expensive. Returns whether there
    /// was enough money for all of them.
    fn tick_all(&mut self) -> bool {
        self.add_up();
        let mut total = self.total;

        for blueprint in self
            .stock
            .iter_mut()
            .filter(|blueprint| !blueprint.is_ticked)
        {
            total += blueprint.price;
            if total > self.credits {
                return false;
            }
            blueprint.is_ticked = true;
        }
        true
    }

    fn clear(&mut self) {
        for blueprint in &mut self.stock {
            blueprint.is_ticked = false;
        }
    }

    fn add_up(&mut self) {
        let ticked = self.stock.iter().filter(|blueprint| blueprint.is_ticked);
        self.total = ticked.map(|blueprint| blueprint.price).sum();
    }

    /// Gives the player the ticked blueprints for their price.
    pub(crate) fn sell(&self, data: &GameData, world: &mut World, script: &mut ScriptState) {
        let columns = self.kind.marks();
        let columns = columns.map(|column| data.script.variables()[column].value.into());
        let table = world.table_mut(self.kind.table());

        for blueprint in self.stock.iter().filter(|blueprint| blueprint.is_ticked) {
            for column in columns {
                table.set(blueprint.row, column, OWNED);
            }
        }
        purse::set_credits(script, purse::limit(self.credits - self.total));
    }

    /// Goes through one pass of the main loop, and returns what the player does, if it lasts.
    ///
    /// Buttons on the screen only work while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        input: Input,
        is_open: bool,
        lower: bool,
        sounds: &mut Sounds,
    ) -> Option<Choice> {
        const FASTEST: i32 = 0xf_ffff;

        self.labels = ShopLabels {
            buttons: self.buttons,
            total: self.total,
            chosen: self.chosen().copied(),
        };
        self.passes += 1;
        self.buttons.wait();

        let mut choice = self.advance(data, sounds, input.touch.filter(|_| is_open));
        if self.stage == ShopStage::Idle {
            choice = choice.or(self.browse(input, lower, sounds));
        }
        self.spin = (self.spin - (self.spin >> 5)).clamp(0, FASTEST);
        self.add_up();

        if self.stage == ShopStage::Idle {
            let tap = input.tap.filter(|_| is_open);
            let touched = tap.map_or(0, |tap| hit(data, HIT_MAP, 0, tap));
            choice = choice.or(self.press(touched, sounds));
        }

        if !lower {
            self.upper_passes += 1;
            self.is_loading = self.shown != Some(self.selected);
            self.shown = Some(self.selected);
        }
        self.distance = self.next_distance;
        self.zoom(input);
        choice
    }

    /// Lets a question appear or disappear, and returns how the player leaves after the answer.
    fn advance(
        &mut self,
        data: &GameData,
        sounds: &mut Sounds,
        point: Option<[i32; 2]>,
    ) -> Option<Choice> {
        let inquiry = self.inquiry.as_mut()?;

        match self.stage {
            ShopStage::Idle | ShopStage::Over => {}
            ShopStage::Ask => {
                if inquiry.ask(data, ANSWERS, point, sounds).is_some() {
                    self.stage = ShopStage::Answer;
                }
            }
            ShopStage::Answer => {
                let says_yes = inquiry.dismiss()?;
                let choice = match inquiry.question {
                    ShopQuestion::Buy if says_yes => Choice::Done,
                    ShopQuestion::Leave if says_yes => Choice::Back,
                    _ => {
                        self.stage = ShopStage::Idle;
                        return None;
                    }
                };
                self.stage = ShopStage::Over;
                return Some(choice);
            }
        }
        None
    }

    /// Lets the player look through the list, and tick what is in it.
    fn browse(&mut self, input: Input, lower: bool, sounds: &mut Sounds) -> Option<Choice> {
        /// How fast a model turns when it appears, besides its usual speed.
        const PUSH: i32 = 0x2_ffff;

        self.scroller.scroll(input);
        if lower {
            self.rows = self.visible_rows();
        }

        let [_, y] = input
            .tap
            .filter(|[x, y]| (0x71..0xf0).contains(x) && (TOP + 1..BOTTOM).contains(y))?;
        let position = usize::try_from((self.scroller.position - TOP + y) / ROW_HEIGHT).ok()?;
        let blueprint = *self.stock.get(position)?;
        let is_open = blueprint.is_ticked || self.can_add(&blueprint);
        if is_open {
            self.stock[position].is_ticked ^= true;
        }

        if self.selected != position {
            self.selected = position;
            self.spin = PUSH;
            sounds.reply(Reply::Press);
        }
        self.tick_choice(&blueprint).filter(|_| is_open)
    }

    fn visible_rows(&self) -> Vec<ShopRow> {
        let count = self.stock.len().max(FEWEST_ROWS);
        let first = (self.scroller.position / ROW_HEIGHT) as usize;
        let visible = if self.scroller.is_fixed() {
            FEWEST_ROWS
        } else {
            FEWEST_ROWS + 1
        };

        (first..first + visible)
            .map(|row| row % count)
            .map(|row| {
                let blueprint = self.stock.get(row).copied();
                ShopRow {
                    blueprint,
                    is_selected: row == self.selected,
                    is_affordable: blueprint
                        .is_some_and(|blueprint| blueprint.is_ticked || self.can_add(&blueprint)),
                }
            })
            .collect()
    }

    /// Lets the player use the buttons, and returns what that does to the list.
    fn press(&mut self, touched: u8, sounds: &mut Sounds) -> Option<Choice> {
        const BUY: u8 = 1;
        const BACK: u8 = 2;
        const TICK_ALL: u8 = 3;
        const CLEAR: u8 = 4;

        let mut choice = None;
        match touched {
            BUY if self.total != 0 => {
                self.buttons.buy.press();
                self.open_inquiry(ShopQuestion::Buy);
                sounds.reply(Reply::Press);
            }
            BACK => {
                self.buttons.back.press();
                self.open_inquiry(ShopQuestion::Leave);
                sounds.reply(Reply::Press);
            }
            TICK_ALL => {
                self.buttons.tick_all.press();
                if !self.tick_all() {
                    self.open_inquiry(ShopQuestion::TooExpensive);
                }
                sounds.reply(Reply::Press);
                choice = Some(Choice::TickAll);
            }
            CLEAR => {
                self.buttons.clear.press();
                self.clear();
                choice = Some(Choice::Clear);
            }
            _ => {}
        }

        // This still goes by what was ticked before.
        let face = if self.total == 0 {
            Face::Off
        } else {
            Face::Ready
        };
        self.buttons.buy.turn(face, STEADY);
        choice
    }

    fn open_inquiry(&mut self, question: ShopQuestion) {
        let is_open = question != ShopQuestion::TooExpensive;
        self.inquiry = Some(Inquiry::new(question, is_open));
        self.stage = ShopStage::Ask;
    }

    /// Lets the player move the model closer or away.
    fn zoom(&mut self, input: Input) {
        const STEP: i32 = 0x1000;
        const CLOSEST: i32 = -0x8000;

        let farthest = match self.kind {
            BlueprintKind::Ships => -0x3_0000,
            BlueprintKind::Fighters | BlueprintKind::Modules => -0x1_8000,
        };
        if input.held.any(Buttons::R) {
            self.next_distance += STEP;
        }
        if input.held.any(Buttons::L) {
            self.next_distance -= STEP;
        }
        self.next_distance = self.next_distance.clamp(farthest, CLOSEST);
    }
}
