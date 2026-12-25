use std::{ops::RangeInclusive, sync::Arc};

use perihelion_script::{ScriptState, Table};

use crate::{
    Buttons, Choice, Face, GameData, Input, Inquiry, Part, World,
    button::hit,
    inquiry::Answers,
    purse::{credits, limit},
    scroller::{Scroller, Track},
    sounds::{Reply, Sounds},
    world::{
        MODULE_COUNT, SHIP_MODULE_PLACES, SHIP_MODULES, SHIP_TYPE, set_ship_number, ship_number,
    },
};

/// The file that says where the buttons are, and its parts.
const HIT_MAP: &str = "J000";
const FRAME: usize = 0;
const LIST: usize = 1;
const SHAPE_MENU: usize = 2;
const CATEGORY_MENU: usize = 3;
const ANSWERS: Answers = Answers {
    file: HIT_MAP,
    layer: FRAME,
    yes: 6,
};

/// Where the list is on the screen.
const TOP: i32 = 32;
const BOTTOM: i32 = 0x80;
const ROW_HEIGHT: i32 = 24;
/// Rows that the list has at least, and that fit on the screen.
const FEWEST_ROWS: usize = 4;

/// Kinds of modules. Those of which a ship can have several come last.
const BRIDGE: i32 = 0;
const ENGINE: i32 = 8;
const HANGAR: i32 = 9;
const QUARTERS: i32 = 12;
/// Something that does the work of people.
const MACHINERY: i32 = 36;
const COMMON: [i32; 3] = [HANGAR, 11, QUARTERS];

/// Cells of the plan of a hull, which are as large as those of a module.
const CELL: i32 = 8;
const PLAN_COLUMNS: usize = 64;
/// The bit of a cell that something stands on.
const TAKEN: u8 = 0x80;
/// Size of a module that takes up all of its cells.
const MODULE_SIZE: i32 = 24;
const MODULE_CELLS: i32 = 3;
/// Half a cell, which the player can miss a place by.
const TOLERANCE: i32 = 4;
/// The part of a hull in which a module can be let go of.
const HIGHEST: i32 = 24;
const LOWEST: i32 = 0x90;
/// Room to the right of a module.
const MARGIN: i32 = 28;

/// Numbers of units in space for a pixel, and for the width of the screen.
const PIXEL: f32 = 41.300_78;
const SCREEN: f32 = 10_557.0;

/// How bright the list becomes.
const FULL_FADE: i32 = 31;

/// How many groups of modules there are.
pub const CATEGORY_COUNT: usize = 14;
/// How many shapes modules can have.
pub const SHAPE_COUNT: usize = 11;

/// The cells that modules of each shape take up, row by row.
const SHAPES: [[[u8; 3]; 3]; SHAPE_COUNT] = [
    [[0, 0, 0], [1, 1, 0], [1, 1, 0]],
    [[0, 0, 0], [1, 1, 1], [1, 1, 1]],
    [[1, 1, 0], [1, 1, 0], [1, 1, 0]],
    [[0, 0, 0], [1, 1, 1], [0, 0, 0]],
    [[0, 1, 0], [0, 1, 0], [0, 1, 1]],
    [[1, 1, 1], [1, 1, 1], [1, 1, 1]],
    [[0, 1, 0], [1, 1, 1], [1, 1, 1]],
    [[0, 1, 0], [0, 1, 0], [1, 1, 0]],
    [[0, 1, 0], [0, 1, 0], [1, 1, 1]],
    [[0, 0, 0], [1, 1, 0], [0, 0, 0]],
    [[0, 0, 0], [0, 1, 0], [0, 1, 0]],
];

/// Something to build into a ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names say everything")]
pub struct Module {
    /// Its row in the table of modules.
    pub number: i32,
    pub name: i32,
    pub level: i32,
    /// Whether the player has had one before.
    pub is_known: bool,
    /// Its price for this ship.
    pub price: i32,
    pub shape: usize,
    pub category: usize,
    /// What it is, where some numbers stand for a bridge, an engine, or a hangar.
    pub kind: i32,
    /// What it is good for, and how much.
    pub effects: [(i32, i32); 2],
}

impl Module {
    fn read(data: &GameData, world: &World, number: i32, size: i32) -> Self {
        const LEVEL: usize = 228;
        const IS_KNOWN: usize = 233;
        const EFFECTS: [(usize, usize); 2] = [(227, 225), (224, 226)];
        const TENFOLD: i32 = 10;

        let cell = |column: usize| world.cell(data, Table::Module, number, column);
        let index = |column: usize| usize::try_from(cell(column)).unwrap_or_default();

        Self {
            number,
            name: cell(221),
            level: cell(LEVEL),
            is_known: cell(IS_KNOWN) != 0,
            price: price(data, world, number, size),
            shape: index(229),
            category: index(230),
            kind: cell(KIND),
            effects: EFFECTS.map(|(effect, amount)| {
                let effect = cell(effect);
                let unit = if effect == TENFOLD { TENFOLD } else { 1 };
                (effect, cell(amount) * unit)
            }),
        }
    }

    /// Returns how much it is good for on a ship of some size.
    fn amounts(&self, size: i32) -> [i32; 2] {
        const FOR_EACH_SIZE: RangeInclusive<i32> = 36..=38;

        let [(effect, first), (_, second)] = self.effects;
        let share = if FOR_EACH_SIZE.contains(&effect) {
            size
        } else {
            1
        };
        [first * share, second]
    }

    /// Tells which of nine cells it takes up, row by row.
    pub fn cells(&self) -> [bool; 9] {
        let shape = SHAPES.get(self.shape).unwrap_or(&SHAPES[0]);
        std::array::from_fn(|at| shape[at / 3][at % 3] != 0)
    }
}

/// The variable with the column that says what a module is.
const KIND: usize = 1071;

fn price(data: &GameData, world: &World, number: i32, size: i32) -> i32 {
    const COST: usize = 231;

    size * world.cell(data, Table::Module, number, COST)
}

/// How a module of a ship is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// It is not in its place yet.
    Loose,
    /// It is built in.
    Fixed,
    /// The player moves it.
    Held,
}

/// A module that a ship has or will have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fitting {
    /// The module.
    pub module: Module,
    /// Its left and upper edge on the plan of the hull.
    pub position: [i32; 2],
    /// Whether it is built in.
    pub hold: Hold,
}

/// By what the list can be narrowed down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names say everything")]
pub enum Trait {
    Shape,
    Category,
}

/// The modules that the list has: those with one shape or in one category, or all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    /// What they have in common.
    pub by: Trait,
    /// The number of that shape or category, unless it is any.
    pub value: Option<usize>,
}

impl Selection {
    fn has(self, module: &Module) -> bool {
        let value = match self.by {
            Trait::Shape => module.shape,
            Trait::Category => module.category,
        };
        self.value.is_none_or(|wanted| wanted == value)
    }
}

/// What the scene asks the player, or tells them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleQuestion {
    /// Whether to accept the changes.
    Accept,
    /// Whether to take everything out.
    Clear,
    /// Whether to leave everything as it was.
    Abandon,
    /// That something is not in its place yet.
    IsLoose,
    /// That there is no bridge.
    NeedsBridge,
    /// That there is no engine.
    NeedsEngine,
}

/// What the player can do on the lower screen, unless there is a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleStage {
    /// They can move modules on the plan.
    Plan,
    /// The list appears.
    Opening,
    /// They can choose from the list.
    List,
    /// The list disappears.
    Closing,
}

/// What the upper screen is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Topic {
    Nothing,
    /// A row of the list.
    Offer,
    /// A module of the ship, by its position.
    Fitting(usize),
}

/// A row of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleRow {
    /// What is in it, unless it is empty.
    pub module: Option<Module>,
    /// Whether the player has chosen it.
    pub is_selected: bool,
    /// Whether the ship can have it, and the player can pay for it.
    pub is_available: bool,
}

/// The buttons that the player can press while they look at the plan, in the order of their
/// pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlanButton {
    Finish,
    Back,
    Remove,
    Clear,
}

/// What the screens show of a pass. Some of it shows at once, and some only in the pass after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleLabels {
    /// Passes since the buttons for being done, for going back, for taking a module out, and for
    /// taking out all of them were pressed, if they ever were.
    pub pressed: [Option<u32>; 4],
    /// How the buttons for moving to the right and to the left look.
    pub arrows: [Face; 2],
    /// Whether the chosen module can be added.
    pub can_install: bool,
    /// The menu that is open.
    pub menu: Option<Trait>,
    /// What the list has.
    pub selection: Selection,
    /// The chosen module of the list.
    pub offer: Option<Module>,
    /// The module that the upper screen is about.
    pub subject: Option<Module>,
    /// How much it is good for.
    pub amounts: [i32; 2],
    /// Whether there ever was a moment without one.
    pub was_blank: bool,
    /// Which categories the ship has a module of.
    pub categories: [bool; CATEGORY_COUNT],
    /// The player's money, what they spend, what they get back, and what is left.
    pub sums: [i32; 4],
    /// The crew that the ship needs, and that it has room for.
    pub crew: [i32; 2],
}

/// The ship that is remodeled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    /// How much larger everything is than in the smallest ships.
    size: i32,
    crew: [i32; 2],
    has_catapult: bool,
    /// Width of the plan.
    width: i32,
}

/// The screen on which the player builds modules into a ship (SHIPEDIT).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleEditor {
    /// Type of the ship.
    pub ship: i32,
    frame: Frame,
    /// The cells of the plan, each with what it is for and whether something stands on it.
    plan: Vec<u8>,
    /// The modules of the ship.
    pub fittings: Vec<Fitting>,
    /// Position of the module that the player chose last.
    pub selected: usize,
    /// Where the player touched the module that they hold.
    held_at: Option<[i32; 2]>,
    /// How far the plan has moved, in units of space.
    pub shift: i32,
    /// How fast it moves.
    pub speed: f32,
    /// The modules in the list.
    pub offers: Vec<Module>,
    /// What the list has, as of the next pass.
    pub selection: Selection,
    /// What it has now.
    listed: Selection,
    /// The menu that is open.
    pub menu: Option<Trait>,
    /// The rows that are in view.
    pub rows: Vec<ModuleRow>,
    /// How far the list has moved.
    pub scroller: Scroller,
    /// The chosen row.
    pub chosen: usize,
    /// How bright the list is, up to 31.
    pub fade: i32,
    /// What the player can do.
    pub stage: ModuleStage,
    /// A question to the player.
    pub inquiry: Option<Inquiry<ModuleQuestion>>,
    topic: Topic,
    pressed: [Option<u32>; 4],
    arrows: [Face; 2],
    /// What the screens show, if they have anything to show yet.
    pub labels: Option<ModuleLabels>,
    /// The same as of this pass. The upper screen shows most of it at once.
    pub fresh: Option<ModuleLabels>,
    /// Passes so far.
    pub passes: u32,
    /// Numbers of the modules that the ship had at first, with what the player gets for each.
    backup: Vec<(i32, i32)>,
    is_accepted: bool,
}

impl ModuleEditor {
    /// Opens the scene.
    pub(crate) fn open(data: &GameData, world: &World) -> Self {
        const SIZE: usize = 1089;
        const CREW: [usize; 2] = [243, 242];
        const CATAPULT: usize = 250;

        let record = world.dock.record;
        let ship = ship_number(&world.ships[record], SHIP_TYPE);
        let cell = |column: usize| world.cell(data, Table::Ship, ship, column);
        let size = cell(SIZE);
        let plan = read_plan(data, ship);
        let selection = Selection {
            by: Trait::Category,
            value: None,
        };
        let track = Track {
            length: 0,
            span: 72,
            grip: 24,
            top: TOP,
            bottom: BOTTOM,
            step: 2,
        };
        let backup = numbers(&world.dock.backup[record], SHIP_MODULES)
            .filter(|number| *number != 0)
            .map(|number| (number, price(data, world, number, size)))
            .collect();

        let mut editor = Self {
            ship,
            frame: Frame {
                size,
                crew: CREW.map(cell),
                has_catapult: cell(CATAPULT) != 0,
                width: plan_width(&plan),
            },
            plan,
            fittings: Vec::new(),
            selected: 0,
            held_at: None,
            shift: 0,
            speed: 0.0,
            offers: Vec::new(),
            selection,
            listed: selection,
            menu: None,
            rows: Vec::new(),
            scroller: Scroller::new(track, 0),
            chosen: 0,
            fade: 0,
            stage: ModuleStage::Opening,
            inquiry: None,
            topic: Topic::Nothing,
            pressed: [None; 4],
            arrows: [Face::Ready; 2],
            labels: None,
            fresh: None,
            passes: 0,
            backup,
            is_accepted: false,
        };
        editor.list_offers(data, world);
        editor.board(data, world);
        editor
    }

    /// Takes over what the ship has.
    fn board(&mut self, data: &GameData, world: &World) {
        /// Columns of a position, whose rows are in the same number.
        const WIDTH: i32 = 512;

        let ship = &world.ships[world.dock.record];
        let modules = numbers(ship, SHIP_MODULES).zip(numbers(ship, SHIP_MODULE_PLACES));
        for (number, place) in modules.filter(|(number, _)| *number != 0) {
            let position = [place % WIDTH, place / WIDTH];
            let module = Module::read(data, world, number, self.frame.size);
            self.mark(&module, position.map(|edge| edge + TOLERANCE), true);
            self.fittings.push(Fitting {
                module,
                position,
                hold: Hold::Fixed,
            });
        }
    }

    /// Changes the ship if the player has accepted this, and takes back the bill otherwise.
    pub(crate) fn close(&self, world: &mut World) {
        const PART: usize = Part::Modules as usize;

        let record = world.dock.record;
        let ship = &mut Arc::make_mut(&mut world.ships)[record];
        if !self.is_accepted {
            let places = SHIP_MODULES..SHIP_MODULE_PLACES + MODULE_COUNT * 4;
            ship[places.clone()].copy_from_slice(&world.dock.backup[record][places]);
            world.dock.bill.spent[PART] = 0;
            world.dock.bill.returned[PART] = 0;
            return;
        }

        for at in 0..MODULE_COUNT {
            let fitting = self.fittings.get(at);
            let number = fitting.map_or(0, |fitting| fitting.module.number);
            set_ship_number(ship, SHIP_MODULES + at * 4, number);
            if let Some([x, y]) = fitting.map(|fitting| fitting.position) {
                set_ship_number(ship, SHIP_MODULE_PLACES + at * 4, x + y * 512);
            }
        }
        self.charge(world);
    }

    /// Notes that the player accepts the changes.
    pub(crate) const fn accept(&mut self) {
        self.is_accepted = true;
    }

    /// Tells whether nothing changes until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        let is_steady = matches!(self.stage, ModuleStage::Plan | ModuleStage::List);
        let is_asked = self.inquiry.is_none_or(|inquiry| inquiry.is_still());

        is_steady && is_asked && self.held_at.is_none() && self.speed.abs() < 1.0
    }

    /// Lists what the player can do. Modules that are not in their place yet can go to the first
    /// one that is free.
    pub(crate) fn choices(
        &self,
        data: &GameData,
        world: &World,
        script: &ScriptState,
    ) -> Vec<Choice> {
        let money = left(world, script);
        let mut choices: Vec<_> = self
            .known_modules(data, world)
            .iter()
            .filter(|module| self.can_have(module) && module.price <= money)
            .filter_map(|module| Some(Choice::Install(u16::try_from(module.number).ok()?)))
            .collect();

        let fittings = self.fittings.iter().enumerate();
        choices.extend(
            fittings
                .filter(|(_, fitting)| fitting.hold != Hold::Fixed)
                .filter_map(|(at, fitting)| Some(Choice::Fit(at, self.find_place(fitting)?))),
        );
        choices.extend((0..self.fittings.len()).map(Choice::Remove));
        choices.push(Choice::Clear);
        if self.verdict() == ModuleQuestion::Accept {
            choices.push(Choice::Done);
        }
        choices.push(Choice::Back);
        choices
    }

    fn find_place(&self, fitting: &Fitting) -> Option<[i32; 2]> {
        let columns = (0..=self.frame.width - MARGIN).step_by(CELL as usize);

        columns
            .flat_map(|x| {
                (HIGHEST..=LOWEST)
                    .step_by(CELL as usize)
                    .map(move |y| [x, y])
            })
            .find(|place| self.fits(&fitting.module, *place))
    }

    /// Goes through one pass of the main loop, and returns what the player does, if it lasts.
    ///
    /// Buttons on the screen only work while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        input: Input,
        is_open: bool,
        lower: bool,
    ) -> Option<Choice> {
        self.labels = self.fresh;
        self.passes += 1;
        for age in self.pressed.iter_mut().flatten() {
            *age += 1;
        }
        if self.selection != self.listed {
            self.list_offers(data, world);
        }

        let money = left(world, script);
        let seen = Input {
            tap: input.tap.filter(|_| is_open),
            touch: input.touch.filter(|_| is_open),
            ..input
        };
        self.push(data, seen);
        let choice = if self.inquiry.is_some() {
            self.ask(data, seen, &mut world.sounds)
        } else {
            match self.stage {
                ModuleStage::Plan => {
                    let choice = self.press(data, seen, &mut world.sounds);
                    choice.or(self.arrange(input.touch, &mut world.sounds))
                }
                ModuleStage::Opening => {
                    self.fade = (self.fade + 2).min(FULL_FADE);
                    if self.fade == FULL_FADE {
                        self.stage = ModuleStage::List;
                    }
                    self.browse(data, money, [input, seen], &mut world.sounds)
                }
                ModuleStage::List => self.browse(data, money, [input, seen], &mut world.sounds),
                ModuleStage::Closing => {
                    self.fade = (self.fade - 2).max(0);
                    if self.fade == 0 {
                        self.stage = ModuleStage::Plan;
                    }
                    None
                }
            }
        };

        let can_install = self.can_install(money);
        self.charge(world);
        self.fresh = Some(self.describe(world, script, can_install));
        if lower {
            self.slide();
        }
        choice
    }

    /// Lists the modules that the player can have.
    fn list_offers(&mut self, data: &GameData, world: &World) {
        self.listed = self.selection;
        self.offers = self
            .known_modules(data, world)
            .into_iter()
            .filter(|module| self.selection.has(module))
            .collect();

        let hidden = self.offers.len().saturating_sub(FEWEST_ROWS);
        let hidden = i32::try_from(hidden).unwrap_or_default();
        self.scroller.stretch(hidden * ROW_HEIGHT);
    }

    /// Goes through all modules whose blueprints the player has.
    fn known_modules(&self, data: &GameData, world: &World) -> Vec<Module> {
        const BLUEPRINT: usize = 222;
        const OWNED: i32 = 2;

        let rows = i32::try_from(world.table(Table::Module).rows()).unwrap_or(i32::MAX);
        (0..rows)
            .filter(|row| world.cell(data, Table::Module, *row, BLUEPRINT) == OWNED)
            .map(|row| Module::read(data, world, row, self.frame.size))
            .collect()
    }

    /// Tells whether the ship has room for another module of this kind.
    fn can_have(&self, module: &Module) -> bool {
        self.is_allowed(module.kind)
            && self.fittings.len() < MODULE_COUNT
            && (module.kind != HANGAR || self.frame.has_catapult)
    }

    /// Tells whether the ship can have more than one module of a kind, or has none so far.
    fn is_allowed(&self, kind: i32) -> bool {
        let mut fittings = self.fittings.iter();
        COMMON.contains(&kind) || fittings.all(|fitting| fitting.module.kind != kind)
    }

    /// Tells whether the button for adding a module works.
    fn can_install(&self, money: i32) -> bool {
        let Some((subject, offer)) = self.subject().zip(self.offers.get(self.chosen)) else {
            return false;
        };

        subject.price <= money
            && self.is_allowed(offer.kind)
            && self.fittings.len() < MODULE_COUNT
            && (subject.kind != HANGAR || self.frame.has_catapult)
    }

    /// Returns the module that the upper screen is about.
    pub fn subject(&self) -> Option<Module> {
        match self.topic {
            Topic::Nothing => None,
            Topic::Offer => self.offers.get(self.chosen).copied(),
            Topic::Fitting(at) => self.fittings.get(at).map(|fitting| fitting.module),
        }
    }

    /// Lets the player move the plan to the side, and slows it down.
    fn push(&mut self, data: &GameData, input: Input) {
        const RIGHT: u8 = 8;
        const LEFT: u8 = 9;
        const PUSH: f32 = 32.0;
        const DRAG: f32 = 0.25;

        let mut touched = input
            .touch
            .map_or(0, |touch| hit(data, HIT_MAP, FRAME, touch));
        if input.held.any(Buttons::RIGHT) {
            touched = RIGHT;
        } else if input.held.any(Buttons::LEFT) {
            touched = LEFT;
        }

        let ends = [self.reach() as i32, 0];
        let can_push = !matches!(self.stage, ModuleStage::Closing) && self.inquiry.is_none();
        self.arrows = [(RIGHT, -PUSH), (LEFT, PUSH)].map(|(button, push)| {
            let end = ends[usize::from(button == LEFT)];
            if self.shift == end || self.held_at.is_some() {
                return Face::Off;
            }
            if touched != button || !can_push {
                return Face::Ready;
            }
            self.speed += push;
            Face::Pressed
        });
        self.speed -= DRAG * self.speed;
    }

    /// Returns how far the plan can move to the left, as a number below zero.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn reach(&self) -> f32 {
        const SCREEN_WIDTH: i32 = 256;

        -SCREEN * (self.frame.width - SCREEN_WIDTH) as f32 / SCREEN_WIDTH as f32
    }

    /// Moves the plan.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn slide(&mut self) {
        let shift = self.shift + self.speed as i32;
        let reach = self.reach();

        self.shift = if (shift as f32) < reach {
            reach as i32
        } else {
            shift.min(0)
        };
    }

    /// Lets the player use the buttons beside the plan.
    fn press(&mut self, data: &GameData, input: Input, sounds: &mut Sounds) -> Option<Choice> {
        const FINISH: u8 = 1;
        const BACK: u8 = 2;
        const REMOVE: u8 = 3;
        const CLEAR: u8 = 4;
        const ADD: u8 = 5;

        let mut touched = input.tap.map_or(0, |tap| hit(data, HIT_MAP, FRAME, tap));
        if self.held_at.is_none() && input.pressed.any(Buttons::L.with(Buttons::R)) {
            touched = ADD;
        }

        let (button, question) = match touched {
            FINISH => (PlanButton::Finish, Some(self.verdict())),
            BACK => (PlanButton::Back, Some(ModuleQuestion::Abandon)),
            REMOVE if !self.fittings.is_empty() => (PlanButton::Remove, None),
            CLEAR => (PlanButton::Clear, Some(ModuleQuestion::Clear)),
            ADD => {
                self.stage = ModuleStage::Opening;
                sounds.reply(Reply::Press);
                return None;
            }
            _ => return None,
        };

        self.pressed[button as usize] = Some(0);
        sounds.reply(Reply::Press);
        if let Some(question) = question {
            self.inquiry = Some(Inquiry::new(question, question.is_open()));
            return None;
        }
        let removed = self.selected;
        self.remove(removed);
        Some(Choice::Remove(removed))
    }

    /// Returns what there is to say when the player wants to finish.
    fn verdict(&self) -> ModuleQuestion {
        let has = |kind: i32| {
            let mut fittings = self.fittings.iter();
            fittings.any(|fitting| fitting.module.kind == kind)
        };

        let mut fittings = self.fittings.iter();
        if fittings.any(|fitting| fitting.hold != Hold::Fixed) {
            return ModuleQuestion::IsLoose;
        }
        if !has(BRIDGE) {
            return ModuleQuestion::NeedsBridge;
        }
        if !has(ENGINE) {
            return ModuleQuestion::NeedsEngine;
        }
        ModuleQuestion::Accept
    }

    /// Lets the player pick up a module on the plan, move it, and let go of it.
    fn arrange(&mut self, touch: Option<[i32; 2]>, sounds: &mut Sounds) -> Option<Choice> {
        let Some(last) = self.held_at else {
            let touch = touch?;
            let at = self.find_fitting(touch)?;
            self.lift(at);
            self.fittings[at].hold = Hold::Held;
            self.held_at = Some(touch);
            self.selected = at;
            self.topic = Topic::Fitting(at);
            return None;
        };

        self.held_at = touch;
        let fitting = self.fittings.get_mut(self.selected)?;
        if let Some(touch) = touch {
            for ((edge, now), last) in fitting.position.iter_mut().zip(touch).zip(last) {
                *edge += now - last;
            }
            return None;
        }

        let [x, y] = fitting.position;
        let x = if x < 0 {
            0
        } else {
            x.min(self.frame.width - MARGIN)
        };
        let place = [x, y.clamp(HIGHEST, LOWEST)];
        if self.fit(self.selected, place) {
            sounds.reply(Reply::Choose);
        }
        Some(Choice::Fit(self.selected, place))
    }

    /// Returns the module at a point of the screen. Those that are not in their place yet cover
    /// the others.
    fn find_fitting(&self, [x, y]: [i32; 2]) -> Option<usize> {
        let point = [x - self.pixels() as i32, y];
        let is_at = |fitting: &Fitting| {
            let [x, y] = [0, 1].map(|axis| point[axis] - fitting.position[axis]);
            let is_near = [x, y].iter().all(|at| (1..MODULE_SIZE).contains(at));
            is_near && fitting.module.cells()[(y / CELL * MODULE_CELLS + x / CELL) as usize]
        };

        [Hold::Loose, Hold::Fixed].into_iter().find_map(|hold| {
            let mut fittings = self.fittings.iter();
            fittings.rposition(|fitting| fitting.hold == hold && is_at(fitting))
        })
    }

    /// Returns how far the plan has moved on the screen.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    const fn pixels(&self) -> f32 {
        self.shift as f32 / PIXEL
    }

    /// Frees the cells of a module that is built in.
    fn lift(&mut self, at: usize) {
        let fitting = self.fittings[at];
        if fitting.hold == Hold::Fixed {
            self.mark(&fitting.module, fitting.position, false);
        }
    }

    /// Puts a module somewhere on the plan, and returns whether it can be there.
    pub(crate) fn fit(&mut self, at: usize, place: [i32; 2]) -> bool {
        if at >= self.fittings.len() {
            return false;
        }

        self.lift(at);
        let module = self.fittings[at].module;
        let fits = self.fits(&module, place);
        let near = place.map(|edge| edge + TOLERANCE);
        if fits {
            self.mark(&module, near, true);
        }
        self.fittings[at] = Fitting {
            module,
            position: if fits {
                near.map(|edge| edge - edge % CELL)
            } else {
                place
            },
            hold: if fits { Hold::Fixed } else { Hold::Loose },
        };
        fits
    }

    /// Tells whether a module can be built in at a place.
    fn fits(&self, module: &Module, place: [i32; 2]) -> bool {
        const FREE: u8 = 0;
        const FOR_BRIDGE: u8 = 2;
        const FOR_ENGINE: u8 = 3;
        const FOR_HANGAR: u8 = 4;

        let mut fits = true;
        let mut touches_exit = false;
        for cell in cells_at(module, place.map(|edge| edge + TOLERANCE)) {
            let cell = self.plan.get(cell).copied().unwrap_or_default();
            fits = match module.kind {
                BRIDGE => cell == FOR_BRIDGE,
                ENGINE => cell == FOR_ENGINE,
                _ => cell != FREE && cell & TAKEN == 0,
            };
            if !fits {
                break;
            }
            touches_exit |= cell == FOR_HANGAR;
        }

        fits && (module.kind != HANGAR || touches_exit)
    }

    /// Notes whether something stands on the cells of a module.
    fn mark(&mut self, module: &Module, place: [i32; 2], is_taken: bool) {
        for cell in cells_at(module, place) {
            if let Some(cell) = self.plan.get_mut(cell) {
                *cell = *cell & !TAKEN | if is_taken { TAKEN } else { 0 };
            }
        }
    }

    /// Takes a module out.
    pub(crate) fn remove(&mut self, at: usize) {
        if at >= self.fittings.len() {
            return;
        }

        self.lift(at);
        self.fittings.remove(at);
        self.selected = at.min(self.fittings.len().saturating_sub(1));
        self.topic = self.selected_topic();
    }

    /// Takes everything out.
    pub(crate) fn clear(&mut self) {
        self.fittings.clear();
        for cell in &mut self.plan {
            *cell &= !TAKEN;
        }
        self.topic = Topic::Nothing;
    }

    const fn selected_topic(&self) -> Topic {
        if self.fittings.is_empty() {
            Topic::Nothing
        } else {
            Topic::Fitting(self.selected)
        }
    }

    /// Adds a module by its number, without a place on the plan.
    pub(crate) fn install(&mut self, data: &GameData, world: &World, number: i32) {
        self.add(Module::read(data, world, number, self.frame.size));
    }

    fn add(&mut self, module: Module) {
        const STEP: i32 = 12;
        const COLUMNS: i32 = 200;
        const ROWS: i32 = 36;
        const LEFT: f32 = 8.0;
        const TOP: i32 = 30;

        let count = i32::try_from(self.fittings.len()).unwrap_or_default();
        let column = f32::from((count * STEP % COLUMNS) as i16);
        self.selected = self.fittings.len();
        self.fittings.push(Fitting {
            module,
            position: [
                (LEFT + (column - self.pixels())) as i32,
                count * STEP % ROWS + TOP,
            ],
            hold: Hold::Loose,
        });
    }

    /// Lets the player look through the list, and add something from it.
    ///
    /// The first input has everything, and the second only what buttons on the screen notice.
    fn browse(
        &mut self,
        data: &GameData,
        money: i32,
        [input, seen]: [Input; 2],
        sounds: &mut Sounds,
    ) -> Option<Choice> {
        const INSTALL: u8 = 1;
        const BY_SHAPE: u8 = 2;
        const BY_CATEGORY: u8 = 3;
        const CLOSE: u8 = 4;

        self.scroller.scroll(input);
        self.rows = self.visible_rows(money);
        self.choose_row(input.tap, sounds);

        let mut touched = seen.tap.map_or(0, |tap| hit(data, HIT_MAP, LIST, tap));
        if input.pressed.any(Buttons::L.with(Buttons::R)) {
            touched = CLOSE;
        }
        let is_ready = self.stage == ModuleStage::List;
        let mut choice = None;
        match touched {
            INSTALL if is_ready && self.can_install(money) => {
                let offer = self.offers[self.chosen];
                self.add(offer);
                self.stage = ModuleStage::Closing;
                sounds.reply(Reply::Choose);
                choice = u16::try_from(offer.number).ok().map(Choice::Install);
            }
            BY_SHAPE => self.toggle_menu(Trait::Shape, sounds),
            BY_CATEGORY => self.toggle_menu(Trait::Category, sounds),
            CLOSE if is_ready => {
                self.stage = ModuleStage::Closing;
                self.topic = self.selected_topic();
                sounds.reply(Reply::Press);
            }
            _ => {}
        }
        self.narrow(data, seen.tap, sounds);

        if self.stage != ModuleStage::Closing {
            self.topic = Topic::Offer;
        }
        choice
    }

    fn visible_rows(&self, money: i32) -> Vec<ModuleRow> {
        let count = self.offers.len().max(FEWEST_ROWS);
        let first = (self.scroller.position / ROW_HEIGHT) as usize;
        let visible = if self.scroller.is_fixed() {
            FEWEST_ROWS
        } else {
            FEWEST_ROWS + 1
        };

        (first..first + visible)
            .map(|row| row % count)
            .map(|row| {
                let module = self.offers.get(row).copied();
                ModuleRow {
                    module,
                    is_selected: row == self.chosen,
                    is_available: module.is_some_and(|module| {
                        module.price <= money
                            && self.is_allowed(module.kind)
                            && (module.kind != HANGAR || self.frame.has_catapult)
                    }),
                }
            })
            .collect()
    }

    fn choose_row(&mut self, tap: Option<[i32; 2]>, sounds: &mut Sounds) {
        const COLUMNS: std::ops::Range<i32> = 0xa1..0xf0;

        let row = tap
            .filter(|[x, y]| COLUMNS.contains(x) && (TOP + 1..BOTTOM).contains(y))
            .and_then(|[_, y]| {
                usize::try_from((self.scroller.position - TOP + y) / ROW_HEIGHT).ok()
            })
            .filter(|row| *row < self.offers.len() && *row != self.chosen);
        if let Some(row) = row {
            self.chosen = row;
            sounds.reply(Reply::Press);
        }
    }

    /// Opens the menu with what the modules in the list can have in common, or closes it.
    fn toggle_menu(&mut self, by: Trait, sounds: &mut Sounds) {
        sounds.reply(Reply::Press);
        if self.menu == Some(by) {
            self.menu = None;
            self.chosen = 0;
            return;
        }

        self.menu = Some(by);
        if self.selection.by != by {
            self.selection = Selection { by, value: None };
        }
        self.return_to_top();
    }

    fn return_to_top(&mut self) {
        self.scroller.reset();
        self.chosen = 0;
    }

    /// Lets the player choose which modules the list has, while a menu is open.
    fn narrow(&mut self, data: &GameData, tap: Option<[i32; 2]>, sounds: &mut Sounds) {
        let Some(by) = self.menu else {
            return;
        };
        let (layer, first, count) = match by {
            Trait::Shape => (SHAPE_MENU, 8, SHAPE_COUNT),
            Trait::Category => (CATEGORY_MENU, 20, CATEGORY_COUNT),
        };

        // The entry for all of them comes last.
        let touched = tap.and_then(|tap| hit(data, HIT_MAP, layer, tap).checked_sub(first));
        let Some(entry) = touched.map(usize::from).filter(|entry| *entry <= count) else {
            return;
        };
        let selection = Selection {
            by,
            value: (entry < count).then_some(entry),
        };
        if selection != self.selection {
            self.selection = selection;
            self.return_to_top();
            sounds.reply(Reply::Press);
        }
    }

    /// Lets a question appear or disappear, and returns what the player does with a yes.
    fn ask(&mut self, data: &GameData, input: Input, sounds: &mut Sounds) -> Option<Choice> {
        let inquiry = self.inquiry.as_mut()?;
        if inquiry.answer.is_some() {
            if inquiry.dismiss().is_some() {
                self.inquiry = None;
            }
            return None;
        }

        let says_yes = inquiry.ask(data, ANSWERS, input.touch, sounds)?;
        if !says_yes {
            return None;
        }
        match inquiry.question {
            ModuleQuestion::Accept => {
                self.accept();
                Some(Choice::Done)
            }
            ModuleQuestion::Clear => {
                self.clear();
                Some(Choice::Clear)
            }
            ModuleQuestion::Abandon => Some(Choice::Back),
            _ => None,
        }
    }

    /// Writes down what the changes cost. The player gets back most of the price of what the ship
    /// had before.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    pub(crate) fn charge(&self, world: &mut World) {
        const SHARE: f32 = 0.8;
        const PART: usize = Part::Modules as usize;

        let mut kept: Vec<_> = self.fittings.iter().map(|fitting| fitting.module).collect();
        let mut returned = 0;
        for (number, price) in &self.backup {
            match kept.iter().position(|module| module.number == *number) {
                Some(at) => {
                    kept.remove(at);
                }
                None => returned = (returned as f32 + SHARE * *price as f32) as i32,
            }
        }

        let bill = &mut world.dock.bill;
        bill.spent[PART] = kept.iter().map(|module| module.price).sum();
        bill.returned[PART] = returned;
    }

    /// Returns what the screens show from the next pass on.
    fn describe(&self, world: &World, script: &ScriptState, can_install: bool) -> ModuleLabels {
        let subject = self.subject();
        let was_blank = self.fresh.is_some_and(|labels| labels.was_blank);
        let mut categories = [false; CATEGORY_COUNT];
        for fitting in self.fixed() {
            if let Some(has_module) = categories.get_mut(fitting.module.category) {
                *has_module = true;
            }
        }

        let money = credits(script);
        let bill = &world.dock.bill;
        let spent: i32 = bill.spent.iter().sum();
        let returned: i32 = bill.returned.iter().sum();

        ModuleLabels {
            pressed: self.pressed,
            arrows: self.arrows,
            can_install,
            menu: self.menu,
            selection: self.selection,
            offer: self.offers.get(self.chosen).copied(),
            subject,
            amounts: subject.map_or([0; 2], |module| module.amounts(self.frame.size)),
            was_blank: was_blank || subject.is_none(),
            categories,
            sums: [money, spent, returned, limit(money - spent + returned)],
            crew: self.crew(),
        }
    }

    fn fixed(&self) -> impl Iterator<Item = &Fitting> {
        let fittings = self.fittings.iter();
        fittings.filter(|fitting| fitting.hold == Hold::Fixed)
    }

    /// Returns the crew that the ship needs, and that it has room for.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn crew(&self) -> [i32; 2] {
        const FEWEST: i32 = 100;
        const MOST: i32 = 32_000;

        let [mut needed, mut room] = self.frame.crew;
        for fitting in self.fixed() {
            let (_, amount) = fitting.module.effects[0];
            match fitting.module.kind {
                QUARTERS => room = (room as f32 + (self.frame.size * amount) as f32) as i32,
                MACHINERY => needed = (needed - amount).clamp(FEWEST, MOST),
                _ => {}
            }
        }

        [needed, room]
    }
}

impl ModuleQuestion {
    /// Tells whether the player can say no.
    const fn is_open(self) -> bool {
        matches!(self, Self::Accept | Self::Clear | Self::Abandon)
    }
}

/// Returns how much money the player would have after paying for all changes to the ship.
fn left(world: &World, script: &ScriptState) -> i32 {
    credits(script) - world.dock.bill.total()
}

/// Goes through as many numbers in the record of a ship as it can have modules.
fn numbers(ship: &[u8], start: usize) -> impl Iterator<Item = i32> {
    let numbers = ship[start..].as_chunks().0.iter().take(MODULE_COUNT);
    numbers.map(|number| i32::from_le_bytes(*number))
}

/// Reads what the cells of a hull are for.
fn read_plan(data: &GameData, ship: i32) -> Vec<u8> {
    let plan = data.file(&format!("/data/Cg/hit/D{ship:03}_000.hit"));
    plan.map(<[u8]>::to_vec).unwrap_or_default()
}

/// Returns where the outside starts in the first row of a plan.
fn plan_width(plan: &[u8]) -> i32 {
    const OUTSIDE: u8 = 255;
    const MOST: i32 = 511;

    let mut row = plan.iter().take(PLAN_COLUMNS);
    let column = row.position(|cell| *cell == OUTSIDE);
    column
        .and_then(|column| i32::try_from(column).ok())
        .map_or(MOST, |column| column * CELL)
}

/// Goes through the cells of a plan that a module takes up at a place, in the order of its own.
fn cells_at(module: &Module, [x, y]: [i32; 2]) -> impl Iterator<Item = usize> + use<> {
    let [left, top] = [x, y].map(|edge| usize::try_from(edge / CELL).unwrap_or_default());

    let cells = module.cells().into_iter().enumerate();
    cells
        .filter(|(_, is_part)| *is_part)
        .map(move |(at, _)| (top + at / 3) * PLAN_COLUMNS + left + at % 3)
}
