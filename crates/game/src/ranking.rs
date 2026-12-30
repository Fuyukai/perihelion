use perihelion_script::{ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{
    Button, Buttons, Choice, Face, GameData, Input, World, button::hit, sorting::sort,
    sounds::Reply,
};

/// How many fleets have a place in the ranking.
const PLACE_COUNT: usize = 100;
const ROW_HEIGHT: i32 = 16;

/// A fleet in the ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedFleet {
    /// The row in the table of fleets. The player's is 0.
    pub row: i32,
    /// The place in the ranking, which fleets with the same fame share.
    pub rank: i32,
    /// How well known the fleet is, or -1 if it is out of the running.
    pub fame: i32,
}

/// The buttons on the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankingButtons {
    /// Goes to the start of the list.
    pub top: Button,
    /// Goes to the player's fleet.
    pub player: Button,
    /// Leaves.
    pub close: Button,
    /// Moves the list up while it is held.
    pub up: Button,
    /// Moves the list down while it is held.
    pub down: Button,
}

/// The ranking of the most famous fleets (RANKING).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ranking {
    /// The fleets in the list, from the most famous one on.
    pub fleets: Vec<RankedFleet>,
    /// Which of them is the player's.
    pub player: usize,
    /// The place of the player's fleet if it is not among the best, and stands below them.
    pub distant_rank: Option<i32>,
    /// How far the list has moved.
    pub position: i32,
    /// Where it moves to.
    pub target: i32,
    /// The buttons.
    pub buttons: RankingButtons,
    /// Passes so far.
    pub passes: u32,
}

impl Ranking {
    /// Opens the ranking, and notes the player's place for scripts.
    pub(crate) fn open(data: &GameData, world: &World, script: &mut ScriptState) -> Self {
        const PLAYER: i32 = 0;
        const PLACE: usize = 430;
        const UNPLACED: i32 = 200;
        const DISTANT_RANK: usize = 1348;

        let mut fleets = rank(data, world);
        let player = fleets.iter().position(|fleet| fleet.row == PLAYER);
        let player = player.unwrap_or_default();
        let is_placed = player < PLACE_COUNT;

        let place = i32::try_from(player + 1).unwrap_or(UNPLACED);
        script.set(PLACE, if is_placed { place } else { UNPLACED });

        fleets.truncate(PLACE_COUNT + usize::from(!is_placed));
        let player = player.min(PLACE_COUNT);
        let button = Button {
            face: Face::Ready,
            age: u32::MAX,
        };

        Self {
            fleets,
            player,
            distant_rank: (!is_placed).then(|| script.variables[DISTANT_RANK].value.into()),
            position: 0,
            target: Self::place_of(player),
            buttons: RankingButtons {
                top: button,
                player: button,
                close: button,
                up: button,
                down: button,
            },
            passes: 0,
        }
    }

    /// Tells whether nothing moves.
    pub(crate) fn is_still(&self) -> bool {
        self.next_position() == self.position
    }

    /// Returns where the list is after the next step.
    fn next_position(&self) -> i32 {
        let step = (self.target - self.position) >> 2;
        (self.position + step).clamp(0, self.length())
    }

    /// Returns where the list is when a fleet is in the middle.
    fn place_of(index: usize) -> i32 {
        const ABOVE: i32 = 3;

        let index = i32::try_from(index).unwrap_or(i32::MAX);
        (index - ABOVE) * ROW_HEIGHT
    }

    /// Returns how far the list can move.
    fn length(&self) -> i32 {
        const IN_VIEW: i32 = 7;
        /// The line above a fleet that is not among the best.
        const LINE_HEIGHT: i32 = 8;

        let count = i32::try_from(self.fleets.len()).unwrap_or(i32::MAX);
        let length = (count - IN_VIEW) * ROW_HEIGHT;
        if self.distant_rank.is_some() {
            length + LINE_HEIGHT
        } else {
            length
        }
    }

    /// Goes through one pass of the main loop, and returns what the player does, and how that
    /// sounds.
    ///
    /// The lower screen only reacts to touches while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        input: Input,
        is_open: bool,
        lower: bool,
    ) -> (Option<Choice>, Option<Reply>) {
        const TOP: u8 = 1;
        const PLAYER: u8 = 2;
        const CLOSE: u8 = 3;
        const UP: u8 = 4;
        const DOWN: u8 = 5;
        const STEADY: u32 = 5;
        const STEADY_OFF: u32 = 2;
        const BEFORE_START: i32 = -10;
        const ARROW_STEP: i32 = 4;
        const BUTTON_STEP: i32 = 2;

        self.passes += 1;
        let part = |point: Option<[i32; 2]>| {
            let point = point.filter(|_| is_open);
            point.map_or(0, |point| hit(data, "B000", 0, point))
        };
        let tapped = part(input.tap);
        let held = part(input.touch);

        let face = |is_pressed: bool| {
            if is_pressed {
                Face::Pressed
            } else {
                Face::Ready
            }
        };
        let buttons = &mut self.buttons;
        buttons.top.show(face(tapped == TOP), STEADY);
        buttons.player.show(face(tapped == PLAYER), STEADY);
        buttons.close.show(face(tapped == CLOSE), STEADY);

        match tapped {
            TOP => self.target = BEFORE_START,
            PLAYER => self.target = Self::place_of(self.player),
            _ => {}
        }

        let [is_first, is_last] = [self.position == 0, self.position == self.length()];
        for (button, number, is_off, step) in [
            (&mut self.buttons.up, UP, is_first, -ARROW_STEP),
            (&mut self.buttons.down, DOWN, is_last, ARROW_STEP),
        ] {
            let steady = match button.face {
                Face::Off => STEADY_OFF,
                Face::Ready | Face::Pressed => STEADY,
            };
            if is_off {
                button.show(Face::Off, steady);
                continue;
            }

            button.show(face(held == number), steady);
            if held == number {
                self.target += step;
            }
        }

        if input.held.any(Buttons::UP) {
            self.target -= BUTTON_STEP;
        }
        if input.held.any(Buttons::DOWN) {
            self.target += BUTTON_STEP;
        }
        self.target += input.wheel.rows * ROW_HEIGHT;
        if !lower {
            self.scroll();
        }

        match tapped {
            TOP | PLAYER => (None, Some(Reply::Choose)),
            CLOSE => (Some(Choice::Back), Some(Reply::Decide)),
            _ => (None, None),
        }
    }

    /// Moves the list closer to its target.
    fn scroll(&mut self) {
        const SLACK: i32 = 4;

        let length = self.length();
        self.target = self.target.clamp(-SLACK, length + SLACK);
        self.position = self.next_position();
    }
}

/// Lists all fleets, from the most famous one on.
fn rank(data: &GameData, world: &World) -> Vec<RankedFleet> {
    const FLEET_COUNT: i32 = 103;
    const FAME: usize = 1399;
    /// Fleets other than the player's whose fame is 0 are out of the running.
    const OUT: i32 = -1;
    const RECORD_SIZE: usize = 12;

    let mut fames: Vec<_> = (0..FLEET_COUNT)
        .map(|row| match world.cell(data, Table::Rank, row, FAME) {
            0 if row != 0 => (-OUT, row),
            fame => (-fame, row),
        })
        .collect();
    sort::<RECORD_SIZE, _>(&mut fames);

    let mut rank = 1;
    let mut last = fames.first().map_or(0, |(fame, _)| *fame);
    fames
        .into_iter()
        .map(|(fame, row)| {
            rank += i32::from(fame != last);
            last = fame;
            RankedFleet {
                row,
                rank,
                fame: -fame,
            }
        })
        .collect()
}
