use serde::{Deserialize, Serialize};

use crate::{
    Button, Card, Face, GameData, Input, Slot, World,
    button::hit,
    card::{AUTOMATIC_SLOT, SEALED_PLACE, SLOT_COUNT},
    scroller::{Scroller, Track},
    sounds::{Reply, Sounds},
};

const TOP: i32 = 32;
const TRACK: Track = Track {
    top: TOP,
    length: 288,
    span: 112,
    grip: 72,
    bottom: 0xa8,
    step: 4,
    row: ROW_HEIGHT,
};

/// Returns how a list of slots moves.
const fn track(slots: usize) -> Track {
    /// Rows that fit on the screen.
    const IN_VIEW: i32 = 2;
    /// How far a long list moves in each pass, so that its end is not far away.
    const LONG_STEP: i32 = 12;

    Track {
        length: (slots as i32 - IN_VIEW) * ROW_HEIGHT,
        step: if slots > SLOT_COUNT {
            LONG_STEP
        } else {
            TRACK.step
        },
        ..TRACK
    }
}

/// Height of an entry in the list.
pub(crate) const ROW_HEIGHT: i32 = 72;

/// Returns the number that the player sees for a slot of their own.
///
/// The slot for the game itself is between those on the card and those beside it.
pub const fn file_number(slot: usize) -> usize {
    if slot < AUTOMATIC_SLOT {
        slot + 1
    } else {
        slot
    }
}

/// Why the player goes to the list of saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    /// To save.
    Save,
    /// To load instead of going on at a space port.
    Load,
    /// To load instead of starting a new game.
    LoadAtTitle,
}

/// What a notice says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveScreen {
    /// Why the player is here.
    pub errand: Errand,
    /// What is in the slots that are in the list.
    pub slots: Vec<Slot>,
    /// Number of the slot that is chosen.
    pub selected: Option<usize>,
    /// How far the list has moved.
    pub scroller: Scroller,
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
    /// Looks at what is in the slots of a card.
    pub(crate) fn look_up(&mut self, card: &Card) {
        for (slot, now) in self.slots.iter_mut().zip(card.slots()) {
            *slot = now;
        }
    }

    /// Opens the list.
    pub(crate) fn open(world: &World, must_save: bool) -> Self {
        let button = Button {
            face: Face::Off,
            age: u32::MAX,
        };

        let mut slots = world.card.slots();
        if !world.has_more_slots {
            slots.truncate(SLOT_COUNT);
        }

        Self {
            errand: world.errand,
            selected: (world.errand == Errand::Save).then_some(0),
            scroller: Scroller::new(track(slots.len()), 0),
            slots,
            back: button,
            action: button,
            phase: Phase::Browse,
            notice: None,
            station: world.site.orbit.station,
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
            return slot != AUTOMATIC_SLOT && slot < self.slots.len();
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

    /// Lists the slots that are in view, and how far the first is out of it.
    pub const fn rows(&self) -> ([usize; 3], i32) {
        let first = (self.scroller.position / ROW_HEIGHT) as usize;
        let rows = [
            self.slot_at(first),
            self.slot_at(first + 1),
            self.slot_at(first + 2),
        ];
        (rows, self.scroller.position % ROW_HEIGHT)
    }

    /// Lists the slots from top to bottom.
    pub(crate) fn order(&self) -> impl Iterator<Item = usize> {
        (0..self.slots.len()).map(|row| self.slot_at(row))
    }

    /// Returns the slot in a row, where those after the last start again. The slot for the game itself is the last.
    const fn slot_at(&self, row: usize) -> usize {
        let row = row % self.slots.len();

        if row == self.slots.len() - 1 {
            AUTOMATIC_SLOT
        } else if row < AUTOMATIC_SLOT {
            row
        } else {
            row + 1
        }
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
        sounds: &mut Sounds,
    ) -> Option<SaveWish> {
        self.passes += 1;
        self.busy = self.busy.saturating_add(1);
        if self.phase != Phase::Browse {
            self.back.wait();
            self.action.wait();
        }

        match self.phase {
            Phase::Browse => self.browse(data, input, is_open, sounds),
            Phase::Start => self.start(),
            Phase::Show => {
                let touch = input.touch.filter(|_| is_open);
                let touched = touch.map_or(0, |touch| hit(data, "S000", 1, touch));
                self.show(touched, delay, sounds)
            }
            Phase::Hide => self.hide(),
            Phase::Over => None,
        }
    }

    fn browse(
        &mut self,
        data: &GameData,
        input: Input,
        is_open: bool,
        sounds: &mut Sounds,
    ) -> Option<SaveWish> {
        const BACK: u8 = 3;
        const ACTION: u8 = 4;
        const STEADY: u32 = 5;
        const STEADY_LOAD: u32 = 11;

        let tap = input.tap.filter(|_| is_open);
        let touched = tap.map_or(0, |tap| hit(data, "S000", 0, tap));
        self.scroller.scroll(input);
        self.select(input, sounds);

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

        if goes_back {
            sounds.reply(Reply::Return);
        }
        if acts {
            sounds.reply(Reply::Decide);
            self.phase = Phase::Start;
        }
        if goes_back && self.errand != Errand::LoadAtTitle {
            self.phase = Phase::Over;
        }
        goes_back.then_some(SaveWish::Back)
    }

    fn select(&mut self, input: Input, sounds: &mut Sounds) {
        let slot = input
            .tap
            .filter(|[x, y]| (0x11..0xf0).contains(x) && (0x21..0xa8).contains(y))
            .and_then(|[_, y]| {
                usize::try_from((self.scroller.position + y - TOP) / ROW_HEIGHT).ok()
            })
            .map(|row| self.slot_at(row));

        let is_new = |slot: &usize| self.is_open(*slot) && self.selected != Some(*slot);
        if let Some(slot) = slot.filter(is_new) {
            self.selected = Some(slot);
            sounds.reply(Reply::Press);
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
    fn show(&mut self, touched: u8, delay: u32, sounds: &mut Sounds) -> Option<SaveWish> {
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

        let answer = match (notice.message, touched) {
            (Message::Overwrite | Message::Load, YES) | (Message::Damaged, ACCEPT) => {
                Some(Reply::Choose)
            }
            (Message::Overwrite | Message::Load, NO) => Some(Reply::Press),
            _ => None,
        };
        if let Some(answer) = answer {
            sounds.reply(answer);
        }

        let mut wish = None;
        let is_over = match notice.message {
            Message::Overwrite | Message::Load if touched == YES => {
                notice.is_confirmed = true;
                if notice.message == Message::Overwrite {
                    wish = self.selected.map(SaveWish::Save);
                }
                self.use_card();
                true
            }
            Message::Overwrite | Message::Load => touched == NO,
            Message::Damaged => touched == ACCEPT,
            Message::Saving | Message::Loading => {
                // The original finds out step by step whether everything has worked.
                let needed = if self.is_readable { 3 } else { 2 };
                self.polls += 1;
                if notice.message == Message::Loading && self.polls == 1 {
                    wish = self.selected.map(SaveWish::Load);
                }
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
