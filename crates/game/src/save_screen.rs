use crate::{
    Button, Buttons, Face, GameData, Input, Slot, World,
    card::{SEALED_PLACE, SLOT_COUNT},
    map::hit,
};

/// How far the list can move, in pixels.
const LONGEST: i32 = 288;
/// How far the knob of the list can move.
const KNOB_SPAN: i32 = 112;
/// Height of an entry in the list.
pub(crate) const ROW_HEIGHT: i32 = 72;
/// Where the list and its knob start.
const TOP: i32 = 32;
/// Slots that the player can save in. The last one is for the game itself.
const OWN_SLOTS: usize = SLOT_COUNT - 1;

/// Why the player goes to the list of saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Errand {
    /// To save.
    Save,
    /// To load instead of going on at a space port.
    Load,
    /// To load instead of starting a new game.
    LoadAtTitle,
}

/// What a notice says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// Asks whether to replace a save.
    Overwrite,
    /// Asks whether to load a save.
    Load,
    /// Says that the save is damaged.
    Damaged,
    /// Says that the game is being saved.
    Saving,
    /// Says that a save is being loaded.
    Loading,
    /// Says that the game has been saved.
    Saved,
    /// Says that a save has been loaded.
    Loaded,
}

/// Something that slides over the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Notice {
    /// What it says.
    pub message: Message,
    /// Whether the player has said yes, now or to the question before.
    pub is_confirmed: bool,
    /// How far it is from its place.
    pub slide: f32,
    /// Passes since it appeared.
    pub age: u32,
    /// Passes since it is on its way out.
    pub leaving: Option<u32>,
    /// Whether any of it shows.
    pub is_visible: bool,
}

/// What the screen does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// It lets the player look through the list.
    Browse,
    /// It starts what the player asked for.
    Start,
    /// It shows a notice.
    Show,
    /// It lets a notice disappear.
    Hide,
    /// It is over.
    Over,
}

/// What the player did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaveWish {
    Back,
    Save(usize),
    Load(usize),
    /// Everything is done, and the player has seen it.
    Finish,
}

/// The list of saves (SAVE).
#[derive(Debug, Clone, PartialEq)]
pub struct SaveScreen {
    /// Why the player is here.
    pub errand: Errand,
    /// What is in the list.
    pub slots: [Slot; SLOT_COUNT],
    /// Number of the slot that is chosen.
    pub selected: Option<usize>,
    /// How far the list has moved.
    pub position: i32,
    /// Where it moves to.
    pub target: f32,
    /// Height at which the player holds the knob.
    held_at: Option<i32>,
    /// The button that goes back.
    pub back: Button,
    /// The button that saves or loads.
    pub action: Button,
    /// What the screen does.
    pub phase: Phase,
    /// What it says.
    pub notice: Option<Notice>,
    /// Number of the station's model.
    pub station: u32,
    /// Passes so far.
    pub passes: u32,
    /// Whether the player cannot leave without saving.
    must_save: bool,
    /// Passes since the card is in use.
    busy: u32,
    /// Times that the card was found ready.
    polls: u32,
    /// Passes for which a notice still shows.
    rest: i32,
    /// Whether what is on the card could be loaded.
    is_readable: bool,
}

impl SaveScreen {
    /// Opens the list.
    pub(crate) fn open(world: &World, must_save: bool) -> Self {
        let button = Button {
            face: Face::Off,
            age: u32::MAX,
        };

        Self {
            errand: world.errand,
            slots: world.card.slots(),
            selected: (world.errand == Errand::Save).then_some(0),
            position: 0,
            target: 0.0,
            held_at: None,
            back: button,
            action: button,
            phase: Phase::Browse,
            notice: None,
            station: world.station,
            passes: 0,
            must_save: must_save && world.errand == Errand::Save,
            busy: 0,
            polls: 0,
            rest: 0,
            is_readable: true,
        }
    }

    /// Tells whether nothing changes until the player does something.
    pub(crate) const fn is_still(&self) -> bool {
        matches!(self.phase, Phase::Browse)
    }

    /// Tells whether the player only waits for it to go on.
    pub(crate) const fn is_busy(&self) -> bool {
        !matches!(self.phase, Phase::Browse | Phase::Over)
    }

    /// Tells whether the player can go back.
    pub(crate) const fn can_leave(&self) -> bool {
        !self.must_save
    }

    /// Tells whether a slot can be chosen.
    pub(crate) fn is_open(&self, slot: usize) -> bool {
        if self.errand == Errand::Save {
            return slot < OWN_SLOTS;
        }

        self.slots
            .get(slot)
            .is_some_and(|slot| matches!(slot, Slot::Filled(_)) && !self.is_sealed(*slot))
    }

    /// Tells whether a save cannot be loaded here.
    pub fn is_sealed(&self, slot: Slot) -> bool {
        self.errand == Errand::Load
            && matches!(slot, Slot::Filled(summary) if summary.place == SEALED_PLACE)
    }

    /// Tells whether the player holds the knob.
    pub const fn is_dragged(&self) -> bool {
        self.held_at.is_some()
    }

    /// Returns where the knob of the list is.
    pub const fn knob(&self) -> i32 {
        TOP + self.position * KNOB_SPAN / LONGEST
    }

    /// Lists the slots that are in view, and how far the first is out of it.
    pub const fn rows(&self) -> ([usize; 3], i32) {
        let first = (self.position / ROW_HEIGHT) as usize;
        let rows = [
            first % SLOT_COUNT,
            (first + 1) % SLOT_COUNT,
            (first + 2) % SLOT_COUNT,
        ];
        (rows, self.position % ROW_HEIGHT)
    }

    /// Says whether what is on the card could be loaded.
    pub(crate) const fn report(&mut self, is_readable: bool) {
        self.is_readable = is_readable;
    }

    /// Goes through one pass of the main loop, and returns what the player wants.
    ///
    /// Buttons only work while `is_open`. The card takes `delay` passes.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        input: Input,
        is_open: bool,
        delay: u32,
    ) -> Option<SaveWish> {
        self.passes += 1;
        self.busy = self.busy.saturating_add(1);
        if self.phase != Phase::Browse {
            self.back.wait();
            self.action.wait();
        }

        match self.phase {
            Phase::Browse => self.browse(data, input, is_open),
            Phase::Start => self.start(),
            Phase::Show => {
                let touch = input.touch.filter(|_| is_open);
                self.show(touch.map_or(0, |touch| hit(data, "S000", 1, touch)), delay)
            }
            Phase::Hide => self.hide(),
            Phase::Over => None,
        }
    }

    fn browse(&mut self, data: &GameData, input: Input, is_open: bool) -> Option<SaveWish> {
        const BACK: u8 = 3;
        const ACTION: u8 = 4;
        const STEADY: u32 = 5;
        const STEADY_LOAD: u32 = 11;

        let tap = input.tap.filter(|_| is_open);
        let touched = tap.map_or(0, |tap| hit(data, "S000", 0, tap));
        self.scroll(input);
        self.select(input);

        let goes_back = touched == BACK && self.can_leave();
        let face = match (self.can_leave(), goes_back) {
            (false, _) => Face::Off,
            (true, false) => Face::Ready,
            (true, true) => Face::Pressed,
        };
        self.back.show(face, STEADY);

        let acts = touched == ACTION && self.selected.is_some();
        let face = match (self.selected, acts) {
            (None, _) => Face::Off,
            (Some(_), false) => Face::Ready,
            (Some(_), true) => Face::Pressed,
        };
        let steady = match (self.errand, self.action.face) {
            (Errand::Load | Errand::LoadAtTitle, Face::Ready) => STEADY_LOAD,
            _ => STEADY,
        };
        self.action.show(face, steady);

        if acts {
            self.phase = Phase::Start;
        }
        if goes_back && self.errand != Errand::LoadAtTitle {
            self.phase = Phase::Over;
        }
        goes_back.then_some(SaveWish::Back)
    }

    /// Moves the list as the player drags its knob, or touches the bar beside it.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn scroll(&mut self, input: Input) {
        const KNOB: std::ops::Range<i32> = 1..72;
        const KNOB_CENTRE: i32 = 12;
        const STEP: f32 = 4.0;
        const LIMITS: [f32; 2] = [-2.0, 290.0];

        let scale = |distance: i32| (distance * LONGEST) as f32 / KNOB_SPAN as f32;
        let on_bar = |[x, y]: &[i32; 2]| (0xf1..0x100).contains(x) && (0x21..0xa8).contains(y);

        match (self.held_at, input.touch) {
            (Some(last), Some([_, y])) => {
                self.target += scale(y - last);
                self.held_at = Some(y);
            }
            (Some(_), None) => self.held_at = None,
            (None, touch) => {
                if let Some([_, y]) = touch.filter(on_bar) {
                    let knob = self.knob();
                    if input
                        .tap
                        .is_some_and(|[_, tap]| KNOB.contains(&(tap - knob)))
                    {
                        self.held_at = Some(y);
                    } else {
                        self.target += scale(y - knob - KNOB_CENTRE);
                    }
                }
            }
        }

        if input.held.any(Buttons::UP) {
            self.target -= STEP;
        }
        if input.held.any(Buttons::DOWN) {
            self.target += STEP;
        }
        self.target = self.target.clamp(LIMITS[0], LIMITS[1]);

        self.position += (self.target as i32 - self.position) >> 1;
        self.position = self.position.clamp(0, LONGEST);
    }

    fn select(&mut self, input: Input) {
        let slot = input
            .tap
            .filter(|[x, y]| (0x11..0xf0).contains(x) && (0x21..0xa8).contains(y))
            .and_then(|[_, y]| usize::try_from((self.position + y - TOP) / ROW_HEIGHT).ok());

        if let Some(slot) = slot.filter(|slot| self.is_open(*slot)) {
            self.selected = Some(slot);
        }
    }

    fn start(&mut self) -> Option<SaveWish> {
        const AWAY: f32 = 256.0;

        let slot = self.selected?;
        let (message, wish) = match (self.errand, self.slots[slot]) {
            (Errand::Save, Slot::Empty) => {
                self.use_card();
                (Message::Saving, Some(SaveWish::Save(slot)))
            }
            (Errand::Save, _) => (Message::Overwrite, None),
            _ => (Message::Load, None),
        };

        self.notice = Some(Notice {
            message,
            is_confirmed: false,
            slide: AWAY,
            age: 0,
            leaving: None,
            is_visible: false,
        });
        self.phase = Phase::Show;
        wish
    }

    const fn use_card(&mut self) {
        self.busy = 0;
        self.polls = 0;
    }

    /// Lets a notice arrive, and waits for what it is about.
    fn show(&mut self, touched: u8, delay: u32) -> Option<SaveWish> {
        const YES: u8 = 1;
        const NO: u8 = 2;
        const ACCEPT: u8 = 3;
        const SHARE: f32 = 0.1;

        let notice = self.notice.as_mut()?;
        notice.slide -= SHARE * notice.slide;
        notice.age = if notice.is_visible { notice.age + 1 } else { 0 };
        notice.is_visible = true;
        notice.leaving = None;
        if notice.slide >= 1.0 {
            return None;
        }

        let mut wish = None;
        let is_over = match notice.message {
            Message::Overwrite | Message::Load if touched == YES => {
                notice.is_confirmed = true;
                let slot = self.selected?;
                wish = Some(match notice.message {
                    Message::Load => SaveWish::Load(slot),
                    _ => SaveWish::Save(slot),
                });
                self.use_card();
                true
            }
            Message::Overwrite | Message::Load => touched == NO,
            Message::Damaged => touched == ACCEPT,
            Message::Saving | Message::Loading => {
                // The original finds out step by step whether everything has worked.
                let needed = if self.is_readable { 3 } else { 2 };
                self.polls += 1;
                self.polls >= needed && self.busy >= delay
            }
            Message::Saved | Message::Loaded => {
                self.rest -= 1;
                self.rest < 1
            }
        };

        if is_over && let Some(notice) = &mut self.notice {
            notice.slide = 1.0;
            self.phase = Phase::Hide;
        }
        wish
    }

    /// Lets a notice disappear, and goes on to what comes next.
    fn hide(&mut self) -> Option<SaveWish> {
        const AWAY: f32 = 255.0;
        const SHARE: f32 = 0.25;
        const PAUSE: i32 = 60;

        let notice = self.notice.as_mut()?;
        notice.age += 1;
        notice.leaving = Some(notice.leaving.map_or(0, |passes| passes + 1));
        if notice.slide < AWAY {
            notice.slide = (notice.slide + SHARE * notice.slide).min(AWAY);
            return None;
        }

        notice.is_visible = false;
        let next = match notice.message {
            Message::Overwrite if notice.is_confirmed => Message::Saving,
            Message::Load if notice.is_confirmed => Message::Loading,
            Message::Saving => Message::Saved,
            Message::Loading if self.is_readable => Message::Loaded,
            Message::Loading => Message::Damaged,
            Message::Saved | Message::Loaded => {
                self.phase = Phase::Over;
                return Some(SaveWish::Finish);
            }
            Message::Overwrite | Message::Load | Message::Damaged => {
                self.notice = None;
                self.phase = Phase::Browse;
                return None;
            }
        };

        notice.message = next;
        self.rest = PAUSE;
        self.phase = Phase::Show;
        None
    }
}
