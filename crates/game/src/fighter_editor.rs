use std::sync::Arc;

use perihelion_script::{ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{
    Button, Buttons, Choice, Face, GameData, Input, Inquiry, Part, World,
    button::hit,
    drawer::{Drawer, DrawerStage},
    inquiry::Answers,
    purse::{credits, left, limit},
    sounds::{Reply, Sounds},
    turntable::Turntable,
    world::{SHIP_FIGHTER_COUNT, SHIP_FIGHTERS, set_ship_number, ship_number},
};

/// The file that says where the buttons are, and its parts.
const HIT_MAP: &str = "K000";
const FRAME: usize = 0;
const LIST: usize = 1;
const SIZE_MENU: usize = 2;
const CLASS_MENU: usize = 3;
const ANSWERS: Answers = Answers {
    file: HIT_MAP,
    layer: 4,
    yes: 1,
};

/// Where the list starts on the screen.
const LIST_LEFT: i32 = 0x98;
/// How many places for fighters a ship has at most.
pub const HANGAR_LIMIT: i32 = 60;
/// How long a look stays, unless it is that of a pressed button.
const STEADY: u32 = 2;

/// A type of fighters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub struct Fighter {
    /// Its row in the table of fighters.
    pub number: i32,
    /// Whether the player has had one before.
    pub is_known: bool,
    /// Whether the player can buy more of them.
    pub has_blueprint: bool,
    pub price: i32,
    pub class: i32,
    /// Its two weapons, as rows of their own list of names.
    pub weapons: [i32; 2],
    pub traits: FighterTraits,
}

/// What a fighter can do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub struct FighterTraits {
    pub speed: i32,
    pub durability: i32,
    pub anti_ship: i32,
    pub anti_air: i32,
    /// How long it can stay out.
    pub endurance: i32,
    /// How many places it takes up.
    pub size: i32,
}

const PRICE: usize = 199;

impl Fighter {
    fn read(data: &GameData, world: &World, number: i32) -> Self {
        const IS_KNOWN: usize = 197;
        const BLUEPRINT: usize = 198;
        const OWNED: i32 = 2;
        const CLASS: usize = 203;
        const WEAPONS: [usize; 2] = [410, 205];
        const SPEED: usize = 201;
        const DURABILITY: usize = 200;
        const ANTI_SHIP: usize = 411;
        const ANTI_AIR: usize = 202;
        const ENDURANCE: usize = 412;
        const SIZE: usize = 413;

        let cell = |column: usize| world.cell(data, Table::Cv, number, column);

        Self {
            number,
            is_known: cell(IS_KNOWN) != 0,
            has_blueprint: cell(BLUEPRINT) == OWNED,
            price: cell(PRICE),
            class: cell(CLASS),
            weapons: WEAPONS.map(cell),
            traits: FighterTraits {
                speed: cell(SPEED),
                durability: cell(DURABILITY),
                anti_ship: cell(ANTI_SHIP),
                anti_air: cell(ANTI_AIR),
                endurance: cell(ENDURANCE),
                size: cell(SIZE),
            },
        }
    }
}

/// What the scene asks the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FighterQuestion {
    /// Whether to accept the changes.
    Accept,
    /// Whether to leave the ship without fighters.
    Clear,
    /// Whether to leave everything as it was.
    Abandon,
}

/// Which fighters the list has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FighterFilter {
    /// All that the player can get.
    Everything,
    /// Those that take up one place more than this.
    Size(i32),
    /// Those of a class.
    Class(i32),
}

/// The menus with what the list can be narrowed down to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FighterMenu {
    /// None of them was ever open.
    Untouched,
    /// None of them is open any more.
    Closed,
    /// The one with sizes is open.
    Sizes,
    /// The one with classes is open.
    Classes,
}

/// A row of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterRow {
    /// What is in it, unless it is empty.
    pub fighter: Option<Fighter>,
    /// Whether the player has chosen it.
    pub is_selected: bool,
    /// Whether the ship has room for one of them, and the player can pay for it.
    pub is_available: bool,
}

/// What the screens show from the pass after on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterLabels {
    /// Passes since the buttons for being done, for taking all fighters away, and for going back
    /// were pressed, if they ever were.
    pub pressed: [Option<u32>; 3],
    /// How the button for one fighter more looks.
    pub more: Button,
    /// How the button for one fighter less looks.
    pub less: Button,
    /// How the button for taking fighters from the list looks.
    pub equip: Button,
    /// Whether the list ever opened.
    pub has_list: bool,
    /// Which menu is open.
    pub menu: FighterMenu,
    /// What the list has.
    pub filter: FighterFilter,
    /// The fighters on the ship.
    pub fighters: Option<Fighter>,
    /// How many there are.
    pub count: i32,
    /// How many places for fighters the ship has.
    pub room: i32,
    /// The fighters that the upper screen is about.
    pub subject: Option<Fighter>,
    /// The player's money, what they spend, what they get back, and what is left.
    pub sums: [i32; 4],
}

/// The screen on which the player changes the fighters of a ship (CVEDIT).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FighterEditor {
    /// The fighters on the ship.
    pub fighters: Option<Fighter>,
    /// How many there are.
    pub count: i32,
    /// How many places for fighters the ship has.
    pub room: i32,
    /// What the player can get.
    pub offers: Vec<Fighter>,
    /// Which of these the list has, as of the next pass.
    pub filter: FighterFilter,
    /// Which it has for now.
    listed: FighterFilter,
    /// Which menu is open.
    pub menu: FighterMenu,
    /// The rows that are in view.
    pub rows: Vec<FighterRow>,
    /// The list of fighters.
    pub drawer: Drawer,
    /// A question to the player.
    pub inquiry: Option<Inquiry<FighterQuestion>>,
    /// Whether a row of the list still counts as chosen.
    pub has_offer: bool,
    /// The two that the chart compares: the fighters on the ship, and what the upper screen is about.
    pub compared: [Option<FighterTraits>; 2],
    pressed: [Option<u32>; 3],
    more: Button,
    less: Button,
    equip: Button,
    /// The model that the upper screen shows if there is something to show.
    pub model: Turntable,
    /// What the screens show, if they have anything to show yet.
    pub labels: Option<FighterLabels>,
    /// The same as of this pass.
    fresh: Option<FighterLabels>,
    /// Passes so far.
    pub passes: u32,
    backup: Backup,
    is_accepted: bool,
}

/// The fighters that a ship had at first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Backup {
    number: i32,
    count: i32,
    price: i32,
}

impl FighterEditor {
    /// Opens the scene.
    pub(crate) fn open(data: &GameData, world: &World, script: &ScriptState) -> Self {
        const FIRST_MODEL: i32 = 0;
        /// Shows whatever a button can do at once.
        const UNUSED_BUTTON: Button = Button {
            face: Face::Ready,
            age: STEADY,
        };

        let record = world.dock.record;
        let ship = &world.ships[record];
        let old = &world.dock.backup[record];
        let number = ship_number(old, SHIP_FIGHTERS);

        let mut editor = Self {
            fighters: None,
            count: ship_number(ship, SHIP_FIGHTER_COUNT),
            room: world.hangars(data, ship),
            offers: Vec::new(),
            filter: FighterFilter::Everything,
            listed: FighterFilter::Everything,
            menu: FighterMenu::Untouched,
            rows: Vec::new(),
            drawer: Drawer::new(LIST_LEFT, false),
            inquiry: None,
            has_offer: false,
            compared: [None; 2],
            pressed: [None; 3],
            more: UNUSED_BUTTON,
            less: UNUSED_BUTTON,
            equip: UNUSED_BUTTON,
            model: Turntable::new(FIRST_MODEL),
            labels: None,
            fresh: None,
            passes: 0,
            backup: Backup {
                number,
                count: ship_number(old, SHIP_FIGHTER_COUNT),
                price: world.cell(data, Table::Cv, number, PRICE),
            },
            is_accepted: false,
        };
        editor.list_offers(data, world, script);

        let kind = ship_number(ship, SHIP_FIGHTERS);
        if kind == 0 {
            return editor;
        }

        // The original only looks among the offers, and loses fighters without a blueprint.
        editor.fighters = Some(Fighter::read(data, world, kind));
        editor.has_offer = true;
        let row = editor.offers.iter().position(|offer| offer.number == kind);
        editor.drawer.chosen = row.unwrap_or_default();
        editor
    }

    /// Changes the ship if the player has accepted this, and takes back the bill otherwise.
    pub(crate) fn close(&self, world: &mut World) {
        const PART: usize = Part::Fighters as usize;

        let [number, count] = if self.is_accepted {
            [self.number().unwrap_or_default(), self.count]
        } else {
            [self.backup.number, self.backup.count]
        };
        let record = world.dock.record;
        let ship = &mut Arc::make_mut(&mut world.ships)[record];
        set_ship_number(ship, SHIP_FIGHTERS, number);
        set_ship_number(ship, SHIP_FIGHTER_COUNT, count);

        if self.is_accepted {
            self.charge(world);
        } else {
            world.dock.bill.spent[PART] = 0;
            world.dock.bill.returned[PART] = 0;
        }
    }

    /// Notes that the player accepts the changes.
    pub(crate) const fn accept(&mut self) {
        self.is_accepted = true;
    }

    /// Tells whether nothing changes until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        let is_asked = self.inquiry.is_none_or(|inquiry| inquiry.is_still());
        self.drawer.is_still() && is_asked
    }

    /// Lists what the player can do.
    pub(crate) fn choices(
        &self,
        data: &GameData,
        world: &World,
        script: &ScriptState,
    ) -> Vec<Choice> {
        let money = left(world, script);
        let offers = find_fighters(data, world, script, FighterFilter::Everything);
        let mut choices: Vec<Choice> = offers
            .iter()
            .filter(|offer| self.can_board(offer, money) && Some(offer.number) != self.number())
            .filter_map(|offer| Some(Choice::Board(u16::try_from(offer.number).ok()?)))
            .collect();

        if self.can_add(money) {
            choices.push(Choice::Muster(self.count + 1));
        }
        if self.count > 1 {
            choices.push(Choice::Muster(self.count - 1));
        }
        choices.extend([Choice::Clear, Choice::Done, Choice::Back]);
        choices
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
        for button in [&mut self.more, &mut self.less, &mut self.equip] {
            button.wait();
        }
        if self.listed != self.filter {
            self.listed = self.filter;
            self.list_offers(data, world, script);
        }

        let money = left(world, script);
        let seen = Input {
            tap: input.tap.filter(|_| is_open),
            touch: input.touch.filter(|_| is_open),
            ..input
        };
        let choice = if self.inquiry.is_some() {
            self.ask(data, seen, &mut world.sounds)
        } else {
            match self.drawer.fade() {
                DrawerStage::Closed => self.press(data, seen, money, &mut world.sounds),
                DrawerStage::Opening | DrawerStage::Open => {
                    self.browse(data, [input, seen], money, &mut world.sounds)
                }
                DrawerStage::Closing => None,
            }
        };

        self.compare(matches!(choice, Some(Choice::Board(_))));
        let subject = self.subject().map(|fighter| fighter.number);
        self.model.turn(subject, lower);
        self.charge(world);
        self.fresh = Some(self.describe(world, script));
        choice
    }

    /// Lists the fighters that the player can get.
    fn list_offers(&mut self, data: &GameData, world: &World, script: &ScriptState) {
        self.offers = find_fighters(data, world, script, self.filter);
        self.drawer.stretch(self.offers.len());
    }

    fn number(&self) -> Option<i32> {
        self.fighters.map(|fighter| fighter.number)
    }

    /// Returns the fighters that the upper screen is about.
    pub fn subject(&self) -> Option<Fighter> {
        if self.drawer.stage == DrawerStage::Open {
            self.offers.get(self.drawer.chosen).copied()
        } else {
            self.fighters
        }
    }

    /// Tells whether the player can have one fighter more.
    ///
    /// Without a blueprint, they can only take back those that the ship had at first.
    fn can_add(&self, money: i32) -> bool {
        self.fighters.is_some_and(|fighter| {
            // The original sells up to 60 places, even if the ship has no room for them.
            (fighter.has_blueprint || self.count < self.backup.count)
                && (self.count + 1) * fighter.traits.size <= self.room
                && fighter.price <= money
        })
    }

    /// Tells whether the player can replace the fighters on the ship by one of a type.
    const fn can_board(&self, offer: &Fighter, money: i32) -> bool {
        offer.traits.size <= self.room && offer.price <= money
    }

    /// Lets the player use the buttons beside the list.
    fn press(
        &mut self,
        data: &GameData,
        input: Input,
        money: i32,
        sounds: &mut Sounds,
    ) -> Option<Choice> {
        const FINISH: u8 = 1;
        const BACK: u8 = 2;
        const CLEAR: u8 = 3;
        const OPEN: u8 = 4;
        const MORE: u8 = 5;
        const LESS: u8 = 6;

        let touched = if input.pressed.any(Buttons::L.with(Buttons::R)) {
            OPEN
        } else {
            input.tap.map_or(0, |tap| hit(data, HIT_MAP, FRAME, tap))
        };

        let mut choice = None;
        match touched {
            FINISH | BACK | CLEAR => {
                let question = match touched {
                    FINISH => FighterQuestion::Accept,
                    CLEAR => FighterQuestion::Clear,
                    _ => FighterQuestion::Abandon,
                };
                self.pressed[question as usize] = Some(0);
                self.inquiry = Some(Inquiry::new(question, true));
                sounds.reply(Reply::Press);
            }
            OPEN => {
                self.drawer.stage = DrawerStage::Opening;
                sounds.reply(Reply::Press);
            }
            MORE if self.can_add(money) => {
                self.count += 1;
                self.more.press();
                choice = Some(Choice::Muster(self.count));
                sounds.reply(Reply::Press);
            }
            LESS if self.count > 1 => {
                self.count -= 1;
                self.less.press();
                choice = Some(Choice::Muster(self.count));
                sounds.reply(Reply::Press);
            }
            _ => {}
        }

        self.more.turn(ready_if(self.can_add(money)), STEADY);
        self.less.turn(ready_if(self.count > 1), STEADY);
        choice
    }

    /// Lets the player use the list. The first input has everything, and the second only what
    /// buttons on the screen notice.
    fn browse(
        &mut self,
        data: &GameData,
        [input, seen]: [Input; 2],
        money: i32,
        sounds: &mut Sounds,
    ) -> Option<Choice> {
        const EQUIP: u8 = 1;
        const BY_SIZE: u8 = 2;
        const BY_CLASS: u8 = 3;
        const CLOSE: u8 = 4;

        self.drawer.scroller.scroll(input);
        self.rows = self.visible_rows(money);
        if self.drawer.choose(input, self.offers.len()) {
            sounds.reply(Reply::Press);
        }
        self.has_offer = true;

        let offer = self.offers.get(self.drawer.chosen).copied();
        let offer = offer.filter(|offer| self.can_board(offer, money));
        let is_ready = self.drawer.stage == DrawerStage::Open;
        let touched = if input.pressed.any(Buttons::L.with(Buttons::R)) {
            CLOSE
        } else {
            seen.tap.map_or(0, |tap| hit(data, HIT_MAP, LIST, tap))
        };

        let mut choice = None;
        match touched {
            EQUIP if is_ready => {
                if let Some(offer) = offer {
                    self.board(offer);
                    self.equip.press();
                    self.drawer.stage = DrawerStage::Closing;
                    sounds.reply(Reply::Choose);
                    choice = u16::try_from(offer.number).ok().map(Choice::Board);
                }
            }
            BY_SIZE | BY_CLASS => {
                self.toggle(if touched == BY_SIZE {
                    FighterMenu::Sizes
                } else {
                    FighterMenu::Classes
                });
                sounds.reply(Reply::Press);
            }
            CLOSE if is_ready => {
                self.drawer.stage = DrawerStage::Closing;
                self.has_offer = false;
                sounds.reply(Reply::Press);
            }
            _ => {}
        }

        let can_equip = self.has_offer && offer.is_some();
        self.equip.turn(ready_if(can_equip), STEADY);
        self.narrow(data, seen.tap, sounds);
        choice
    }

    fn visible_rows(&self, money: i32) -> Vec<FighterRow> {
        self.drawer
            .visible(self.offers.len())
            .map(|row| {
                let fighter = self.offers.get(row).copied();
                FighterRow {
                    fighter,
                    is_selected: row == self.drawer.chosen,
                    is_available: fighter.is_some_and(|fighter| self.can_board(&fighter, money)),
                }
            })
            .collect()
    }

    /// Opens one of the menus, or closes it. What the other menu has chosen does not count any more.
    fn toggle(&mut self, menu: FighterMenu) {
        if self.menu == menu {
            self.menu = FighterMenu::Closed;
            return;
        }

        self.menu = menu;
        self.filter = match (menu, self.filter) {
            (FighterMenu::Sizes, FighterFilter::Size(_))
            | (FighterMenu::Classes, FighterFilter::Class(_)) => self.filter,
            _ => FighterFilter::Everything,
        };
        self.drawer.scroller.reset();
    }

    /// Lets the player choose which fighters the list has, while a menu is open.
    fn narrow(&mut self, data: &GameData, tap: Option<[i32; 2]>, sounds: &mut Sounds) {
        const FIRST: u8 = 1;
        const SIZES: i32 = 3;
        const CLASSES: i32 = 2;

        let layer = match self.menu {
            FighterMenu::Sizes => SIZE_MENU,
            FighterMenu::Classes => CLASS_MENU,
            FighterMenu::Untouched | FighterMenu::Closed => return,
        };

        // The entry for all of them comes last.
        let touched = tap.and_then(|tap| hit(data, HIT_MAP, layer, tap).checked_sub(FIRST));
        let Some(entry) = touched.map(i32::from) else {
            return;
        };
        let filter = match self.menu {
            FighterMenu::Sizes if entry < SIZES => FighterFilter::Size(entry),
            FighterMenu::Classes if entry < CLASSES => FighterFilter::Class(entry),
            _ => FighterFilter::Everything,
        };
        if filter != self.filter {
            self.filter = filter;
            self.drawer.rewind();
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
            FighterQuestion::Accept => {
                self.accept();
                Some(Choice::Done)
            }
            FighterQuestion::Clear => {
                self.clear();
                Some(Choice::Clear)
            }
            FighterQuestion::Abandon => Some(Choice::Back),
        }
    }

    /// Replaces the fighters on the ship by one of a type.
    const fn board(&mut self, fighter: Fighter) {
        self.fighters = Some(fighter);
        self.count = 1;
    }

    /// Does the same by the number of the type.
    pub(crate) fn board_type(&mut self, data: &GameData, world: &World, number: i32) {
        self.board(Fighter::read(data, world, number));
    }

    /// Changes how many fighters there are.
    pub(crate) const fn muster(&mut self, count: i32) {
        self.count = count;
    }

    /// Takes all fighters from the ship.
    pub(crate) const fn clear(&mut self) {
        self.fighters = None;
        self.count = 0;
        self.has_offer = false;
    }

    /// Finds what the chart compares.
    ///
    /// The original forgets the values of the fighters on the ship for a pass when they change.
    fn compare(&mut self, has_changed: bool) {
        let own = self.fighters.filter(|_| !has_changed);
        let subject = self.subject().filter(|_| self.has_offer);
        self.compared = [own, subject].map(|fighter| fighter.map(|fighter| fighter.traits));
    }

    /// Writes down what the changes cost. The player gets back most of the price of fighters that
    /// the ship had before.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    pub(crate) fn charge(&self, world: &mut World) {
        const SHARE: f32 = 0.8;
        const PART: usize = Part::Fighters as usize;

        let refund = |price: i32| (SHARE * price as f32) as i32;
        let price = self.fighters.map_or(0, |fighter| fighter.price);
        let old = self.backup;
        let [spent, returned] = if self.number() == Some(old.number) {
            match self.count - old.count {
                more @ 0.. => [price * more, 0],
                less => [0, refund(price * -less)],
            }
        } else if old.number == 0 {
            [price * self.count, 0]
        } else {
            [price * self.count, refund(old.price * old.count)]
        };

        let bill = &mut world.dock.bill;
        bill.spent[PART] = spent;
        bill.returned[PART] = returned;
    }

    /// Returns what the screens show from the next pass on.
    fn describe(&self, world: &World, script: &ScriptState) -> FighterLabels {
        let money = credits(script);
        let bill = &world.dock.bill;
        let spent: i32 = bill.spent.iter().sum();
        let returned: i32 = bill.returned.iter().sum();

        FighterLabels {
            pressed: self.pressed,
            more: self.more,
            less: self.less,
            equip: self.equip,
            has_list: !self.rows.is_empty(),
            menu: self.menu,
            filter: self.filter,
            fighters: self.fighters,
            count: self.count,
            room: self.room,
            subject: self.subject(),
            sums: [money, spent, returned, limit(money - spent + returned)],
        }
    }
}

const fn ready_if(is_ready: bool) -> Face {
    if is_ready { Face::Ready } else { Face::Off }
}

/// Goes through the fighters that the player has blueprints of.
///
/// If the list is narrowed down, it only has those that cost no more than the player's money.
fn find_fighters(
    data: &GameData,
    world: &World,
    script: &ScriptState,
    filter: FighterFilter,
) -> Vec<Fighter> {
    let money = credits(script);
    let rows = i32::try_from(world.table(Table::Cv).rows()).unwrap_or(i32::MAX);
    (0..rows)
        .map(|row| Fighter::read(data, world, row))
        .filter(|fighter| fighter.has_blueprint)
        .filter(|fighter| match filter {
            FighterFilter::Everything => true,
            FighterFilter::Size(size) => fighter.traits.size == size + 1 && fighter.price <= money,
            FighterFilter::Class(class) => fighter.class == class && fighter.price <= money,
        })
        .collect()
}
