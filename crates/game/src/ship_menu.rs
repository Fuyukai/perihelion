use perihelion_script::ScriptState;

use crate::{
    Button, Choice, DockPage, DockShip, Face, Flip, GameData, Input, Inquiry, Naming, Order, Part,
    SHIP_COUNT, Showroom, SortKey, World,
    button::hit,
    dock::Bill,
    naming::{NamingWish, STEADY},
    showroom::{FADE, LOWER, TURN},
    sounds::{Reply, Sounds},
    world::SHIP_NAME_LENGTH,
};

/// The file that says where the buttons are, and the numbers of two of them.
const HIT_MAP: &str = "N000";
const ACTION: u8 = 1;
const BACK: u8 = 2;
/// The part of that file with the answers to a question.
const ANSWERS: (&str, usize) = (HIT_MAP, 2);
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

/// What the screens do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockStage {
    /// They let the player do something.
    Idle,
    /// The page on the upper screen turns.
    Flip(Flip),
    /// A question appears, and waits for an answer.
    Ask,
    /// The question disappears.
    Answer,
    /// The lower screen disappears for the page that the answer leads to.
    Switch,
    /// The lower screen disappears for the page on which a ship is remodeled.
    Open,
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
    /// To work out the values of a ship that the player has just bought and named.
    Welcome(usize),
    /// To work out the values of all ships, after the player has given up the changes to one.
    Restore,
    /// To note something that the player has done.
    Note(Choice),
}

/// The shipyard (SHIPMENU).
#[derive(Debug, Clone, PartialEq)]
pub struct ShipMenu {
    /// What it shows.
    pub page: DockPage,
    /// The player's money.
    pub credits: i32,
    /// The list of ships, and the upper screen.
    pub room: Showroom,
    /// What the screens show of all this.
    pub labels: Labels,
    /// The buttons.
    pub buttons: DockButtons,
    /// The keyboard.
    pub naming: Naming,
    /// A question to the player.
    pub inquiry: Option<Inquiry<Question>>,
    /// What the screens do.
    pub stage: DockStage,
    /// What the player gets for each of their ships.
    prices: [i32; SHIP_COUNT],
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

        Self {
            page,
            credits: value(CREDITS_HIGH) * CREDITS_UNIT + value(CREDITS_LOW),
            room: Showroom::new(),
            labels: Labels::default(),
            buttons: DockButtons::NEW,
            naming: Naming::default(),
            inquiry: None,
            stage: DockStage::Idle,
            prices: world.exchange_prices(data),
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

    /// Tells whether nothing changes until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        self.stage == DockStage::Idle && self.room.is_still()
            || self.stage == DockStage::Ask
                && self.inquiry.is_some_and(|inquiry| inquiry.is_still())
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
            DockPage::Naming => Naming::free_number(world)
                .map(Choice::Name)
                .into_iter()
                .collect(),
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
                    .chain([Choice::Clear, Choice::Done])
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
            order: self.room.order,
            buttons: self.buttons,
            naming: self.naming.clone(),
            credits: self.credits,
            price: world.dock.price,
            bill: world.dock.bill,
            ship: self.room.shown.clone(),
        };
        self.room.passes += 1;
        self.buttons.wait();
        self.naming.wait();

        match self.stage {
            DockStage::Idle => {
                self.room.fade(LOWER, FADE);
                None
            }
            DockStage::Flip(flip) => {
                let next = self.room.turn_page(flip);
                self.stage = next.map_or(DockStage::Idle, DockStage::Flip);
                None
            }
            DockStage::Ask => {
                let point = input.touch.filter(|_| is_open);
                let inquiry = self.inquiry.as_mut()?;
                let says_yes = inquiry.ask(data, ANSWERS, point, &mut world.sounds)?;
                let question = inquiry.question;
                self.stage = DockStage::Answer;
                if !says_yes {
                    return None;
                }
                self.agree(data, world, script, question)
            }
            DockStage::Answer => {
                self.dismiss(world);
                None
            }
            DockStage::Switch => {
                if self.room.fade(LOWER, -FADE) != 0 {
                    return None;
                }
                self.stage = DockStage::Idle;
                self.switch(data, world)
            }
            DockStage::Open => {
                if self.room.fade(LOWER, -FADE) == 0 {
                    self.stage = DockStage::Idle;
                    self.turn_to(DockPage::Refit);
                }
                None
            }
        }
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
            Question::AcceptName => self.buy(data, world, script).map(DockWish::Welcome),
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
                    return None;
                }
                world.undo_refit();
                Some(DockWish::Note(Choice::Clear))
            }
            Question::Sell => {
                let record = self.room.chosen()?.record?;
                self.sell(world, record);
                Some(DockWish::Note(Choice::Sell(record)))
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
        self.room.order = Order::ALL;
        self.room.selected = 0;
        self.prices = world.exchange_prices(data);
        record
    }

    fn sell(&mut self, world: &mut World, record: usize) {
        self.credits = (self.credits + self.prices[record]).clamp(0, CREDITS_LIMIT);
        self.room.start_over();
        world.remove_ship(record);
    }

    /// Lets a question disappear, and goes on with what comes after the answer.
    fn dismiss(&mut self, world: &mut World) {
        let Some(inquiry) = &mut self.inquiry else {
            return;
        };
        let Some(says_yes) = inquiry.dismiss() else {
            return;
        };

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
                self.start_naming();
                let kind = u16::try_from(self.wanted).ok()?;
                Some(DockWish::Note(Choice::Buy(kind)))
            }
            Question::AcceptName => {
                self.turn_to(DockPage::Fleet);
                self.selects_docked = true;
                None
            }
            Question::CancelRefit => {
                self.turn_to(DockPage::Fleet);
                self.prices = world.exchange_prices(data);
                Some(DockWish::Restore)
            }
            Question::CancelNaming => {
                self.turn_to(DockPage::Yard);
                Some(DockWish::Note(Choice::Back))
            }
            Question::Leave | Question::FinishRefit | Question::Clear | Question::Sell => None,
        }
    }

    /// Goes to the page on which the player names the ship that they buy.
    fn start_naming(&mut self) {
        self.turn_to(DockPage::Naming);
        self.naming.length = 0;
    }

    /// Goes to another page.
    fn turn_to(&mut self, page: DockPage) {
        self.page = page;
        self.room.rows.clear();
        self.buttons = DockButtons::NEW;
        if page == DockPage::Fleet {
            // The original greys this one for a moment, unless the scene starts with this page.
            self.buttons.remodel = Button {
                face: Face::Off,
                age: 0,
            };
        }
        let order = &mut self.room.order;
        order.class_menu = order.class_menu.reopened();
        order.key_menu = order.key_menu.reopened();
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
                    DockStage::Idle if self.page == DockPage::Yard => self.shop(world, touched),
                    DockStage::Idle => self.manage(world, touched),
                    _ => None,
                }
            }
            DockPage::Naming => {
                self.room.scroller.position = 0;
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
            self.room.finish(input);
            self.room.angle = (world.clock as u16).wrapping_sub(1).wrapping_mul(TURN);
        }
        wish
    }

    /// Lists the ships, and looks at the chosen one.
    fn list(&mut self, data: &GameData, world: &World) {
        let Order { class, key, .. } = self.room.order;
        self.room.fill(if self.page == DockPage::Yard {
            world.ships_for_sale(data, class, key)
        } else {
            world.docked_ships(data, class, key, &self.prices)
        });

        let docked = Some(world.dock.record);
        let mut ships = self.room.ships.iter();
        let position = ships.position(|ship| ship.record == docked);
        if let Some(position) = position.filter(|_| self.selects_docked) {
            self.room.selected = position;
            self.selects_docked = false;
        }
        self.room.look();
    }

    /// Lets the player look through the list.
    fn browse(&mut self, world: &mut World, input: Input, lower: bool) {
        let purse = (self.page == DockPage::Yard).then_some(self.credits);
        self.room.browse(input, lower, purse, &mut world.sounds);

        if purse.is_some()
            && let Some(ship) = self.room.chosen()
        {
            world.dock.price = ship.price;
        }
    }

    /// Lets the player choose a ship to buy.
    fn shop(&mut self, world: &mut World, touched: u8) -> Option<DockWish> {
        let has_berth = world.has_free_berth();
        let ship = self.room.chosen();
        let wanted = ship.filter(|ship| has_berth && ship.price <= self.credits);
        let wanted = wanted.map(|ship| ship.kind);

        match (touched, wanted) {
            (ACTION, Some(kind)) if self.room.is_ready() => {
                self.wanted = kind;
                self.buttons.buy.press();
                self.open_inquiry(Question::Buy, &mut world.sounds);
            }
            (BACK, _) if self.room.is_ready() => {
                self.buttons.back.press();
                self.open_inquiry(Question::Leave, &mut world.sounds);
            }
            _ => self.turn_aside(touched, &mut world.sounds),
        }

        let ship = self.room.chosen();
        let face = match ship.filter(|ship| has_berth && ship.price <= self.credits) {
            Some(_) => Face::Ready,
            None => Face::Off,
        };
        self.buttons.buy.turn(face, STEADY);
        self.room.choose_order(touched, &mut world.sounds);
        None
    }

    /// Lets the player choose one of their ships.
    fn manage(&mut self, world: &mut World, touched: u8) -> Option<DockWish> {
        const SELL: u8 = 21;

        let ship = self.room.chosen().cloned();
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
                    wish = Some(DockWish::Note(Choice::Remodel(record)));
                }
            }
            BACK => {
                self.buttons.back.press();
                world.sounds.reply(Reply::Press);
                wish = Some(DockWish::Back);
            }
            SELL if self.room.is_ready() && sold.is_some() => {
                self.buttons.sell.press();
                self.open_inquiry(Question::Sell, &mut world.sounds);
            }
            _ => self.turn_aside(touched, &mut world.sounds),
        }

        self.room.choose_order(touched, &mut world.sounds);
        // Both of them look at the ship that is chosen after that.
        let ship = self.room.chosen();
        let [remodels, sells] = [
            ship.is_some_and(|ship| !ship.is_fixed),
            ship.is_some_and(|ship| self.can_sell(ship)),
        ];
        let face = |works: bool| if works { Face::Ready } else { Face::Off };
        self.buttons.remodel.turn(face(remodels), STEADY);
        self.buttons.sell.turn(face(sells), STEADY);
        wish
    }

    /// Opens or closes the menus of the list, or turns the page on the upper screen.
    fn turn_aside(&mut self, touched: u8, sounds: &mut Sounds) {
        const FLIP: u8 = 5;

        if touched == FLIP {
            self.buttons.flip.press();
            self.flip(sounds);
            return;
        }
        self.room.open_menus(touched, sounds);
    }

    /// Lets the player enter a name.
    fn spell(&mut self, data: &GameData, world: &mut World, input: Input, is_open: bool) {
        let is_ready = self.room.is_ready();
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
                self.stage = DockStage::Flip(Flip::Out);
                return;
            }
            None => return,
        };
        self.inquiry = Some(Inquiry::new(question, true));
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
        let ship = self.room.chosen();
        let has_catapult = ship.is_some_and(|ship| ship.has_catapult);
        let touched = if self.stage == DockStage::Idle {
            touched
        } else {
            0
        };

        let mut wish = None;
        match touched {
            FINISH if self.room.is_ready() => {
                self.buttons.finish.press();
                self.open_inquiry(Question::FinishRefit, sounds);
            }
            CANCEL if self.room.is_ready() => {
                self.buttons.cancel.press();
                self.open_inquiry(Question::CancelRefit, sounds);
            }
            CLEAR if self.room.is_ready() => {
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

    fn open_inquiry(&mut self, question: Question, sounds: &mut Sounds) {
        self.inquiry = Some(Inquiry::new(question, true));
        self.stage = DockStage::Ask;
        sounds.reply(Reply::Press);
    }

    /// Turns the page on the upper screen.
    fn flip(&mut self, sounds: &mut Sounds) {
        self.stage = DockStage::Flip(Flip::Out);
        sounds.reply(Reply::Return);
    }

    /// Buys the ship that the player wants at once, with this name, and returns its record.
    pub(crate) fn accept_name(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &mut ScriptState,
        name: [u8; SHIP_NAME_LENGTH],
    ) -> Option<usize> {
        self.naming.name = name;
        let record = self.buy(data, world, script);
        self.turn_to(DockPage::Fleet);
        self.selects_docked = true;
        record
    }

    /// Chooses a ship to buy, or does something with one of the player's ships, at once.
    pub(crate) fn handle(&mut self, data: &GameData, world: &mut World, choice: Choice) {
        match choice {
            Choice::Buy(kind) => {
                let kind = i32::from(kind);
                let ships = world.ships_for_sale(data, None, SortKey::Price);
                let Some(ship) = ships.iter().find(|ship| ship.kind == kind) else {
                    return;
                };

                world.dock.price = ship.price;
                self.wanted = kind;
                self.start_naming();
                return;
            }
            Choice::Sell(record) => self.sell(world, record),
            Choice::Clear => world.undo_refit(),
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
