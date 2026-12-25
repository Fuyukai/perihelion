use std::sync::Arc;

use perihelion_script::{ScriptState, Table};

use crate::{
    Button, Buttons, Choice, Face, GameData, Input, Inquiry, Part, World,
    button::hit,
    drawer::{Drawer, DrawerStage},
    inquiry::Answers,
    purse::{credits, limit},
    sounds::{Reply, Sounds},
    world::{SHIP_TYPE, SHIP_WEAPONS, WEAPON_COUNT, set_ship_number, ship_number},
};

/// The file that says where the buttons are, and its parts.
const HIT_MAP: &str = "L000";
const FRAME: usize = 0;
const LIST: usize = 1;
const CLASS_MENU: usize = 2;
const ANSWERS: Answers = Answers {
    file: HIT_MAP,
    layer: 3,
    yes: 1,
};

/// How many classes of weapons there are.
pub const WEAPON_CLASS_COUNT: usize = 5;

/// The size of a slot whose weapon cannot be taken out.
const FIXED_SLOT: i32 = 1;
/// Stands for a slot without a weapon.
const EMPTY: i32 = -1;

/// A weapon for a ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names say everything")]
pub struct Armament {
    /// Its row in the table of weapons.
    pub number: i32,
    pub name: i32,
    pub level: i32,
    /// Whether the player has had one before.
    pub is_known: bool,
    pub price: i32,
    pub class: usize,
    /// The smallest slot that it fits is larger by one.
    pub size: i32,
    pub traits: WeaponTraits,
}

/// What a weapon can do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WeaponTraits {
    /// How much a shot destroys.
    pub power: i32,
    /// How many shots it fires at once.
    pub shots: i32,
    /// How well it hits.
    pub accuracy: i32,
    /// How far away something has to be at least, so that it can hit it.
    pub min_range: i32,
    /// How far it reaches.
    pub max_range: i32,
}

impl Armament {
    fn read(data: &GameData, world: &World, number: i32) -> Self {
        const NAME: usize = 204;
        const LEVEL: usize = 405;
        const IS_KNOWN: usize = 192;
        const POWER: usize = 195;
        const SHOTS: usize = 756;
        const ACCURACY: usize = 193;
        const MIN_RANGE: usize = 1752;
        const MAX_RANGE: usize = 194;

        let cell = |column: usize| world.cell(data, Table::Weapon, number, column);

        Self {
            number,
            name: cell(NAME),
            level: cell(LEVEL),
            is_known: cell(IS_KNOWN) != 0,
            price: price(data, world, number),
            class: class(data, world, number),
            size: cell(SIZE),
            traits: WeaponTraits {
                power: cell(POWER),
                shots: cell(SHOTS),
                accuracy: cell(ACCURACY),
                min_range: cell(MIN_RANGE),
                max_range: cell(MAX_RANGE),
            },
        }
    }
}

/// The variable with the column of the size.
const SIZE: usize = 404;

fn price(data: &GameData, world: &World, number: i32) -> i32 {
    const COST: usize = 403;

    world.cell(data, Table::Weapon, number, COST)
}

fn class(data: &GameData, world: &World, number: i32) -> usize {
    const KIND: usize = 408;

    match world.cell(data, Table::Weapon, number, KIND) {
        kind if kind & 0x40 != 0 => 4,
        kind if kind & 0x10 != 0 => 3,
        kind => (kind & 0xf) as usize,
    }
}

/// A place on the ship for a weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponSlot {
    /// How large it is. The ship does not have it if this is 0, and cannot be without its weapon if
    /// this is 1.
    pub size: i32,
    /// What is in it.
    pub weapon: Option<Armament>,
}

/// What the scene asks the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponQuestion {
    /// Whether to accept the changes.
    Accept,
    /// Whether to leave everything as it was.
    Abandon,
}

/// What the upper screen is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Topic {
    Nothing,
    /// A row of the list.
    Offer(usize),
    /// The chosen slot.
    Slot,
}

/// A row of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponRow {
    /// What is in it, unless it is empty.
    pub weapon: Option<Armament>,
    /// Whether the player has chosen it.
    pub is_selected: bool,
    /// Whether the player can pay for it.
    pub is_affordable: bool,
}

/// How long a look stays, unless it is that of a pressed button.
const STEADY: u32 = 2;
/// A button that can look like something else at once.
const UNUSED_BUTTON: Button = Button {
    face: Face::Ready,
    age: STEADY,
};

/// The button for emptying a slot. The one beside the slots and the one beside the list are the
/// same, so while one of them is in use, the other stays as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClearButton {
    button: Button,
    is_in_list: bool,
    /// How it looks beside the slots, and beside the list.
    looks: [Button; 2],
}

impl ClearButton {
    const fn new() -> Self {
        Self {
            button: UNUSED_BUTTON,
            is_in_list: false,
            looks: [UNUSED_BUTTON; 2],
        }
    }

    /// Goes on by a pass in which the player can press it, or in which they cannot.
    fn update(&mut self, use_by_list: Option<bool>, is_pressed: bool, can_clear: bool) {
        let face = if can_clear { Face::Ready } else { Face::Off };
        self.button.wait();
        match use_by_list {
            // The list takes the button out of use at the start of each pass.
            Some(true) => self.button = Button { face, age: 0 },
            Some(false) => self.button.turn(face, STEADY),
            None => {}
        }
        if is_pressed {
            self.button.press();
        }

        self.is_in_list = use_by_list.unwrap_or(self.is_in_list);
        self.looks[usize::from(self.is_in_list)] = self.button;
    }
}

/// What the screens show from the pass after on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponLabels {
    /// Passes since the buttons for being done and for going back were pressed, if they ever were.
    pub pressed: [Option<u32>; 2],
    /// How the button for emptying the slot looks beside the slots, and beside the list.
    pub clear: [Button; 2],
    /// How the button for taking a weapon from the list looks.
    pub equip: Button,
    /// Whether the list ever opened.
    pub has_list: bool,
    /// Whether the menu with the classes is open, if it ever was.
    pub has_menu: Option<bool>,
    /// The class of the weapons in the list, unless it has all of them.
    pub class: Option<usize>,
    /// The slots of the ship.
    pub slots: [WeaponSlot; WEAPON_COUNT],
    /// The chosen one.
    pub slot: usize,
    /// The weapon that the upper screen is about.
    pub subject: Option<Armament>,
    /// The last weapon that it was about, whose name leaves traces.
    pub last: Option<i32>,
    /// The player's money, what they spend, what they get back, and what is left.
    pub sums: [i32; 4],
}

/// The model of a weapon that turns on the upper screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponModel {
    /// The weapon.
    pub number: i32,
    /// How far it has turned.
    pub angle: u16,
}

/// The screen on which the player changes the weapons of a ship (WEPEDIT).
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponEditor {
    /// The slots of the ship.
    pub slots: [WeaponSlot; WEAPON_COUNT],
    /// The chosen one.
    pub slot: usize,
    /// The weapons in the list.
    pub offers: Vec<Armament>,
    /// The class of weapons that the list has, or nothing if it has all, as of the next pass.
    pub class: Option<usize>,
    /// The size of the slot and the class that it is for now.
    listed: (i32, Option<usize>),
    /// Whether the menu with the classes is open, if it ever was.
    has_menu: Option<bool>,
    /// The rows that are in view.
    pub rows: Vec<WeaponRow>,
    /// The list of weapons.
    pub drawer: Drawer,
    /// A question to the player.
    pub inquiry: Option<Inquiry<WeaponQuestion>>,
    topic: Topic,
    pressed: [Option<u32>; 2],
    clear: ClearButton,
    equip: Button,
    /// The model that the upper screen shows if there is a weapon to show.
    pub model: WeaponModel,
    /// The weapon whose model comes next.
    next_model: Option<i32>,
    /// The last weapon that the upper screen was about.
    last_subject: Option<i32>,
    /// What the screens show, if they have anything to show yet.
    pub labels: Option<WeaponLabels>,
    /// The same as of this pass.
    fresh: Option<WeaponLabels>,
    /// Passes so far.
    pub passes: u32,
    /// Numbers of the weapons that the ship had at first, with their prices.
    backup: [(i32, i32); WEAPON_COUNT],
    is_accepted: bool,
}

impl WeaponEditor {
    /// Opens the scene.
    pub(crate) fn open(data: &GameData, world: &World) -> Self {
        const SIZES: [usize; WEAPON_COUNT] = [424, 423, 422, 421, 420];
        const FIRST_MODEL: i32 = 1;

        let record = world.dock.record;
        let ship = &world.ships[record];
        let kind = ship_number(ship, SHIP_TYPE);
        let slots = std::array::from_fn(|at| {
            let number = ship_number(ship, SHIP_WEAPONS + at * 4);
            WeaponSlot {
                size: world.cell(data, Table::Ship, kind, SIZES[at]),
                weapon: (number != 0 && number != EMPTY)
                    .then(|| Armament::read(data, world, number)),
            }
        });
        let slot = slots.iter().position(|slot| slot.size > FIXED_SLOT);
        let slot = slot.unwrap_or_default();
        let backup = std::array::from_fn(|at| {
            let number = ship_number(&world.dock.backup[record], SHIP_WEAPONS + at * 4);
            (number, price(data, world, number))
        });

        let mut editor = Self {
            slots,
            slot,
            offers: Vec::new(),
            class: None,
            listed: (slots[slot].size, None),
            has_menu: None,
            rows: Vec::new(),
            drawer: Drawer::new(false),
            inquiry: None,
            topic: Topic::Slot,
            pressed: [None; 2],
            clear: ClearButton::new(),
            equip: UNUSED_BUTTON,
            model: WeaponModel {
                number: FIRST_MODEL,
                angle: 0,
            },
            next_model: None,
            last_subject: None,
            labels: None,
            fresh: None,
            passes: 0,
            backup,
            is_accepted: false,
        };
        editor.list_offers(data, world);
        editor
    }

    /// Changes the ship if the player has accepted this, and takes back the bill otherwise.
    pub(crate) fn close(&self, world: &mut World) {
        const PART: usize = Part::Weapons as usize;

        let record = world.dock.record;
        let ship = &mut Arc::make_mut(&mut world.ships)[record];
        for (at, slot) in self.slots.iter().enumerate() {
            let number = if self.is_accepted {
                slot.number()
            } else {
                self.backup[at].0
            };
            set_ship_number(ship, SHIP_WEAPONS + at * 4, number);
        }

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
        let mut choices = Vec::new();

        for (at, slot) in self.slots.iter().enumerate() {
            let budget = money + self.refund(at);
            let weapons = find_weapons(data, world, slot.size, None);
            let weapons = weapons.iter().filter(|weapon| {
                weapon.number != slot.number() && slot.can_take(weapon.price, budget)
            });
            choices.extend(
                weapons.filter_map(|weapon| {
                    Some(Choice::Equip(at, u16::try_from(weapon.number).ok()?))
                }),
            );
            if slot.can_clear() {
                choices.push(Choice::Unequip(at));
            }
        }

        choices.extend([Choice::Done, Choice::Back]);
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
        const PART: usize = Part::Weapons as usize;

        self.labels = self.fresh;
        self.passes += 1;
        for age in self.pressed.iter_mut().flatten() {
            *age += 1;
        }
        self.equip.wait();
        if self.listed != (self.slots[self.slot].size, self.class) {
            self.list_offers(data, world);
        }

        world.dock.bill.spent[PART] = self
            .changed()
            .filter(|slot| slot.size > FIXED_SLOT)
            .map(WeaponSlot::price)
            .sum();
        let budget = left(world, script);
        let refund = self.refund(self.slot);
        let seen = Input {
            tap: input.tap.filter(|_| is_open),
            touch: input.touch.filter(|_| is_open),
            ..input
        };

        let choice = if self.inquiry.is_some() {
            self.clear.update(None, false, false);
            self.ask(data, seen, &mut world.sounds)
        } else {
            self.choose_slot(data, seen, &mut world.sounds);
            match self.drawer.fade() {
                DrawerStage::Closed => self.press(data, seen, &mut world.sounds),
                DrawerStage::Opening | DrawerStage::Open => {
                    self.browse(data, [budget, refund], [input, seen], &mut world.sounds)
                }
                DrawerStage::Closing => {
                    self.clear.update(None, false, false);
                    None
                }
            }
        };

        self.turn_model(lower);
        self.charge(world);
        self.fresh = Some(self.describe(world, script));
        choice
    }

    /// Lists the weapons that fit the chosen slot.
    fn list_offers(&mut self, data: &GameData, world: &World) {
        let size = self.slots[self.slot].size;
        self.listed = (size, self.class);
        self.offers = find_weapons(data, world, size, self.class);
        self.drawer.stretch(self.offers.len());
    }

    /// Goes through the slots with something else than at first.
    fn changed(&self) -> impl Iterator<Item = &WeaponSlot> {
        let slots = self.slots.iter().zip(&self.backup);
        slots
            .filter(|(slot, (number, _))| slot.number() != *number)
            .map(|(slot, _)| slot)
    }

    /// Returns what the player does not have to pay any more if something else goes into a slot.
    fn refund(&self, at: usize) -> i32 {
        let slot = &self.slots[at];
        if slot.size > FIXED_SLOT && slot.number() != self.backup[at].0 {
            slot.price()
        } else {
            0
        }
    }

    /// Returns the weapon that the upper screen is about.
    pub fn subject(&self) -> Option<Armament> {
        match self.topic {
            Topic::Nothing => None,
            Topic::Offer(row) => self.offers.get(row).copied(),
            Topic::Slot => self.slots[self.slot].weapon,
        }
    }

    /// Lets the player choose a slot.
    fn choose_slot(&mut self, data: &GameData, input: Input, sounds: &mut Sounds) {
        const FIRST_SLOT: u8 = 5;

        if self.drawer.stage == DrawerStage::Closing {
            return;
        }
        let has_menu = self.drawer.stage != DrawerStage::Closed && self.has_menu == Some(true);
        let is_on_menu = input
            .touch
            .is_some_and(|touch| has_menu && hit(data, HIT_MAP, CLASS_MENU, touch) != 0);
        let touched = input.tap.filter(|_| !is_on_menu);
        let slot = touched
            .and_then(|tap| hit(data, HIT_MAP, FRAME, tap).checked_sub(FIRST_SLOT))
            .map(usize::from)
            .filter(|slot| self.slots.get(*slot).is_some_and(|slot| slot.size > 0));
        let Some(slot) = slot else {
            return;
        };

        if slot != self.slot {
            self.drawer.rewind();
            sounds.reply(Reply::Press);
        }
        self.slot = slot;
        self.topic = Topic::Slot;
    }

    /// Lets the player use the buttons beside the slots.
    fn press(&mut self, data: &GameData, input: Input, sounds: &mut Sounds) -> Option<Choice> {
        const FINISH: u8 = 1;
        const BACK: u8 = 2;
        const CLEAR: u8 = 3;
        const OPEN: u8 = 4;

        let touched = if input.pressed.any(Buttons::L.with(Buttons::R)) {
            OPEN
        } else {
            input.tap.map_or(0, |tap| hit(data, HIT_MAP, FRAME, tap))
        };

        let mut choice = None;
        match touched {
            FINISH | BACK => {
                let question = if touched == FINISH {
                    WeaponQuestion::Accept
                } else {
                    WeaponQuestion::Abandon
                };
                self.pressed[question as usize] = Some(0);
                self.inquiry = Some(Inquiry::new(question, true));
                sounds.reply(Reply::Press);
            }
            CLEAR if self.slots[self.slot].can_clear() => {
                self.unequip(self.slot);
                self.topic = Topic::Nothing;
                choice = Some(Choice::Unequip(self.slot));
                sounds.reply(Reply::Press);
            }
            OPEN => {
                self.drawer.stage = DrawerStage::Opening;
                self.drawer.rewind();
                self.topic = Topic::Offer(0);
                sounds.reply(Reply::Press);
            }
            _ => {}
        }

        let can_clear = self.slots[self.slot].can_clear();
        self.clear.update(Some(false), choice.is_some(), can_clear);
        choice
    }

    /// Lets the player look through the list, and take something from it.
    ///
    /// The amounts are what the player has left, and what they save if they replace the weapon in
    /// the slot. The first input has everything, and the second only what buttons on the screen
    /// notice.
    fn browse(
        &mut self,
        data: &GameData,
        [money, refund]: [i32; 2],
        [input, seen]: [Input; 2],
        sounds: &mut Sounds,
    ) -> Option<Choice> {
        const EQUIP: u8 = 1;
        const BY_CLASS: u8 = 2;
        const CLEAR: u8 = 3;
        const CLOSE: u8 = 4;
        self.drawer.scroller.scroll(input);
        self.rows = self.visible_rows(money);
        if self.drawer.choose(input, self.offers.len()) {
            sounds.reply(Reply::Press);
        }
        self.topic = if self.offers.is_empty() {
            Topic::Nothing
        } else {
            Topic::Offer(self.drawer.chosen)
        };

        let budget = money + refund;
        let is_ready = self.drawer.stage == DrawerStage::Open;
        let touched = if input.pressed.any(Buttons::L.with(Buttons::R)) {
            CLOSE
        } else {
            seen.tap.map_or(0, |tap| hit(data, HIT_MAP, LIST, tap))
        };
        let mut choice = None;
        match touched {
            EQUIP if is_ready => {
                let offer = self.subject();
                let slot = &mut self.slots[self.slot];
                if let Some(offer) = offer.filter(|offer| slot.can_take(offer.price, budget)) {
                    slot.weapon = Some(offer);
                    self.equip.press();
                    sounds.reply(Reply::Choose);
                    let number = u16::try_from(offer.number).ok();
                    choice = number.map(|number| Choice::Equip(self.slot, number));
                }
            }
            BY_CLASS => {
                let opens = self.has_menu != Some(true);
                self.has_menu = Some(opens);
                if opens {
                    self.drawer.scroller.reset();
                }
                sounds.reply(Reply::Press);
            }
            CLEAR if self.slots[self.slot].can_clear() => {
                self.unequip(self.slot);
                choice = Some(Choice::Unequip(self.slot));
                sounds.reply(Reply::Press);
            }
            CLOSE if is_ready => {
                self.drawer.stage = DrawerStage::Closing;
                self.topic = Topic::Slot;
                sounds.reply(Reply::Press);
            }
            _ => {}
        }

        let slot = &self.slots[self.slot];
        let is_cleared = matches!(choice, Some(Choice::Unequip(_)));
        self.clear.update(Some(true), is_cleared, slot.can_clear());
        // An empty slot costs nothing, but an empty list has nothing to buy.
        let price = match self.topic {
            Topic::Nothing => None,
            Topic::Offer(_) => self.subject().map(|offer| offer.price),
            Topic::Slot => Some(slot.price()),
        };
        let can_equip = slot.size > FIXED_SLOT && price.is_some_and(|price| price <= budget);
        let face = if can_equip { Face::Ready } else { Face::Off };
        self.equip.turn(face, STEADY);

        self.narrow(data, seen.tap, sounds);
        choice
    }

    fn visible_rows(&self, money: i32) -> Vec<WeaponRow> {
        self.drawer
            .visible(self.offers.len())
            .map(|row| {
                let weapon = self.offers.get(row).copied();
                WeaponRow {
                    weapon,
                    is_selected: row == self.drawer.chosen,
                    is_affordable: weapon.is_some_and(|weapon| weapon.price <= money),
                }
            })
            .collect()
    }

    /// Lets the player choose which weapons the list has, while the menu is open.
    fn narrow(&mut self, data: &GameData, tap: Option<[i32; 2]>, sounds: &mut Sounds) {
        const FIRST: u8 = 1;

        if self.has_menu != Some(true) {
            return;
        }

        // The entry for all of them comes last.
        let touched = tap.and_then(|tap| hit(data, HIT_MAP, CLASS_MENU, tap).checked_sub(FIRST));
        let Some(entry) = touched.map(usize::from) else {
            return;
        };
        let class = (entry < WEAPON_CLASS_COUNT).then_some(entry);
        if class != self.class {
            self.class = class;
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
            WeaponQuestion::Accept => {
                self.accept();
                Some(Choice::Done)
            }
            WeaponQuestion::Abandon => Some(Choice::Back),
        }
    }

    /// Puts a weapon into a slot, by its number.
    pub(crate) fn equip(&mut self, data: &GameData, world: &World, at: usize, number: i32) {
        if let Some(slot) = self.slots.get_mut(at) {
            slot.weapon = Some(Armament::read(data, world, number));
        }
    }

    /// Empties a slot.
    pub(crate) fn unequip(&mut self, at: usize) {
        if let Some(slot) = self.slots.get_mut(at) {
            slot.weapon = None;
        }
    }

    /// Turns the model on the upper screen, and gets another one for another weapon.
    ///
    /// The original loads a model after it has drawn the old one once more.
    fn turn_model(&mut self, lower: bool) {
        const TURN: u16 = 50;

        let subject = self.subject().map(|weapon| weapon.number);
        if !lower {
            if let Some(number) = self.next_model.take() {
                self.model = WeaponModel { number, angle: 0 };
            }
            if subject.is_some() {
                self.model.angle = self.model.angle.wrapping_sub(TURN);
            }
        }

        if subject.is_some() {
            self.last_subject = subject;
        }
        if !lower {
            let number = self.last_subject;
            self.next_model = number.filter(|number| *number != self.model.number);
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
        const PART: usize = Part::Weapons as usize;

        let mut returned = 0;
        for (slot, (number, price)) in self.slots.iter().zip(self.backup) {
            if number != EMPTY && slot.number() != number {
                returned = (returned as f32 + SHARE * price as f32) as i32;
            }
        }

        let bill = &mut world.dock.bill;
        bill.spent[PART] = self.changed().map(WeaponSlot::price).sum();
        bill.returned[PART] = returned;
    }

    /// Returns what the screens show from the next pass on.
    fn describe(&self, world: &World, script: &ScriptState) -> WeaponLabels {
        let subject = self.subject();
        let money = credits(script);
        let bill = &world.dock.bill;
        let spent: i32 = bill.spent.iter().sum();
        let returned: i32 = bill.returned.iter().sum();

        WeaponLabels {
            pressed: self.pressed,
            clear: self.clear.looks,
            equip: self.equip,
            has_list: !self.rows.is_empty(),
            has_menu: self.has_menu,
            class: self.class,
            slots: self.slots,
            slot: self.slot,
            subject,
            last: self.last_subject,
            sums: [money, spent, returned, limit(money - spent + returned)],
        }
    }
}

impl WeaponSlot {
    /// Returns the number of its weapon, as the record of a ship has it.
    fn number(&self) -> i32 {
        self.weapon.map_or(EMPTY, |weapon| weapon.number)
    }

    fn price(&self) -> i32 {
        self.weapon.map_or(0, |weapon| weapon.price)
    }

    /// Tells whether the player can take its weapon out.
    const fn can_clear(&self) -> bool {
        self.size > FIXED_SLOT && self.weapon.is_some()
    }

    /// Tells whether the player can put a weapon with a price into it.
    ///
    /// The original does not look at the price if the slot cannot be empty.
    const fn can_take(&self, price: i32, money: i32) -> bool {
        price <= money || self.size <= FIXED_SLOT
    }
}

/// Returns how much money the player would have after paying for all changes to the ship.
fn left(world: &World, script: &ScriptState) -> i32 {
    credits(script) - world.dock.bill.total()
}

/// Goes through the weapons that the player has blueprints of, and that fit a slot of a size.
fn find_weapons(
    data: &GameData,
    world: &World,
    slot_size: i32,
    wanted: Option<usize>,
) -> Vec<Armament> {
    const BLUEPRINT: usize = 206;

    let rows = i32::try_from(world.table(Table::Weapon).rows()).unwrap_or(i32::MAX);
    (1..rows)
        .filter(|row| world.cell(data, Table::Weapon, *row, BLUEPRINT) != 0)
        .filter(|row| world.cell(data, Table::Weapon, *row, SIZE) == slot_size - 1)
        .filter(|row| wanted.is_none_or(|wanted| wanted == class(data, world, *row)))
        .map(|row| Armament::read(data, world, row))
        .collect()
}
