use perihelion_film::{BLOCK_SAMPLES, Film, Header};
use serde::{Deserialize, Serialize};

use crate::{Buttons, Choice, GameData, Input};

/// A film over the whole of the upper screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reel {
    /// The one that plays before the title screen, and when nobody touches that.
    Opening,
    /// The one after the story.
    Ending,
    /// The logo of PlatinumGames.
    PlatinumGames,
    /// The logo of Nude Maker.
    NudeMaker,
}

impl Reel {
    /// Returns the path of its file in the ROM.
    pub fn path(self) -> String {
        format!("/data/Movie/{}.mo", self.name())
    }

    /// Returns the name of its file.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Opening => "OPT001",
            Self::Ending => "EDD001",
            Self::PlatinumGames => "pglogo",
            Self::NudeMaker => "nmlogo",
        }
    }

    /// Tells whether the lower screen is white meanwhile, and not black.
    pub const fn is_bright(self) -> bool {
        matches!(self, Self::PlatinumGames | Self::NudeMaker)
    }

    /// Tells whether the player can go on before its end.
    pub const fn can_be_skipped(self) -> bool {
        !matches!(self, Self::Ending)
    }
}

/// Cycles of the processor in a second.
const CLOCK: u64 = 33_513_982;

/// The scene that shows a film.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Movie {
    /// The film.
    pub reel: Reel,
    /// Passes since the scene opened.
    pub passes: u32,
    /// Whether the film has sound.
    pub has_sound: bool,
    /// Rounds of the loop that shows a picture each. With sound, the first ones only read ahead.
    rounds: u32,
    /// Pictures in the film.
    length: u32,
    /// Pictures in a second, with 24 bits after the point.
    rate: u32,
    /// Rounds without a picture, which let the pictures keep up with the sound.
    dropped: Vec<u32>,
}

/// Rounds that only read ahead before a film with sound, and that only wait at the end.
const SPARE_ROUNDS: u32 = 5;

impl Movie {
    /// Opens the scene.
    pub(crate) fn open(data: &GameData, reel: Reel) -> Self {
        let file = data.file(&reel.path()).unwrap_or_default();
        let header = Film::header(file).unwrap_or_default();

        Self {
            reel,
            passes: 0,
            has_sound: header.sound.is_some(),
            rounds: 0,
            length: header.length,
            rate: header.rate,
            dropped: dropped_rounds(&header),
        }
    }

    /// Returns the number of the picture that shows.
    pub fn picture(&self) -> u32 {
        let picture = self.rounds.saturating_sub(1 + self.lead());
        picture.min(self.length.saturating_sub(1))
    }

    /// Lets a picture of the screen pass, and returns how many rounds this takes.
    pub(crate) fn pass(&mut self) -> u32 {
        /// Cycles of the processor in a picture of the screen.
        const CYCLES: u64 = 560_190;

        let time = u64::from(self.passes) * CYCLES * u64::from(self.rate);
        let shown = (time / (CLOCK << 24)) as u32 + 1 + self.lead();
        let rounds = self.dropped.iter().fold(shown, |rounds, dropped| {
            rounds + u32::from(*dropped <= rounds)
        });
        self.passes += 1;

        let new = rounds - self.rounds;
        self.rounds = rounds;
        new
    }

    /// Returns what ends the film, if anything does.
    pub(crate) fn ending(&self, input: Input) -> Option<Choice> {
        const PATIENCE: u32 = 30;

        if self.rounds > self.length + SPARE_ROUNDS {
            return Some(Choice::Wait);
        }

        let can_be_skipped = self.reel.can_be_skipped() && self.rounds > PATIENCE;
        let wants_on = input.tap.is_some() || input.pressed.any(Buttons::A.with(Buttons::START));
        (can_be_skipped && wants_on).then_some(Choice::Skip)
    }

    fn lead(&self) -> u32 {
        if self.has_sound { SPARE_ROUNDS } else { 0 }
    }
}

/// Returns the rounds that show no picture.
///
/// The sound chip plays a little faster than the film says. A round that finds little sound left
/// goes on to the next one at once, unless the one before did so too.
fn dropped_rounds(header: &Header) -> Vec<u32> {
    /// Cycles for each step of the sound chip's clock.
    const CYCLES_PER_TICK: u64 = 2;
    /// Ticks in a second, as the original counts them here.
    const TICKS: u32 = 0x00ff_b0ff;
    /// Pictures for which there has to be sound, each with a block to spare.
    const RESERVE: u64 = 3;

    let Some(sound) = &header.sound else {
        return Vec::new();
    };
    let picture_cycles = (CLOCK << 24) / u64::from(header.rate.max(1));
    let period = u64::from(TICKS / sound.rate.max(1));
    let block_cycles = period.max(1) * CYCLES_PER_TICK * BLOCK_SAMPLES as u64;

    let samples = (u64::from(sound.rate) << 24) / u64::from(header.rate.max(1));
    let least = (samples / BLOCK_SAMPLES as u64 + 1) * RESERVE;

    let mut dropped = Vec::new();
    let mut read = 0;
    // The original takes most of the time of a picture to decode the next one.
    let mut time = picture_cycles * 3 / 4;
    for (round, blocks) in (1..).zip(&sound.blocks) {
        read += *blocks as u64;
        if round <= SPARE_ROUNDS + 1 {
            continue;
        }

        let has_enough = read.saturating_sub(time / block_cycles) > least;
        if has_enough || dropped.last() == Some(&(round - 1)) {
            time += picture_cycles;
        } else {
            dropped.push(round);
        }
    }

    dropped
}
