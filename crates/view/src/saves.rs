use perihelion_game::{
    Button, Errand, Face, Game, GameData, Message, Notice, Phase, SLOT_COUNT, SaveScreen, Slot,
    Summary, file_number,
};
use perihelion_graphics::{
    Backdrop, Command, Fade, List, Object, Picture, Plane, SpriteSheet, Window,
};

use crate::{
    Shot, ViewError, file_label::label, panel::paint, sky::UPPER, stage::load, station::Station,
};

const FRAME_PRIORITY: u8 = 0;
const LIST_PRIORITY: u8 = 2;
/// Column of the list in which entries start.
const LEFT: i32 = 2;
const FRAME_BANK: u8 = 0;
const LOWER_ROW: i32 = 32;

/// Draws the list of saves.
#[derive(Debug)]
pub struct SavesView {
    frame: Backdrop,
    list: Backdrop,
    signs: SpriteSheet,
    station: Station,
}

impl SavesView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/S000OBJ.obd";

        Ok(Self {
            frame: load(data, "S000BG1")?,
            list: load(data, "S000BG2")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            station: Station::default(),
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        saves: &SaveScreen,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, game, saves, layer)?;
        let scene = self.station.record(&game.world, commands, layer);

        Ok(Shot::new(scene, self.picture(saves, layer)))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        saves: &SaveScreen,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        self.station
            .commands(data, &game.world, saves.station, saves.passes, layer)
    }

    fn picture(&self, saves: &SaveScreen, layer: usize) -> Picture {
        let mut picture = Picture::default();
        let mut frame = self.frame(saves);

        if layer != UPPER {
            frame.scroll[1] = LOWER_ROW * 8;
            picture.planes.push((self.list(saves), Fade::default()));
            picture.object_tiles.clone_from(&self.signs.tiles);
            picture.objects = self.signs(saves);
            picture.object_palette.load(0, &self.signs.palette);
        }
        picture.planes.push((frame, Fade::default()));

        let palette = &mut picture.plane_palette;
        palette.load(FRAME_BANK, &self.frame.palette);
        palette.load(self.list_bank(), &self.list.palette);
        picture
    }

    /// Returns the bank after those of the frame, where the colours of the list are.
    fn list_bank(&self) -> u8 {
        const BANK_SIZE: usize = 16;

        u8::try_from(self.frame.palette.len().div_ceil(BANK_SIZE)).unwrap_or_default()
    }

    /// Writes the title and the buttons.
    fn frame(&self, saves: &SaveScreen) -> Plane {
        const BACK: [i32; 3] = [0, 1, 8];

        let mut plane = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        let [title, heading, action] = match saves.errand {
            Errand::Save => [0xf, 0xb, 2],
            Errand::Load | Errand::LoadAtTitle => [0x10, 0xc, 5],
        };
        let look = |[ready, pressed, off]: [i32; 3], button: Button| match button.face {
            Face::Ready => (ready, button.age),
            Face::Pressed => (pressed, button.age),
            Face::Off => (off, button.age),
        };

        for ((animation, age), row) in [
            ((heading, 0), LOWER_ROW),
            (look(BACK, saves.back), LOWER_ROW),
            (
                look([action, action + 1, action + 2], saves.action),
                LOWER_ROW,
            ),
            ((title, 0), 0),
        ] {
            paint(&self.frame, &mut plane, animation, age, [0, row]);
        }

        plane
    }

    /// Writes the saves that are in view.
    fn list(&self, saves: &SaveScreen) -> Plane {
        const TOP: i32 = 4;
        const HEIGHT: i32 = 9;

        let mut plane = self.list.plane(LIST_PRIORITY, self.list_bank());
        let (rows, scroll) = saves.rows();
        plane.scroll[1] = scroll;
        plane.list = Some(List {
            passed: saves.scroller.position - scroll,
            start: 0,
        });
        plane.window = Some(Window::Within([16..240, 32..168]));

        for (number, y) in rows.into_iter().zip((TOP..).step_by(HEIGHT as usize)) {
            self.entry(&mut plane, saves, number, y);
        }
        plane
    }

    /// Writes one of the saves.
    fn entry(&self, plane: &mut Plane, saves: &SaveScreen, number: usize, y: i32) {
        if number < SLOT_COUNT {
            self.numbered_entry(plane, saves, number, number, y);
            return;
        }

        // The original only has tabs for the slots on its card.
        self.numbered_entry(plane, saves, number, 0, y);
        let corner = [LEFT as usize, usize::try_from(y).unwrap_or_default()];
        label(plane, file_number(number), corner);
    }

    /// Writes one of the saves, with the tab of a slot on the card.
    fn numbered_entry(
        &self,
        plane: &mut Plane,
        saves: &SaveScreen,
        number: usize,
        tab: usize,
        y: i32,
    ) {
        const SEALED: i32 = 0x4e4;
        const NUMBERS: i32 = 0x1e;

        let slot = saves.slots[number];
        let is_selected = saves.selected == Some(number);
        let dim = i32::from(!is_selected);
        let row = i32::try_from(tab).unwrap_or_default() * 2;
        let mut show = |animation: i32, at: [i32; 2]| paint(&self.list, plane, animation, 0, at);

        if saves.is_sealed(slot) {
            show(SEALED + row, [LEFT, y]);
            show(SEALED + row + 1, [LEFT, y]);
            return;
        }

        let panels = match slot {
            Slot::Empty => [0x2a, 0x2b].map(|panel| panel + 2 * dim),
            Slot::Damaged => [0x2e, 0x2f].map(|panel| panel + 2 * dim),
            Slot::Filled(Summary { kind, .. }) => [0x16 + dim, 0x18 + kind.wrapping_mul(2) + dim],
        };
        for panel in panels {
            show(panel, [LEFT, y]);
        }
        show(NUMBERS + row + dim, [LEFT, y]);

        if let Slot::Filled(summary) = slot {
            describe(&mut show, summary, is_selected, y);
        }
    }

    /// Returns the knob of the list, and what covers the list.
    fn signs(&self, saves: &SaveScreen) -> Vec<Object> {
        const KNOB: usize = 0;
        const KNOB_LEFT: i32 = 240;

        let notice = saves.notice.filter(|notice| notice.is_visible);
        let parts = notice.map(parts).unwrap_or_default();
        let place = match notice {
            // It was put in its place before it was told to leave.
            Some(notice) if saves.phase == Phase::Hide && notice.leaving.is_none() => 0,
            Some(notice) => offset(notice),
            None => 0,
        };

        parts
            .into_iter()
            .map(|(animation, age)| (animation, age, [place, 0]))
            .chain([(KNOB, 0, [KNOB_LEFT, saves.scroller.knob()])])
            .flat_map(|(animation, age, at)| self.signs.objects(animation, age, at))
            .collect()
    }
}

/// Writes how long the player took, and where that was.
fn describe(show: &mut impl FnMut(i32, [i32; 2]), summary: Summary, is_selected: bool, y: i32) {
    const LONGEST: i32 = 359_999;
    const HOURS: i32 = 0x15;
    const MINUTES: i32 = 0x18;
    const SECONDS: i32 = 0x1b;

    let [zero, chapters, places] = if is_selected {
        [1, 0x96, 0xfa]
    } else {
        [0xc, 0x32, 0x2ef]
    };
    let blank = zero - 1;
    let seconds = summary.seconds.clamp(0, LONGEST);

    for (value, x, pad) in [
        (seconds / 3600, HOURS, blank),
        (seconds / 60 % 60, MINUTES, zero),
        (seconds % 60, SECONDS, zero),
    ] {
        let tens = if value < 10 { pad } else { zero + value / 10 };
        show(tens, [x, y + 2]);
        show(zero + value % 10, [x + 1, y + 2]);
    }

    show(summary.chapter.saturating_add(chapters), [4, y + 2]);
    show(summary.place.saturating_add(places), [5, y + 5]);
}

/// Lists the animations that make up a notice, from front to back, and how old they are.
fn parts(notice: Notice) -> Vec<(usize, u32)> {
    /// Passes from one picture of a screen to the next.
    const PERIOD: u32 = 2;
    const YES: usize = 2;
    const NO: usize = 4;
    const ACCEPT: usize = 6;
    const BUSY: usize = 8;

    let age = notice.age / PERIOD;
    let press = |button: usize, is_chosen: bool| match notice.leaving {
        Some(passes) if is_chosen => (button + 1, passes / PERIOD),
        _ => (button, 0),
    };
    let text = match notice.message {
        Message::Overwrite => 0xc,
        Message::Load => 0xd,
        Message::Damaged => 0xf,
        Message::Saving => 0x10,
        Message::Loading => 0x11,
        Message::Saved => 0x12,
        Message::Loaded => 0x13,
    };

    match notice.message {
        Message::Overwrite | Message::Load => {
            let says_yes = notice.is_confirmed;
            vec![(text, 0), press(YES, says_yes), press(NO, !says_yes)]
        }
        Message::Damaged => vec![(text, 0), press(ACCEPT, true)],
        Message::Saving | Message::Loading => vec![(BUSY, age), (text, 0)],
        Message::Saved | Message::Loaded => vec![(text, 0)],
    }
}

/// Returns how far a notice is to the right of its place.
fn offset(notice: Notice) -> i32 {
    let asks = matches!(notice.message, Message::Overwrite | Message::Load);
    let distance = notice.slide as i32;

    if asks && notice.leaving.is_some() && notice.is_confirmed {
        -distance
    } else {
        distance
    }
}
