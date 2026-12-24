//! The commands of a track.

use crate::note::{Note, Slide, Wobble, Wobbles};

const DEPTH: usize = 3;
/// The value that leaves a setting to the instrument.
const FROM_TIMBRE: u8 = 0xff;

/// A place to go back to.
#[derive(Debug, Clone, Copy, Default)]
struct Mark {
    position: usize,
    /// Rounds that are left, or zero for rounds without end.
    rounds: u8,
}

/// Where a command takes an argument from instead of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Random,
    Variable,
}

/// The kinds of arguments, by how they are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Width {
    Byte,
    Short,
    Variable,
}

/// How loudly and where a track plays, and how its notes behave.
#[derive(Debug, Clone)]
pub(crate) struct Track {
    position: usize,
    marks: [Mark; DEPTH],
    depth: usize,
    wait: i32,
    /// Whether the track waits until its notes have ended.
    waits_for_notes: bool,
    /// Whether the track waits for the length of each note.
    waits_after_notes: bool,
    holds: bool,

    pub channels: u16,
    pub instrument: u16,
    pub priority: u8,
    pub volume: u8,
    pub expression: u8,
    pub pan: i32,
    pub bend: i8,
    pub bend_range: u8,
    pub transpose: i8,
    pub is_muted: bool,
    pub is_tied: bool,
    pub attack: u8,
    pub decay: u8,
    pub sustain: u8,
    pub release: u8,
    pub wobble: Wobble,
    slides: bool,
    slide_from: u8,
    slide_time: u8,
    slide_pitch: i16,
    /// Channels of the notes that belong to the track, latest first.
    pub notes: Vec<usize>,
}

/// What all tracks of a piece share.
#[derive(Debug, Clone)]
pub(crate) struct Shared {
    pub volume: u8,
    pub tempo: u16,
    pub variables: [i16; 32],
    pub random: Random,
}

/// The generator of the original.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Random(pub u32);

/// What a track asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Order {
    /// Plays a note.
    Note { key: u8, velocity: u8, length: i32 },
    /// Starts another track.
    Open { track: usize, position: usize },
    /// Lets the notes of this track fade away.
    Release,
    /// Lets the notes of this track fade away as fast as possible.
    Cut,
    /// The track has ended.
    End,
}

impl Random {
    pub fn next(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) as i32
    }
}

impl Track {
    pub fn new(position: usize) -> Self {
        Self {
            position,
            marks: [Mark::default(); DEPTH],
            depth: 0,
            wait: 0,
            waits_for_notes: false,
            waits_after_notes: true,
            holds: true,
            channels: 0xffff,
            instrument: 0,
            priority: 64,
            volume: 127,
            expression: 127,
            pan: 0,
            bend: 0,
            bend_range: 2,
            transpose: 0,
            is_muted: false,
            is_tied: false,
            attack: FROM_TIMBRE,
            decay: FROM_TIMBRE,
            sustain: FROM_TIMBRE,
            release: FROM_TIMBRE,
            wobble: Wobble::default(),
            slides: false,
            slide_from: 60,
            slide_time: 0,
            slide_pitch: 0,
            notes: Vec::new(),
        }
    }

    /// Lets one tick pass, and reports whether the track has commands to run now.
    pub fn tick(&mut self) -> bool {
        if self.waits_for_notes {
            if !self.notes.is_empty() {
                return false;
            }
            self.waits_for_notes = false;
        }

        self.wait = (self.wait - 1).max(0);
        self.is_ready()
    }

    /// Reports whether the next command can run without waiting.
    pub const fn is_ready(&self) -> bool {
        self.wait == 0 && !self.waits_for_notes
    }

    /// Lets the track run from another place.
    pub const fn open(&mut self, position: usize) {
        self.position = position;
    }

    /// Applies the settings of the track to a note that starts, or that goes on as another.
    pub fn shape(&self, note: &mut Note, key: u8, velocity: u8, length: i32) {
        note.key = key;
        note.velocity = velocity;
        note.slide = self.slide(key, length);

        if self.attack != FROM_TIMBRE {
            note.set_attack(self.attack);
        }
        if self.decay != FROM_TIMBRE {
            note.set_decay(self.decay);
        }
        if self.sustain != FROM_TIMBRE {
            note.set_sustain(self.sustain);
        }
        if self.release != FROM_TIMBRE {
            note.set_release(self.release);
        }
    }

    fn slide(&self, key: u8, length: i32) -> Slide {
        let mut pitch = i32::from(self.slide_pitch);
        if self.slides {
            pitch += (i32::from(self.slide_from) - i32::from(key)) * 64;
        }

        let time = i32::from(self.slide_time);
        Slide {
            pitch,
            length: match time {
                0 => length,
                _ => (pitch.abs() * time * time) >> 11,
            },
            follows_notes: time == 0,
            passed: 0,
        }
    }

    /// Remembers the key that the next note may slide from.
    pub const fn follow(&mut self, key: u8) {
        self.slide_from = key;
    }

    /// Runs the next command.
    pub fn run(&mut self, commands: &[u8], shared: &mut Shared) -> Option<Order> {
        let mut command = self.byte(commands);
        let mut runs = true;
        let mut origin = None;
        if command == 0xa2 {
            command = self.byte(commands);
            runs = self.holds;
        }
        if command == 0xa0 || command == 0xa1 {
            origin = Some(if command == 0xa0 {
                Origin::Random
            } else {
                Origin::Variable
            });
            command = self.byte(commands);
        }

        if command < 0x80 {
            let velocity = self.byte(commands);
            let length = self.argument(commands, origin.ok_or(Width::Variable), shared);
            if !runs {
                return None;
            }

            let key = (i32::from(command) + i32::from(self.transpose)).clamp(0, 127) as u8;
            if self.waits_after_notes {
                self.wait = length;
                self.waits_for_notes = length == 0;
            }
            return Some(Order::Note {
                key,
                velocity,
                length,
            });
        }

        match command {
            0x80..=0x8f => {
                let value = self.argument(commands, origin.ok_or(Width::Variable), shared);
                match command {
                    0x80 if runs => self.wait = value,
                    0x81 if runs && value < 0x10000 => self.instrument = value as u16,
                    _ => {}
                }
                None
            }
            0x90..=0x9f => self.jump(command, commands, runs),
            0xb0..=0xbf => {
                let variable = usize::from(self.byte(commands));
                let value = self.argument(commands, origin.ok_or(Width::Short), shared);
                if runs {
                    self.calculate(command, variable, value, shared);
                }
                None
            }
            0xc0..=0xdf => {
                let value = self.argument(commands, origin.ok_or(Width::Byte), shared) as u8;
                if runs {
                    self.set(command, value, shared)
                } else {
                    None
                }
            }
            0xe0..=0xef => {
                let value = self.argument(commands, origin.ok_or(Width::Short), shared) as i16;
                match command {
                    0xe0 if runs => self.wobble.delay = value.cast_unsigned(),
                    0xe1 if runs => shared.tempo = value.cast_unsigned(),
                    0xe3 if runs => self.slide_pitch = value,
                    _ => {}
                }
                None
            }
            0xfc if runs => {
                self.repeat();
                None
            }
            0xfd if runs => {
                self.go_back();
                None
            }
            0xff if runs => Some(Order::End),
            _ => None,
        }
    }

    fn jump(&mut self, command: u8, commands: &[u8], runs: bool) -> Option<Order> {
        match command {
            0x93 => {
                let track = usize::from(self.byte(commands));
                let position = self.place(commands);
                runs.then_some(Order::Open { track, position })
            }
            0x94 => {
                let position = self.place(commands);
                if runs {
                    self.position = position;
                }
                None
            }
            0x95 => {
                let position = self.place(commands);
                if runs && self.depth < DEPTH {
                    self.mark(0);
                    self.position = position;
                }
                None
            }
            _ => None,
        }
    }

    fn set(&mut self, command: u8, value: u8, shared: &mut Shared) -> Option<Order> {
        match command {
            0xc0 => self.pan = i32::from(value) - 64,
            0xc1 => self.volume = value,
            0xc2 => shared.volume = value,
            0xc3 => self.transpose = value.cast_signed(),
            0xc4 => self.bend = value.cast_signed(),
            0xc5 => self.bend_range = value,
            0xc6 => self.priority = value,
            0xc7 => self.waits_after_notes = value & 1 != 0,
            0xc8 => {
                self.is_tied = value & 1 != 0;
                return Some(Order::Release);
            }
            0xc9 => {
                self.slide_from = value.wrapping_add_signed(self.transpose);
                self.slides = true;
            }
            0xca => self.wobble.depth = value,
            0xcb => self.wobble.speed = value,
            0xcc => {
                self.wobble.target = match value {
                    0 => Wobbles::Pitch,
                    1 => Wobbles::Loudness,
                    2 => Wobbles::Pan,
                    _ => Wobbles::Nothing,
                }
            }
            0xcd => self.wobble.range = value,
            0xce => self.slides = value & 1 != 0,
            0xcf => self.slide_time = value,
            0xd0 => self.attack = value,
            0xd1 => self.decay = value,
            0xd2 => self.sustain = value,
            0xd3 => self.release = value,
            0xd4 if self.depth < DEPTH => self.mark(value),
            0xd5 => self.expression = value,
            0xd7 => {
                self.is_muted = value != 0;
                return match value {
                    2 => Some(Order::Release),
                    3 => Some(Order::Cut),
                    _ => None,
                };
            }
            _ => {}
        }

        None
    }

    fn calculate(&mut self, command: u8, variable: usize, value: i32, shared: &mut Shared) {
        let Some(&old) = shared.variables.get(variable) else {
            return;
        };
        let old = i32::from(old);

        let new = match command {
            0xb0 => value,
            0xb1 => old + value,
            0xb2 => old - value,
            0xb3 => old.wrapping_mul(value),
            0xb4 if value != 0 => old / value,
            0xb5 if value >= 0 => old.checked_shl(value as u32).unwrap_or(0),
            0xb5 => old >> value.unsigned_abs().min(31),
            0xb6 => {
                let random = (shared.random.next() * (value.abs() + 1)) >> 16;
                if value < 0 { -random } else { random }
            }
            _ => {
                self.holds = match command {
                    0xb8 => old == value,
                    0xb9 => old >= value,
                    0xba => old > value,
                    0xbb => old <= value,
                    0xbc => old < value,
                    0xbd => old != value,
                    _ => return,
                };
                return;
            }
        };
        shared.variables[variable] = new as i16;
    }

    fn mark(&mut self, rounds: u8) {
        self.marks[self.depth] = Mark {
            position: self.position,
            rounds,
        };
        self.depth += 1;
    }

    fn repeat(&mut self) {
        let Some(last) = self.depth.checked_sub(1) else {
            return;
        };
        let mark = &mut self.marks[last];

        if mark.rounds == 1 {
            self.depth = last;
            return;
        }
        mark.rounds = mark.rounds.saturating_sub(1);
        self.position = mark.position;
    }

    fn go_back(&mut self) {
        let Some(last) = self.depth.checked_sub(1) else {
            return;
        };
        self.depth = last;
        self.position = self.marks[last].position;
    }

    fn argument(
        &mut self,
        commands: &[u8],
        origin: Result<Origin, Width>,
        shared: &mut Shared,
    ) -> i32 {
        match origin {
            Ok(Origin::Random) => {
                let low = self.short(commands);
                let high = self.short(commands);
                low + ((shared.random.next() * (high - low + 1)) >> 16)
            }
            Ok(Origin::Variable) => {
                let variable = usize::from(self.byte(commands));
                shared
                    .variables
                    .get(variable)
                    .copied()
                    .unwrap_or_default()
                    .into()
            }
            Err(Width::Byte) => self.byte(commands).into(),
            Err(Width::Short) => self.short(commands),
            Err(Width::Variable) => {
                let mut value = 0;
                loop {
                    let byte = self.byte(commands);
                    value = value << 7 | i32::from(byte & 0x7f);
                    if byte & 0x80 == 0 {
                        return value;
                    }
                }
            }
        }
    }

    fn byte(&mut self, commands: &[u8]) -> u8 {
        // Past the end, a track finds the command that ends it.
        let byte = commands.get(self.position).copied();
        self.position += 1;
        byte.unwrap_or(0xff)
    }

    fn short(&mut self, commands: &[u8]) -> i32 {
        i16::from_le_bytes([self.byte(commands), self.byte(commands)]).into()
    }

    fn place(&mut self, commands: &[u8]) -> usize {
        let bytes = [(); 3].map(|()| self.byte(commands));
        usize::from(bytes[0]) | usize::from(bytes[1]) << 8 | usize::from(bytes[2]) << 16
    }
}
