use serde::{Deserialize, Serialize};

use crate::{Buttons, Input};

/// How a list moves, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Track {
    /// How far the list can move.
    pub length: i32,
    /// How far its knob can move.
    pub span: i32,
    /// Height of the part of the knob that the player can hold.
    pub grip: i32,
    /// Where the list and its bar start on the screen.
    pub top: i32,
    /// Where the bar ends on the screen.
    pub bottom: i32,
    /// How far the list moves in each pass while a button is held.
    pub step: i32,
    /// Height of a row.
    pub row: i32,
}

/// A list that the player moves with the knob beside it, with buttons, or with the
/// wheel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Scroller {
    /// How far the list has moved.
    pub position: i32,
    /// Where it moves to.
    pub target: f32,
    /// Height at which the player holds the knob.
    held_at: Option<i32>,
    track: Track,
}

impl Scroller {
    /// Creates a list that is at its start, and moves to a place.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    pub(crate) const fn new(track: Track, target: i32) -> Self {
        Self {
            position: 0,
            target: target as f32,
            held_at: None,
            track,
        }
    }

    /// Changes how far the list can move.
    pub(crate) const fn stretch(&mut self, length: i32) {
        self.track.length = length;
    }

    /// Puts the list back to its start.
    pub(crate) const fn reset(&mut self) {
        self.position = 0;
        self.target = 0.0;
    }

    /// Tells whether the player holds the knob.
    pub const fn is_dragged(&self) -> bool {
        self.held_at.is_some()
    }

    /// Tells whether the list is too short to move.
    pub const fn is_fixed(&self) -> bool {
        self.track.length == 0
    }

    /// Returns where the knob is on the screen.
    pub const fn knob(&self) -> i32 {
        if self.is_fixed() {
            return self.track.top;
        }
        self.track.top + self.position * self.track.span / self.track.length
    }

    /// Moves the list as the player drags its knob, touches the bar, holds a button, or turns
    /// the wheel.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    pub(crate) fn scroll(&mut self, input: Input) {
        const KNOB_CENTRE: i32 = 12;
        const SLACK: i32 = 2;

        let Track {
            length,
            span,
            grip,
            top,
            bottom,
            step,
            row,
        } = self.track;
        let scale = |distance: i32| (distance * length) as f32 / span as f32;
        let on_bar = |[x, y]: &[i32; 2]| (0xf1..0x100).contains(x) && (top + 1..bottom).contains(y);

        match (self.held_at, input.touch) {
            (Some(last), Some([_, y])) => {
                self.target += scale(y - last);
                self.held_at = Some(y);
            }
            (Some(_), None) => self.held_at = None,
            (None, touch) => {
                if let Some([_, y]) = touch.filter(on_bar).filter(|_| !self.is_fixed()) {
                    let knob = self.knob();
                    if input
                        .tap
                        .is_some_and(|[_, tap]| (1..grip).contains(&(tap - knob)))
                    {
                        self.held_at = Some(y);
                    } else {
                        self.target += scale(y - knob - KNOB_CENTRE);
                    }
                }
            }
        }

        if input.held.any(Buttons::UP) {
            self.target -= step as f32;
        }
        if input.held.any(Buttons::DOWN) {
            self.target += step as f32;
        }
        if input.wheel.rows != 0 {
            // From an end, the list moves by whole rows too.
            self.target = self.target.clamp(0.0, length as f32);
            self.target += (input.wheel.rows * row) as f32;
        }
        self.target = self.target.clamp(-SLACK as f32, (length + SLACK) as f32);

        self.position += (self.target as i32 - self.position) >> 1;
        self.position = self.position.clamp(0, length);
    }
}
