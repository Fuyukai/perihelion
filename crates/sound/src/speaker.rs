//! Turns what the game asks for into sound.

use std::{collections::HashMap, sync::Arc};

use perihelion_rom::Rom;
use serde::{Deserialize, Serialize};

use crate::{
    adx::{Recording, Stretched},
    archive::{Archive, ArchiveError, Piece},
    chip::{Change, Chip},
    driver::{Driver, PLAYERS},
    film::FilmSound,
    scale::{SILENCE, piece_loudness},
};

/// Addresses of the lists that say which piece a number stands for.
const MUSIC: u32 = 0x0206_45e4;
const EFFECTS: u32 = 0x0206_4678;
const MUSIC_COUNT: u16 = 34;
const EFFECT_COUNT: u16 = 77;

/// Collections of effects that are always in memory. Others stay silent.
const LOADED: [u16; 2] = [0, 4];
/// The collection with the effects of a melee.
const MELEE: u16 = 5;

/// Volume at which the original plays every piece that does not come from some place.
pub const PIECE_VOLUME: u8 = 42;
/// The highest volume.
const FULL_VOLUME: u8 = 127;

/// The original counts time in cycles of its processors, of which a sample lasts this many.
const CYCLES_PER_SAMPLE: u32 = 1024;
const CYCLES_PER_STEP: u32 = 2728 * 64;
const CYCLES_PER_FRAME: u32 = 560_190;

/// Something for the speaker to do.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Request {
    /// Plays music in place of what played before.
    Music(u16),
    /// Ends the music.
    StopMusic {
        /// Frames in which it fades away.
        fade: u16,
    },
    /// Plays a sound effect.
    Effect {
        /// Number of the effect.
        number: u16,
        /// How loud it is, up to 127.
        volume: u8,
    },
    /// Ends a sound effect, or all of them.
    StopEffect {
        /// The effect, unless all of them end.
        effect: Option<u16>,
        /// Frames in which it fades away.
        fade: u16,
    },
    /// Plays a recording in place of the one before.
    Recording {
        /// The name of its file.
        name: String,
    },
    /// Ends the recording.
    StopRecording,
    /// Plays the sound of a film.
    Film {
        /// The name of its file.
        name: String,
    },
    /// Ends the sound of the film.
    StopFilm,
    /// Says whether the effects of a melee can play.
    MeleeEffects(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Music,
    Effect([u16; 2]),
}

/// A piece that a player has.
#[derive(Debug, Clone)]
struct Playing {
    kind: Kind,
    player: usize,
    group: u8,
    priority: u8,
    /// Volumes of the piece itself and of the request for it.
    volumes: [u8; 2],
    /// Frames of the fade that have passed, and all of them.
    fade: Option<[u16; 2]>,
}

/// Plays music, sound effects, recordings, and the sound of films.
#[derive(Debug, Clone)]
pub struct Speaker {
    rom: Arc<Rom>,
    archive: Archive,
    music: Vec<u16>,
    effects: Vec<[u16; 2]>,
    has_melee: bool,
    /// Effects that were played before, since they come often.
    known: HashMap<[u16; 2], Piece>,

    chip: Chip,
    driver: Driver,
    /// Pieces that play, the least important of a group first.
    playing: Vec<Playing>,
    recording: Option<Stretched>,
    film: Option<FilmSound>,

    until_step: u32,
    until_frame: u32,
    time: u64,
    log: Option<Vec<Event>>,
}

/// Adds the next sample of a voice in the middle, and drops the voice once it has ended.
fn sing(voice: &mut Option<impl Iterator<Item = i16>>, sides: &mut [i32; 2]) {
    let Some(playing) = voice else { return };
    match playing.next() {
        Some(value) => *sides = sides.map(|side| side + (i32::from(value) >> 1)),
        None => *voice = None,
    }
}

/// A change to a channel, and when it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Samples since the start.
    pub time: u64,
    /// The channel.
    pub channel: usize,
    /// What changed.
    pub change: Change,
}

impl Speaker {
    /// Opens the music and sounds of a ROM.
    pub fn new(rom: Arc<Rom>) -> Result<Self, ArchiveError> {
        let archive = Archive::open(&rom)?;
        let numbers = |address, count| {
            let list = rom.program(address).unwrap_or_default();
            let words = list.as_chunks::<4>().0.iter().take(usize::from(count));
            words
                .map(|word| u16::from_le_bytes([word[0], word[1]]))
                .collect::<Vec<_>>()
        };
        let effects = numbers(EFFECTS, EFFECT_COUNT * 3);

        Ok(Self {
            archive,
            music: numbers(MUSIC, MUSIC_COUNT),
            effects: effects
                .as_chunks::<3>()
                .0
                .iter()
                .map(|entry| [entry[0], entry[2]])
                .collect(),
            has_melee: false,
            rom,
            known: HashMap::new(),
            chip: Chip::default(),
            driver: Driver::default(),
            playing: Vec::new(),
            recording: None,
            film: None,
            until_step: CYCLES_PER_STEP,
            until_frame: CYCLES_PER_FRAME,
            time: 0,
            log: None,
        })
    }

    /// Keeps a record of what the channels do from now on.
    pub fn keep_log(&mut self) {
        self.log = Some(Vec::new());
    }

    /// Takes the record of what the channels did.
    pub fn take_log(&mut self) -> Vec<Event> {
        self.log.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Carries out a request.
    pub fn ask(&mut self, request: &Request) {
        match request {
            Request::Music(number) => {
                self.end(0, |kind| kind == Kind::Music);
                let piece = self
                    .music
                    .get(usize::from(*number))
                    .and_then(|&sequence| self.archive.sequence(sequence));
                if let Some(piece) = piece {
                    self.start(Kind::Music, &piece, PIECE_VOLUME);
                }
            }
            Request::StopMusic { fade } => self.end(*fade, |kind| kind == Kind::Music),
            Request::Effect { number, volume } => {
                let Some(&place) = self.effects.get(usize::from(*number)) else {
                    return;
                };
                let is_loaded = LOADED.contains(&place[0]) || self.has_melee && place[0] == MELEE;
                if *number == 0 || !is_loaded {
                    return;
                }
                if let Some(piece) = self.effect(place) {
                    self.start(Kind::Effect(place), &piece, *volume);
                }
            }
            Request::StopEffect { effect: None, fade } => {
                self.end(*fade, |kind| kind != Kind::Music);
            }
            Request::StopEffect {
                effect: Some(number),
                fade,
            } => {
                let Some(&place) = self.effects.get(usize::from(*number)) else {
                    return;
                };
                self.end(*fade, |kind| kind == Kind::Effect(place));
            }
            Request::Recording { name } => {
                let file = self.rom.file(&format!("/data/Sound/adx/{name}.adx"));
                self.recording = file.ok().and_then(Recording::open).map(Stretched::new);
            }
            Request::StopRecording => self.recording = None,
            Request::Film { name } => {
                let file = self.rom.file(&format!("/data/Movie/{name}.mo"));
                self.film = file.ok().and_then(FilmSound::open);
            }
            Request::StopFilm => self.film = None,
            Request::MeleeEffects(can_play) => self.has_melee = *can_play,
        }
    }

    /// Fills a buffer with samples for the left and the right.
    pub fn play(&mut self, samples: &mut [[i16; 2]]) {
        for sample in samples {
            self.pass_time();

            let mut sides = self.chip.mix();
            sing(&mut self.recording, &mut sides);
            sing(&mut self.film, &mut sides);

            *sample = sides.map(|side| side.clamp(-0x8000, 0x7fff) as i16);
            self.time += 1;
        }
    }

    /// Lets the time of one sample pass for the music.
    fn pass_time(&mut self) {
        self.until_frame = self.until_frame.saturating_sub(CYCLES_PER_SAMPLE);
        if self.until_frame == 0 {
            self.until_frame = CYCLES_PER_FRAME;
            self.fade();
        }

        self.until_step = match self.until_step.checked_sub(CYCLES_PER_SAMPLE) {
            Some(left) => left,
            None => {
                self.step(true);
                self.until_step + CYCLES_PER_STEP - CYCLES_PER_SAMPLE
            }
        };
    }

    fn step(&mut self, moves: bool) {
        let changes = self.driver.step(&mut self.chip, moves);

        if let Some(log) = &mut self.log {
            log.extend(changes.into_iter().map(|(channel, change)| Event {
                time: self.time,
                channel,
                change,
            }));
        }
    }

    fn effect(&mut self, place: [u16; 2]) -> Option<Piece> {
        if let Some(piece) = self.known.get(&place) {
            return Some(piece.clone());
        }

        let piece = self.archive.effect(place[0], place[1])?;
        self.known.insert(place, piece.clone());
        Some(piece)
    }

    /// Starts a piece, if it is important enough for a player.
    fn start(&mut self, kind: Kind, piece: &Piece, volume: u8) {
        self.forget_ended();

        let rivals = self
            .playing
            .iter()
            .filter(|other| other.group == piece.group);
        let is_full = rivals.count() >= self.archive.limit(piece.group);
        if is_full || self.playing.len() >= PLAYERS {
            let least = self
                .playing
                .iter()
                .position(|other| !is_full || other.group == piece.group);
            let Some(least) = least else { return };
            if piece.priority < self.playing[least].priority {
                return;
            }
            let ended = self.playing.remove(least);
            self.driver.stop(ended.player);
        }

        let is_free = |player: &usize| self.playing.iter().all(|other| other.player != *player);
        let Some(player) = (0..PLAYERS).find(is_free) else {
            return;
        };
        let playing = Playing {
            kind,
            player,
            group: piece.group,
            priority: piece.priority,
            volumes: [piece.volume, volume],
            fade: None,
        };

        self.driver.start(player, piece, playing.loudness());
        let place = self
            .playing
            .iter()
            .position(|other| other.priority > piece.priority)
            .unwrap_or(self.playing.len());
        self.playing.insert(place, playing);
        self.step(false);
    }

    /// Ends pieces, at once or with a fade.
    fn end(&mut self, fade: u16, is_meant: impl Fn(Kind) -> bool) {
        for playing in self
            .playing
            .iter_mut()
            .filter(|playing| is_meant(playing.kind))
        {
            match fade {
                0 => self.driver.stop(playing.player),
                _ => playing.fade = Some([0, fade]),
            }
        }

        self.forget_ended();
    }

    /// Moves all fades on by a frame.
    fn fade(&mut self) {
        for playing in &mut self.playing {
            let Some([passed, all]) = &mut playing.fade else {
                continue;
            };
            *passed += 1;
            let has_ended = passed >= all;

            self.driver.set_master(playing.player, playing.loudness());
            if has_ended {
                self.driver.stop(playing.player);
            }
        }

        self.forget_ended();
    }

    fn forget_ended(&mut self) {
        let driver = &self.driver;
        self.playing
            .retain(|playing| driver.is_playing(playing.player));
    }
}

impl Playing {
    /// Loudness of the whole piece.
    fn loudness(&self) -> i32 {
        let fade = match self.fade {
            Some([passed, all]) => {
                let left = u32::from(all.saturating_sub(passed)) * 256 / u32::from(all);
                (u32::from(FULL_VOLUME) * left / 256) as u8
            }
            None => FULL_VOLUME,
        };
        let [piece, request] = self.volumes;

        [piece, request, fade]
            .map(piece_loudness)
            .iter()
            .sum::<i32>()
            .max(SILENCE)
    }
}
