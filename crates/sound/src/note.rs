//! A note that sounds on a channel, and how it changes while it does.

use crate::{
    bank::{Source, Timbre},
    chip::{CENTRE, Change},
    scale::{QUIETEST, SILENCE, Volume, loudness, shift_period, sine},
};

/// Loudness is finer than elsewhere while a note rises and falls.
const FINE: i32 = 7;
const START_LOUDNESS: i32 = QUIETEST << FINE;

/// Period of square waves and noise at their original pitch.
const PLAIN_PERIOD: u16 = 8006;

const FAST_ATTACKS: [u8; 19] = [
    0, 1, 5, 14, 26, 38, 51, 63, 73, 84, 92, 100, 109, 116, 123, 127, 132, 137, 143,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Attack,
    Decay,
    Sustain,
    Release,
}

/// What a wobble changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Wobbles {
    #[default]
    Pitch,
    Loudness,
    Pan,
    /// Any other number, which changes nothing.
    Nothing,
}

/// A slow, regular change.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Wobble {
    pub target: Wobbles,
    pub speed: u8,
    pub depth: u8,
    pub range: u8,
    pub delay: u16,
}

impl Default for Wobble {
    fn default() -> Self {
        Self {
            target: Wobbles::default(),
            speed: 16,
            depth: 0,
            range: 1,
            delay: 0,
        }
    }
}

/// How the track that a note belongs to changes it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Influence {
    pub loudness: i32,
    pub pitch: i32,
    pub pan: i32,
    pub wobble: Wobble,
}

/// A slide from another pitch.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Slide {
    pub pitch: i32,
    pub length: i32,
    /// Whether it moves with the notes instead of with time.
    pub follows_notes: bool,
    pub passed: i32,
}

/// A note on a channel.
#[derive(Debug, Clone)]
pub(crate) struct Note {
    source: Source,
    root: u8,
    base_pan: i32,
    pub key: u8,
    pub velocity: u8,
    pub priority: u8,
    /// Ticks that are left, or nothing if the note goes on until it is released.
    pub length: Option<u32>,
    pub slide: Slide,
    pub influence: Influence,
    /// Loudness of the whole piece, which also applies after the release.
    pub master: i32,

    attack: i32,
    decay: i32,
    sustain: u8,
    release: i32,
    stage: Stage,
    envelope: i32,
    wobble_wait: u16,
    wobble_angle: u16,

    is_started: bool,
    period: u16,
    volume: Volume,
    pan: u8,
}

impl Note {
    pub fn new(timbre: Timbre, key: u8, velocity: u8, priority: u8, length: Option<u32>) -> Self {
        let mut note = Self {
            source: timbre.source,
            root: timbre.root,
            base_pan: i32::from(timbre.pan) - i32::from(CENTRE),
            key,
            velocity,
            priority,
            length,
            slide: Slide::default(),
            influence: Influence {
                loudness: 0,
                pitch: 0,
                pan: 0,
                wobble: Wobble::default(),
            },
            master: 0,
            attack: 0,
            decay: 0,
            sustain: timbre.sustain,
            release: 0,
            stage: Stage::Attack,
            envelope: START_LOUDNESS,
            wobble_wait: 0,
            wobble_angle: 0,
            is_started: false,
            period: 0,
            volume: Volume {
                level: 127,
                shift: 0,
            },
            pan: 0,
        };
        note.set_attack(timbre.attack);
        note.set_decay(timbre.decay);
        note.set_release(timbre.release);

        note
    }

    pub fn set_attack(&mut self, attack: u8) {
        self.attack = match FAST_ATTACKS.get(usize::from(127u8.saturating_sub(attack))) {
            Some(&share) => share.into(),
            None => 255 - i32::from(attack),
        };
    }

    pub fn set_decay(&mut self, decay: u8) {
        self.decay = fall(decay);
    }

    pub fn set_sustain(&mut self, sustain: u8) {
        self.sustain = sustain;
    }

    pub fn set_release(&mut self, release: u8) {
        self.release = fall(release);
    }

    pub const fn is_released(&self) -> bool {
        matches!(self.stage, Stage::Release)
    }

    /// Lets the note fade away.
    pub fn end(&mut self) {
        self.priority = 1;
        self.stage = Stage::Release;
    }

    pub const fn volume(&self) -> Volume {
        self.volume
    }

    pub const fn is_started(&self) -> bool {
        self.is_started
    }

    /// Works out how the note sounds now, and reports what changes on the channel.
    pub fn update(&mut self, moves: bool, changes: &mut Vec<Change>) {
        let mut loudness = loudness(self.velocity) + self.move_envelope(moves);
        let mut pitch = (i32::from(self.key) - i32::from(self.root)) * 64;
        pitch += self.move_slide(moves) + self.influence.pitch;
        loudness += self.influence.loudness + self.master;

        let mut pan = 0;
        let wobble = self.move_wobble(moves);
        match self.influence.wobble.target {
            Wobbles::Pitch => pitch += wobble,
            Wobbles::Loudness if loudness > SILENCE => loudness += wobble,
            Wobbles::Pan => pan += wobble,
            Wobbles::Loudness | Wobbles::Nothing => {}
        }

        pan += self.base_pan + self.influence.pan;

        if self.is_released() && loudness <= QUIETEST {
            changes.push(Change::Stop);
            return;
        }

        self.show(
            Volume::of(loudness),
            shift_period(self.original_period(), pitch),
            (pan + i32::from(CENTRE)).clamp(0, 127) as u8,
            changes,
        );
    }

    fn show(&mut self, volume: Volume, period: u16, pan: u8, changes: &mut Vec<Change>) {
        // Square waves have eight samples, and the original keeps their pitch to that.
        let period = match self.source {
            Source::Square(_) => period & 0xfffc,
            _ => period,
        };

        if !self.is_started {
            changes.push(Change::Start {
                source: self.source.clone(),
                period,
                volume,
                pan,
            });
        } else {
            if period != self.period {
                changes.push(Change::Period(period));
            }
            if volume != self.volume {
                changes.push(Change::Volume(volume));
            }
            if pan != self.pan {
                changes.push(Change::Pan(pan));
            }
        }

        (self.is_started, self.volume, self.period, self.pan) = (true, volume, period, pan);
    }

    fn original_period(&self) -> u16 {
        match &self.source {
            Source::Wave(wave) => wave.period,
            Source::Square(_) | Source::Noise => PLAIN_PERIOD,
        }
    }

    fn move_envelope(&mut self, moves: bool) -> i32 {
        if !moves {
            return self.envelope >> FINE;
        }

        match self.stage {
            Stage::Attack => {
                self.envelope = -((-self.envelope * self.attack) >> 8);
                if self.envelope == 0 {
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let target = loudness(self.sustain) << FINE;
                self.envelope -= self.decay;
                if self.envelope <= target {
                    self.envelope = target;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => {}
            Stage::Release => self.envelope -= self.release,
        }

        self.envelope >> FINE
    }

    fn move_slide(&mut self, moves: bool) -> i32 {
        let slide = &mut self.slide;
        if slide.pitch == 0 || slide.passed >= slide.length {
            return 0;
        }

        let left = i64::from(slide.length - slide.passed);
        let pitch = i64::from(slide.pitch) * left / i64::from(slide.length);
        if moves && !slide.follows_notes {
            slide.passed += 1;
        }

        pitch as i32
    }

    fn move_wobble(&mut self, moves: bool) -> i32 {
        let wobble = self.influence.wobble;
        let is_waiting = self.wobble_wait < wobble.delay;

        let mut value = 0;
        if !is_waiting {
            let size = i32::from(wobble.depth) * i32::from(wobble.range);
            value = sine((self.wobble_angle >> 8) as u8) * size;
        }
        value = match wobble.target {
            Wobbles::Loudness => (value * 60) >> 14,
            _ => (value << 6) >> 14,
        };

        if !moves {
            return value;
        }
        if is_waiting {
            self.wobble_wait += 1;
        } else {
            let angle = u32::from(self.wobble_angle) + (u32::from(wobble.speed) << 6);
            self.wobble_angle = (angle % 0x8000) as u16;
        }

        value
    }
}

/// Returns how much the loudness falls with each step.
fn fall(speed: u8) -> i32 {
    match speed {
        127.. => 0xffff,
        126 => 0x3c00,
        50..126 => 0x1e00 / (126 - i32::from(speed)),
        _ => i32::from(speed) * 2 + 1,
    }
}
