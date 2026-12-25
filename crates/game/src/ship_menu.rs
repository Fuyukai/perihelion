use perihelion_script::ScriptState;

use crate::{
    Button, Buttons, Choice, DockPage, DockShip, Face, GameData, Input, Naming, Part, SHIP_COUNT,
    SortKey, World,
    button::hit,
    dock::Bill,
    naming::{NamingWish, STEADY},
    scroller::{Scroller, TOP, Track},
    sounds::{Reply, Sounds},
};

const ROW_HEIGHT: i32 = 24;
/// Rows that the list has at least, and that fit on the screen.
const FEWEST_ROWS: usize = 5;
/// The file that says where the buttons are, and the numbers of two of them.
const HIT_MAP: &str = "N000";
const ACTION: u8 = 1;
const BACK: u8 = 2;
/// Positions of the screens among the blends, and how fast these change.
const LOWER: usize = 0;
const UPPER: usize = 1;
const FADE: i32 = 2;
/// A blend that shows everything on a screen.
const SHOWN: i32 = 31;
const CREDITS_LIMIT: i32 = 99_999_999;
/// Variables with the player's money, and the unit of the first.
const CREDITS_HIGH: usize = 824;
const CREDITS_LOW: usize = 825;
const CREDITS_UNIT: i32 = 10_000;

/// What a shipyard asks the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// Whether to buy a ship.
    Buy,
    /// Whether to leave the shipyard.
    Leave,
    /// Whether to accept the name of a ship.
    AcceptName,
    /// Whether to pay for the changes to a ship.
    FinishRefit,
    /// Whether to take back the changes to a ship.
    CancelRefit,
    /// Whether not to buy the ship that was to be named.
    CancelNaming,
    /// Whether to clear a name, or to take back changes and go on with others.
    Clear,
    /// Whether to sell a ship.
    Sell,
}

/// A question that slides over the lower screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inquiry {
    /// What it asks.
    pub question: Question,
    /// What the player said.
    pub answer: Option<bool>,
    /// Passes since it is on its way out.
    pub leaving: Option<u32>,
    /// How far it is to the right of its place on the screen.
    pub offset: i32,
    /// Whether any of it shows.
    pub is_visible: bool,
    /// How far it is from its place.
    pub slide: f32,
}

impl Inquiry {
    const fn new(question: Question) -> Self {
        const AWAY: f32 = 256.0;

        Self {
            question,
            answer: None,
            leaving: None,
            offset: 0,
            is_visible: false,
            slide: AWAY,
        }
    }
}

/// What the screens do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockStage {
    /// They let the player do something.
    Idle,
    /// The page on the upper screen disappears.
    FlipOut,
    /// The other page appears.
    FlipIn,
    /// A question appears, and waits for an answer.
    Ask,
    /// The question disappears.
    Answer,
    /// The lower screen disappears for the page that the answer leads to.
    Switch,
    /// The lower screen disappears for the page on which a ship is remodeled.
    Open,
}

/// A menu that opens over the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// It has not been open since the page appeared.
    Untouched,
    /// It is open.
    Open,
    /// It has been closed.
    Closed,
}

impl Menu {
    /// Opens the menu or closes it, and tells whether it is open now.
    const fn toggle(&mut self) -> bool {
        let opens = !matches!(self, Self::Open);
        *self = if opens { Self::Open } else { Self::Closed };
        opens
    }

    /// Returns how it is after the page has appeared again.
    const fn reopened(self) -> Self {
        match self {
            Self::Open => Self::Open,
            Self::Untouched | Self::Closed => Self::Untouched,
        }
    }
}

/// What the player has chosen for the list, and the menus for that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    /// The class of the ships in the list, if it only has those of one class.
    pub class: Option<i32>,
    /// By what the list is sorted.
    pub key: SortKey,
    /// The menu with the classes.
    pub class_menu: Menu,
    /// The menu with what the list can be sorted by.
    pub key_menu: Menu,
}

impl Order {
    /// All ships, the most expensive ones first.
    const ALL: Self = Self {
        class: None,
        key: SortKey::Price,
        class_menu: Menu::Untouched,
        key_menu: Menu::Untouched,
    };
}

/// What the buttons, menus, and sums show, which is how everything was at the end of the pass before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    /// What the player has chosen for the list.
    pub order: Order,
    /// The buttons.
    pub buttons: DockButtons,
    /// The keyboard.
    pub naming: Naming,
    /// The player's money.
    pub credits: i32,
    /// What a new ship costs.
    pub price: i32,
    /// What the changes to a ship cost.
    pub bill: Bill,
    /// The chosen ship, whose name the upper screen shows.
    pub ship: Option<DockShip>,
}

impl Default for Labels {
    fn default() -> Self {
        Self {
            order: Order::ALL,
            buttons: DockButtons::NEW,
            naming: Naming::default(),
            credits: 0,
            price: 0,
            bill: Bill::default(),
            ship: None,
        }
    }
}

/// A row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockRow {
    /// The ship in it, unless the row is empty.
    pub ship: Option<DockShip>,
    /// Whether the player has chosen it.
    pub is_selected: bool,
    /// Whether the player has enough money for it.
    pub is_affordable: bool,
}

/// The buttons of all pages except for the one with the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names say everything")]
pub struct DockButtons {
    pub buy: Button,
    pub remodel: Button,
    pub sell: Button,
    pub back: Button,
    pub flip: Button,
    pub finish: Button,
    pub cancel: Button,
    pub clear: Button,
    /// One for each [`Part`].
    pub parts: [Button; 3],
}

impl DockButtons {
    const NEW: Self = {
        let button = Button {
            face: Face::Ready,
            age: 0,
        };
        // What these look like depends on the ship, and is known at once.
        let idle = Button {
            age: STEADY,
            ..button
        };

        Self {
            buy: idle,
            remodel: idle,
            sell: idle,
            back: button,
            flip: button,
            finish: button,
            cancel: button,
            clear: button,
            parts: [button; 3],
        }
    };

    fn wait(&mut self) {
        let Self {
            buy,
            remodel,
            sell,
            back,
            flip,
            finish,
            cancel,
            clear,
            parts,
        } = self;
        let buttons = [buy, remodel, sell, back, flip, finish, cancel, clear];
        for button in buttons.into_iter().chain(parts) {
            button.wait();
        }
    }
}

/// Something that the scene cannot do by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DockWish {
    /// To leave the shipyard.
    Back,
    /// To pay for the changes to a ship, and to come back to the list of ships.
    Finish,
    /// To change a part of a ship.
    Edit(Part),
    /// To work out the values of one of the player's ships.
    Inspect(usize),
    /// To work out the values of all of them.
    InspectAll,
}

/// The shipyard (SHIPMENU).
#[derive(Debug, Clone, PartialEq)]
pub struct ShipMenu {
    /// What it shows.
    pub page: DockPage,
    /// The player's money.
    pub credits: i32,
    /// The ships in the list.
    pub ships: Vec<DockShip>,
    /// Position of the chosen ship in the list.
    pub selected: usize,
    /// The ship whose values the upper screen shows.
    pub shown: Option<DockShip>,
    /// Row of the ship whose model is loaded in the table of ships.
    pub model: Option<i32>,
    /// Whether another model is still being loaded.
    pub is_loading: bool,
    /// The rows that are in view.
    pub rows: Vec<DockRow>,
    /// How far the list has moved.
    pub scroller: Scroller,
    /// Which ships the list has, and in what order.
    pub order: Order,
    /// What the screens show of all this.
    pub labels: Labels,
    /// The buttons.
    pub buttons: DockButtons,
    /// The keyboard.
    pub naming: Naming,
    /// A question to the player.
    pub inquiry: Option<Inquiry>,
    /// Whether the upper screen shows the second page about a ship.
    pub shows_drawing: bool,
    /// How much of the pages on the lower and the upper screen shows, up to 31.
    pub blends: [i32; 2],
    /// Where the model is, along the line of sight.
    pub distance: i32,
    /// Passes so far.
    pub passes: u32,
    /// What the screens do.
    pub stage: DockStage,
    /// What the player gets for each of their ships.
    prices: [i32; SHIP_COUNT],
    /// Position in the list of the last ship whose model was asked for.
    last: Option<usize>,
    /// The model to load after the next picture of the upper screen.
    pub next_model: Option<i32>,
    /// The type of ship that the player wants to buy.
    wanted: i32,
    /// Whether the ship at the dock is to be chosen in the list.
    selects_docked: bool,
    /// Whether the changes to a ship are paid for at the end.
    is_paid: bool,
    /// A type of ship that the player has to keep.
    kept: Option<i32>,
}

impl ShipMenu {
    /// Opens the page that the dock says, once the values of the player's ships are known.
    pub(crate) fn open(data: &GameData, world: &mut World, script: &ScriptState) -> Self {
        const START: i32 = -0x1_0000;
        const PART: usize = 1079;
        const LAST_PART: i32 = 2;
        const KEPT: i32 = 0x8d;

        let page = world.dock.page;
        if page == DockPage::Fleet {
            world.dock.price = 0;
            world.dock.bill = Bill::default();
            world.dock.backup = world.ships.clone();
        }

        let value = |id: usize| i32::from(script.variables[id].value);
        let track = Track {
            length: 0,
            span: 96,
            grip: 24,
            bottom: 0x98,
            step: 2,
        };

        Self {
            page,
            credits: value(CREDITS_HIGH) * CREDITS_UNIT + value(CREDITS_LOW),
            ships: Vec::new(),
            selected: 0,
            shown: None,
            model: None,
            is_loading: false,
            rows: Vec::new(),
            scroller: Scroller::new(track, 0),
            order: Order::ALL,
            labels: Labels::default(),
            buttons: DockButtons::NEW,
            naming: Naming::default(),
            inquiry: None,
            shows_drawing: false,
            blends: [SHOWN; 2],
            distance: START,
            passes: 0,
            stage: DockStage::Idle,
            prices: world.exchange_prices(data),
            last: None,
            next_model: None,
            wanted: 0,
            selects_docked: page == DockPage::Refit,
            is_paid: false,
            kept: (value(PART) != LAST_PART).then_some(KEPT),
        }
    }

    /// Settles what the player has bought and sold.
    pub(crate) fn close(&self, data: &GameData, world: &mut World, script: &mut ScriptState) {
        let mut credits = self.credits;
        if self.is_paid {
            credits = (credits - world.dock.bill.total()).clamp(0, CREDITS_LIMIT);
            world.mark_equipment(data);
        }

        script.set(CREDITS_HIGH, credits / CREDITS_UNIT);
        script.set(CREDITS_LOW, credits % CREDITS_UNIT);
    }

    /// Returns the number of rows in the list, of which some can be empty.
    pub fn row_count(&self) -> usize {
        self.ships.len().max(FEWEST_ROWS)
    }

    /// Tells whether nothing changes until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        self.stage == DockStage::Idle && self.blends == [SHOWN; 2]
            || self.stage == DockStage::Ask
                && self.inquiry.is_some_and(|inquiry| inquiry.slide < 1.0)
    }

    /// Lists what the player can do.
    pub(crate) fn choices(&self, data: &GameData, world: &World) -> Vec<Choice> {
        let mut choices: Vec<_> = match self.page {
            DockPage::Yard if !world.has_free_berth() => Vec::new(),
            DockPage::Yard => world
                .ships_for_sale(data, None, SortKey::Price)
                .iter()
                .filter(|ship| ship.price <= self.credits)
                .filter_map(|ship| u16::try_from(ship.kind).ok())
                .map(Choice::Buy)
                .collect(),
            DockPage::Naming if self.naming.is_valid(world) => vec![Choice::Done],
            DockPage::Naming => Vec::new(),
            DockPage::Fleet => (0..SHIP_COUNT)
                .filter_map(|record| world.docked_ship(data, record))
                .filter(|ship| !ship.is_fixed)
                .flat_map(|ship| {
                    let sells = self.can_sell(&ship);
                    let remodel = ship.record.map(Choice::Remodel);
                    let sell = ship.record.filter(|_| sells).map(Choice::Sell);
                    remodel.into_iter().chain(sell)
                })
                .collect(),
            DockPage::Refit => {
                let ship = world.docked_ship(data, world.dock.record);
                let has_catapult = ship.is_some_and(|ship| ship.has_catapult);
                let parts = [Part::Modules, Part::Weapons, Part::Fighters];
                parts
                    .into_iter()
                    .filter(|part| *part != Part::Fighters || has_catapult)
                    .map(Choice::Edit)
                    .chain([Choice::Done])
                    .collect()
            }
        };

        choices.push(Choice::Back);
        choices
    }

    fn can_sell(&self, ship: &DockShip) -> bool {
        const FLAGSHIP: i32 = 1;

        ship.order != FLAGSHIP && self.kept != Some(ship.kind) && !ship.is_fixed
    }

    /// Lets the screens change, and returns what has to happen before [`Self::present`].
    ///
    /// Questions can only be answered while `is_open`.
    pub(crate) fn advance(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &mut ScriptState,
        input: Input,
        is_open: bool,
    ) -> Option<DockWish> {
        self.labels = Labels {
            order: self.order,
            buttons: self.buttons,
            naming: self.naming.clone(),
            credits: self.credits,
            price: world.dock.price,
            bill: world.dock.bill,
            ship: self.shown.clone(),
        };
        self.passes += 1;
        self.buttons.wait();
        self.naming.wait();

        match self.stage {
            DockStage::Idle => {
                self.fade(LOWER, FADE);
                None
            }
            DockStage::FlipOut => {
                if self.fade(UPPER, -FADE) == 0 {
                    self.shows_drawing = !self.shows_drawing;
                    self.stage = DockStage::FlipIn;
                }
                None
            }
            DockStage::FlipIn => {
                if self.fade(UPPER, FADE) == SHOWN {
                    self.stage = DockStage::Idle;
                }
                None
            }
            DockStage::Ask => {
                let point = input.touch.filter(|_| is_open);
                let question = self.ask(data, point, &mut world.sounds)?;
                self.agree(data, world, script, question)
            }
            DockStage::Answer => {
                self.dismiss(world);
                None
            }
            DockStage::Switch => {
                if self.fade(LOWER, -FADE) != 0 {
                    return None;
                }
                self.stage = DockStage::Idle;
                self.switch(data, world)
            }
            DockStage::Open => {
                if self.fade(LOWER, -FADE) == 0 {
                    self.stage = DockStage::Idle;
                    self.turn_to(DockPage::Refit);
                }
                None
            }
        }
    }

    /// Changes how much of the pages on a screen shows, and returns it.
    fn fade(&mut self, screen: usize, step: i32) -> i32 {
        self.blends[screen] = (self.blends[screen] + step).clamp(0, SHOWN);
        self.blends[screen]
    }

    /// Lets a question appear, and returns it once the player says yes.
    fn ask(
        &mut self,
        data: &GameData,
        point: Option<[i32; 2]>,
        sounds: &mut Sounds,
    ) -> Option<Question> {
        const SHARE: f32 = 0.1;
        const LAYER: usize = 2;
        const YES: u8 = 1;
        const NO: u8 = 2;

        let inquiry = self.inquiry.as_mut()?;
        inquiry.slide -= SHARE * inquiry.slide;
        inquiry.offset = inquiry.slide as i32;
        inquiry.is_visible = true;
        if inquiry.offset != 0 {
            return None;
        }

        let says_yes = match point.map(|point| hit(data, HIT_MAP, LAYER, point)) {
            Some(YES) => true,
            Some(NO) => false,
            _ => return None,
        };
        sounds.reply(if says_yes {
            Reply::Choose
        } else {
            Reply::Press
        });
        inquiry.answer = Some(says_yes);
        inquiry.slide = 1.0;
        self.stage = DockStage::Answer;
        says_yes.then_some(inquiry.question)
    }

    /// Does what the player has said yes to.
    fn agree(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &mut ScriptState,
        question: Question,
    ) -> Option<DockWish> {
        match question {
            Question::Buy | Question::CancelRefit => None,
            Question::Leave => Some(DockWish::Back),
            Question::AcceptName => self.buy(data, world, script).map(DockWish::Inspect),
            Question::FinishRefit => {
                self.is_paid = true;
                Some(DockWish::Finish)
            }
            Question::CancelNaming => {
                self.naming.name = Naming::default().name;
                None
            }
            Question::Clear => {
                if self.page == DockPage::Naming {
                    self.naming.erase_all();
                } else {
                    world.undo_refit();
                }
                None
            }
            Question::Sell => {
                let ship = self.ships.get(self.selected);
                if let Some(record) = ship.and_then(|ship| ship.record) {
                    self.sell(world, record);
                }
                None
            }
        }
    }

    /// Buys the ship that the player has named, and returns its record.
    fn buy(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &mut ScriptState,
    ) -> Option<usize> {
        let record = world.add_ship(data, script, self.wanted, &self.naming.name);
        if let Some(record) = record {
            world.dock.record = record;
        }

        self.credits = (self.credits - world.dock.price).clamp(0, CREDITS_LIMIT);
        world.dock.price = 0;
        self.order = Order::ALL;
        self.selected = 0;
        self.prices = world.exchange_prices(data);
        record
    }

    fn sell(&mut self, world: &mut World, record: usize) {
        self.credits = (self.credits + self.prices[record]).clamp(0, CREDITS_LIMIT);
        self.selected = 0;
        self.last = None;
        world.remove_ship(record);
    }

    /// Lets a question disappear, and goes on with what comes after the answer.
    fn dismiss(&mut self, world: &mut World) {
        const AWAY: f32 = 255.0;
        const SHARE: f32 = 0.25;

        let Some(inquiry) = &mut self.inquiry else {
            return;
        };
        let says_yes = inquiry.answer == Some(true);
        if inquiry.slide < AWAY {
            inquiry.slide = (inquiry.slide + SHARE * inquiry.slide).min(AWAY);
            let offset = inquiry.slide as i32;
            inquiry.offset = if says_yes { -offset } else { offset };
            inquiry.leaving = Some(inquiry.leaving.map_or(0, |passes| passes + 1));
            return;
        }

        inquiry.is_visible = false;
        let question = inquiry.question;
        self.stage = match question {
            _ if !says_yes => DockStage::Idle,
            Question::Leave | Question::Clear | Question::Sell => DockStage::Idle,
            Question::Buy
            | Question::AcceptName
            | Question::FinishRefit
            | Question::CancelRefit
            | Question::CancelNaming => DockStage::Switch,
        };
        if says_yes && question == Question::CancelRefit {
            world.undo_refit();
        }
    }

    /// Goes to the page that the last answer leads to, now that the lower screen is empty.
    fn switch(&mut self, data: &GameData, world: &World) -> Option<DockWish> {
        match self.inquiry?.question {
            Question::Buy => {
                self.turn_to(DockPage::Naming);
                self.naming.length = 0;
                None
            }
            Question::AcceptName => {
                self.turn_to(DockPage::Fleet);
                self.selects_docked = true;
                None
            }
            Question::CancelRefit => {
                self.turn_to(DockPage::Fleet);
                self.prices = world.exchange_prices(data);
                Some(DockWish::InspectAll)
            }
            Question::CancelNaming => {
                self.turn_to(DockPage::Yard);
                None
            }
            Question::Leave | Question::FinishRefit | Question::Clear | Question::Sell => None,
        }
    }

    /// Goes to another page.
    fn turn_to(&mut self, page: DockPage) {
        self.page = page;
        self.rows.clear();
        self.buttons = DockButtons::NEW;
        if page == DockPage::Fleet {
            // The original greys this one for a moment, unless the scene starts with this page.
            self.buttons.remodel = Button {
                face: Face::Off,
                age: 0,
            };
        }
        self.order.class_menu = self.order.class_menu.reopened();
        self.order.key_menu = self.order.key_menu.reopened();
        self.naming.release();
    }

    /// Finishes a pass of the main loop, and returns what the player wants.
    ///
    /// Buttons on the screen only work while `is_open`.
    pub(crate) fn present(
        &mut self,
        data: &GameData,
        world: &mut World,
        input: Input,
        is_open: bool,
        lower: bool,
    ) -> Option<DockWish> {
        if self.page != DockPage::Naming {
            self.list(data, world);
        }

        let tap = input.tap.filter(|_| is_open);
        let wish = match self.page {
            DockPage::Yard | DockPage::Fleet => {
                if self.stage == DockStage::Idle {
                    self.browse(world, input, lower);
                }
                let touched = tap.map_or(0, |tap| hit(data, HIT_MAP, 0, tap));
                if self.page == DockPage::Fleet && self.stage == DockStage::Idle && is_open {
                    self.buttons.back = Button {
                        face: Face::Ready,
                        age: 0,
                    };
                }
                match self.stage {
                    DockStage::Idle if self.page == DockPage::Yard => {
                        self.shop(world, touched, lower)
                    }
                    DockStage::Idle => self.manage(world, touched, lower),
                    _ => None,
                }
            }
            DockPage::Naming => {
                self.scroller.position = 0;
                if lower {
                    self.naming.blink();
                }
                if self.stage == DockStage::Idle {
                    self.spell(data, world, input, is_open);
                }
                None
            }
            DockPage::Refit => {
                let touched = tap.map_or(0, |tap| hit(data, HIT_MAP, 1, tap));
                self.refit(world, touched)
            }
        };

        if !lower {
            self.zoom(input);
            self.is_loading = self.next_model.is_some();
            self.model = self.next_model.take().or(self.model);
        }
        wish
    }

    /// Lists the ships, and looks at the chosen one.
    fn list(&mut self, data: &GameData, world: &World) {
        self.ships = if self.page == DockPage::Yard {
            world.ships_for_sale(data, self.order.class, self.order.key)
        } else {
            world.docked_ships(data, self.order.class, self.order.key, &self.prices)
        };

        let docked = Some(world.dock.record);
        let position = self.ships.iter().position(|ship| ship.record == docked);
        if let Some(position) = position.filter(|_| self.selects_docked) {
            self.selected = position;
            self.selects_docked = false;
        }

        let rows = i32::try_from(self.row_count() - FEWEST_ROWS).unwrap_or_default();
        self.scroller.stretch(rows * ROW_HEIGHT);
        self.shown = self.ships.get(self.selected).cloned();
        if self.last.replace(self.selected) != Some(self.selected)
            && let Some(ship) = &self.shown
        {
            self.next_model = Some(ship.kind);
        }
    }

    /// Lets the player look through the list.
    fn browse(&mut self, world: &mut World, input: Input, lower: bool) {
        self.scroller.scroll(input);
        if lower {
            self.rows = self.visible_rows();
        }

        let row = input
            .tap
            .filter(|[x, y]| (0x71..0xf0).contains(x) && (TOP + 1..0x98).contains(y))
            .and_then(|[_, y]| {
                usize::try_from((self.scroller.position - TOP + y) / ROW_HEIGHT).ok()
            });
        if let Some(row) = row.filter(|row| *row < self.ships.len() && *row != self.selected) {
            self.selected = row;
            world.sounds.reply(Reply::Press);
        }

        if self.page == DockPage::Yard
            && let Some(ship) = self.ships.get(self.selected)
        {
            world.dock.price = ship.price;
        }
    }

    fn visible_rows(&self) -> Vec<DockRow> {
        let count = self.row_count();
        let first = (self.scroller.position / ROW_HEIGHT) as usize;
        let visible = if self.scroller.is_fixed() {
            FEWEST_ROWS
        } else {
            FEWEST_ROWS + 1
        };

        (first..first + visible)
            .map(|row| row % count)
            .map(|row| DockRow {
                ship: self.ships.get(row).cloned(),
                is_selected: row == self.selected,
                is_affordable: self.page != DockPage::Yard
                    || self
                        .ships
                        .get(row)
                        .is_some_and(|ship| ship.price <= self.credits),
            })
            .collect()
    }

    /// Lets the player choose a ship to buy.
    fn shop(&mut self, world: &mut World, touched: u8, lower: bool) -> Option<DockWish> {
        let has_berth = world.has_free_berth();
        let ship = self.ships.get(self.selected);
        let wanted = ship.filter(|ship| has_berth && ship.price <= self.credits);
        let wanted = wanted.map(|ship| ship.kind);

        match (touched, wanted) {
            (ACTION, Some(kind)) if self.is_ready() => {
                self.wanted = kind;
                self.buttons.buy.press();
                self.open_inquiry(Question::Buy, &mut world.sounds);
            }
            (BACK, _) if self.is_ready() => {
                self.buttons.back.press();
                self.open_inquiry(Question::Leave, &mut world.sounds);
            }
            _ => self.open_menus(touched, &mut world.sounds),
        }

        let ship = self.ships.get(self.selected);
        let face = match ship.filter(|ship| has_berth && ship.price <= self.credits) {
            Some(_) => Face::Ready,
            None => Face::Off,
        };
        if !lower {
            self.buttons.buy.turn(face, STEADY);
        }
        self.choose_order(touched, &mut world.sounds);
        None
    }

    /// Lets the player choose one of their ships.
    fn manage(&mut self, world: &mut World, touched: u8, lower: bool) -> Option<DockWish> {
        const SELL: u8 = 21;

        let ship = self.ships.get(self.selected).cloned();
        let changing = ship.clone().filter(|ship| !ship.is_fixed);
        let sold = ship.filter(|ship| self.can_sell(ship));

        let mut wish = None;
        match touched {
            ACTION => {
                if let Some(record) = changing.as_ref().and_then(|ship| ship.record) {
                    self.buttons.remodel.press();
                    self.stage = DockStage::Open;
                    world.dock_ship(record);
                    world.sounds.reply(Reply::Press);
                }
            }
            BACK => {
                self.buttons.back.press();
                world.sounds.reply(Reply::Press);
                wish = Some(DockWish::Back);
            }
            SELL if self.is_ready() && sold.is_some() => {
                self.buttons.sell.press();
                self.open_inquiry(Question::Sell, &mut world.sounds);
            }
            _ => self.open_menus(touched, &mut world.sounds),
        }

        self.choose_order(touched, &mut world.sounds);
        // Both of them look at the ship that is chosen after that.
        let ship = self.ships.get(self.selected);
        let [remodels, sells] = [
            ship.is_some_and(|ship| !ship.is_fixed),
            ship.is_some_and(|ship| self.can_sell(ship)),
        ];
        let face = |works: bool| if works { Face::Ready } else { Face::Off };
        if !lower {
            self.buttons.remodel.turn(face(remodels), STEADY);
            self.buttons.sell.turn(face(sells), STEADY);
        }
        wish
    }

    /// Opens or closes the menus of the list, or turns the page on the upper screen.
    fn open_menus(&mut self, touched: u8, sounds: &mut Sounds) {
        const SORT_MENU: u8 = 3;
        const CLASS_MENU: u8 = 4;
        const FLIP: u8 = 5;

        let menu = match touched {
            SORT_MENU => &mut self.order.key_menu,
            CLASS_MENU => &mut self.order.class_menu,
            FLIP => {
                self.buttons.flip.press();
                self.flip(sounds);
                return;
            }
            _ => return,
        };

        if menu.toggle() {
            self.scroller.reset();
        }
        self.selected = 0;
        sounds.reply(Reply::Press);
    }

    /// Lets the player choose in the menus of the list that are open.
    fn choose_order(&mut self, touched: u8, sounds: &mut Sounds) {
        const FIRST_KEY: u8 = 6;
        const FIRST_CLASS: u8 = 15;
        const CLASS_COUNT: u8 = 5;

        let class = touched.checked_sub(FIRST_CLASS);
        let class =
            class.filter(|class| self.order.class_menu == Menu::Open && *class <= CLASS_COUNT);
        let class = class.map(|class| (class < CLASS_COUNT).then_some(i32::from(class)));
        let key = touched.checked_sub(FIRST_KEY);
        let key = key.and_then(|key| SortKey::ALL.get(usize::from(key)));
        let key = key.filter(|_| self.order.key_menu == Menu::Open).copied();

        let class = class.filter(|class| *class != self.order.class);
        let key = key.filter(|key| *key != self.order.key);
        if class.is_none() && key.is_none() {
            return;
        }

        self.order.class = class.unwrap_or(self.order.class);
        self.order.key = key.unwrap_or(self.order.key);
        self.selected = 0;
        self.last = None;
        self.scroller.reset();
        sounds.reply(Reply::Press);
    }

    /// Lets the player enter a name.
    fn spell(&mut self, data: &GameData, world: &mut World, input: Input, is_open: bool) {
        let is_ready = self.is_ready();
        let mut sounds = std::mem::take(&mut world.sounds);
        let wish = self
            .naming
            .listen(data, world, input, [is_open, is_ready], &mut sounds);
        world.sounds = sounds;

        let question = match wish {
            Some(NamingWish::Accept) => Question::AcceptName,
            Some(NamingWish::Back) => Question::CancelNaming,
            Some(NamingWish::Clear) => Question::Clear,
            Some(NamingWish::Flip) => {
                self.stage = DockStage::FlipOut;
                return;
            }
            None => return,
        };
        self.inquiry = Some(Inquiry::new(question));
        self.stage = DockStage::Ask;
    }

    /// Lets the player choose what to change about a ship.
    fn refit(&mut self, world: &mut World, touched: u8) -> Option<DockWish> {
        const FINISH: u8 = 1;
        const CANCEL: u8 = 2;
        const CLEAR: u8 = 3;
        const FLIP: u8 = 4;
        const MODULES: u8 = 5;
        const WEAPONS: u8 = 6;
        const FIGHTERS: u8 = 7;

        let sounds = &mut world.sounds;
        let ship = self.ships.get(self.selected);
        let has_catapult = ship.is_some_and(|ship| ship.has_catapult);
        let touched = if self.stage == DockStage::Idle {
            touched
        } else {
            0
        };

        let mut wish = None;
        match touched {
            FINISH if self.is_ready() => {
                self.buttons.finish.press();
                self.open_inquiry(Question::FinishRefit, sounds);
            }
            CANCEL if self.is_ready() => {
                self.buttons.cancel.press();
                self.open_inquiry(Question::CancelRefit, sounds);
            }
            CLEAR if self.is_ready() => {
                self.buttons.clear.press();
                self.open_inquiry(Question::Clear, sounds);
            }
            FLIP => {
                self.buttons.flip.press();
                self.flip(sounds);
            }
            MODULES => wish = Some(Part::Modules),
            WEAPONS => wish = Some(Part::Weapons),
            FIGHTERS if has_catapult => wish = Some(Part::Fighters),
            _ => {}
        }
        if let Some(part) = wish {
            self.buttons.parts[part as usize].press();
            sounds.reply(Reply::Press);
        }

        if !has_catapult {
            self.buttons.parts[Part::Fighters as usize] = Button {
                face: Face::Off,
                age: 0,
            };
        }
        wish.map(DockWish::Edit)
    }

    /// Tells whether the whole of the lower screen shows.
    const fn is_ready(&self) -> bool {
        self.blends[LOWER] == SHOWN
    }

    fn open_inquiry(&mut self, question: Question, sounds: &mut Sounds) {
        self.inquiry = Some(Inquiry::new(question));
        self.stage = DockStage::Ask;
        sounds.reply(Reply::Press);
    }

    /// Turns the page on the upper screen.
    fn flip(&mut self, sounds: &mut Sounds) {
        self.stage = DockStage::FlipOut;
        sounds.reply(Reply::Return);
    }

    fn zoom(&mut self, input: Input) {
        const STEP: i32 = 0x1000;
        const LIMITS: [i32; 2] = [-0x3_0000, -0x8000];

        if input.held.any(Buttons::R) {
            self.distance += STEP;
        }
        if input.held.any(Buttons::L) {
            self.distance -= STEP;
        }
        self.distance = self.distance.clamp(LIMITS[0], LIMITS[1]);
    }

    /// Buys a ship at once, with a number for a name, and returns its record.
    pub(crate) fn purchase(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &mut ScriptState,
        kind: i32,
    ) -> Option<usize> {
        let ships = world.ships_for_sale(data, None, SortKey::Price);
        world.dock.price = ships.iter().find(|ship| ship.kind == kind)?.price;
        self.wanted = kind;

        self.naming.erase_all();
        self.naming.number(world);
        self.accept_name(data, world, script)
    }

    /// Buys the ship that the player has named at once, and returns its record.
    pub(crate) fn accept_name(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &mut ScriptState,
    ) -> Option<usize> {
        let record = self.buy(data, world, script);
        self.turn_to(DockPage::Fleet);
        self.selects_docked = true;
        record
    }

    /// Does something with one of the player's ships at once.
    pub(crate) fn handle(&mut self, data: &GameData, world: &mut World, choice: Choice) {
        match choice {
            Choice::Sell(record) => self.sell(world, record),
            Choice::Remodel(record) => {
                world.dock_ship(record);
                self.selects_docked = true;
                self.turn_to(DockPage::Refit);
            }
            _ => return,
        }
        self.list(data, world);
    }

    /// Notes that the player pays for the changes to a ship.
    pub(crate) const fn pay(&mut self) {
        self.is_paid = true;
    }

    /// Leaves the page of a ship for the one before it. Returns whether the values of the ships
    /// have to be worked out again, or nothing if there is no such page.
    pub(crate) fn go_back(&mut self, data: &GameData, world: &mut World) -> Option<bool> {
        match self.page {
            DockPage::Yard | DockPage::Fleet => None,
            DockPage::Naming => {
                self.naming.erase_all();
                self.turn_to(DockPage::Yard);
                Some(false)
            }
            DockPage::Refit => {
                world.undo_refit();
                self.turn_to(DockPage::Fleet);
                self.prices = world.exchange_prices(data);
                Some(true)
            }
        }
    }
}
