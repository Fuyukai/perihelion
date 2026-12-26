//! Plays music and sounds into files, for comparison with the original.

use std::{
    error::Error,
    fmt::Display,
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::Path,
    str::FromStr,
    sync::Arc,
};

use perihelion_game::Game;
use perihelion_rom::Rom;
use perihelion_sound::{Change, Event, PIECE_VOLUME, Request, Source, Speaker};

/// Something that the speaker is asked for at a certain time.
#[derive(Debug, Clone)]
pub struct Cue {
    time: usize,
    request: Request,
}

impl FromStr for Cue {
    type Err = String;

    /// Reads a cue such as `music=14` or `32768:effect=20`, with the time in samples.
    fn from_str(text: &str) -> Result<Self, String> {
        let (time, request) = text.split_once(':').unwrap_or(("0", text));
        let (kind, value) = request.split_once('=').unwrap_or((request, "0"));
        let number = || value.parse().map_err(|_| format!("{value} is no number"));

        let request = match kind {
            "music" => Request::Music(number()?),
            "stop-music" => Request::StopMusic { fade: number()? },
            "effect" => {
                let number = number()?;
                let volume = PIECE_VOLUME;
                Request::Effect { number, volume }
            }
            "stop-effects" => Request::StopEffect {
                effect: None,
                fade: number()?,
            },
            "recording" => Request::Recording {
                name: value.to_owned(),
            },
            "stop-recording" => Request::StopRecording,
            "film" => Request::Film {
                name: value.to_owned(),
            },
            "stop-film" => Request::StopFilm,
            "melee-effects" => Request::MeleeEffects(true),
            _ => return Err(format!("{kind} is not something to play")),
        };

        Ok(Self {
            time: time.parse().map_err(|_| format!("{time} is no time"))?,
            request,
        })
    }
}

/// A file with what a game asks to hear, and when.
#[derive(Debug)]
pub struct SoundList {
    file: File,
}

impl SoundList {
    /// Starts an empty list.
    pub fn create(path: &Path) -> io::Result<Self> {
        Ok(Self {
            file: File::create(path)?,
        })
    }

    /// Adds what the game has asked for since the last time.
    pub fn note(&mut self, time: impl Display, game: &mut Game) -> io::Result<()> {
        for request in game.world.sounds.take() {
            let request = match request {
                Request::Music(number) => format!("music {number}"),
                Request::StopMusic { fade } => format!("stop-music {fade}"),
                Request::Effect { number, volume } if volume == PIECE_VOLUME => {
                    format!("effect {number}")
                }
                Request::Effect { number, volume } => format!("effect {number} at {volume}"),
                Request::StopEffect { effect, fade } => {
                    let effect = effect.map_or(-1, i32::from);
                    format!("stop-effect {effect} {fade}")
                }
                Request::Recording { name } => format!("recording {name}"),
                Request::StopRecording => "stop-recording".to_owned(),
                Request::Film { name } => format!("film {name}"),
                Request::StopFilm => "stop-film".to_owned(),
                Request::MeleeEffects(can_play) => format!("melee-effects {can_play}"),
            };
            writeln!(self.file, "{time} {request}")?;
        }
        Ok(())
    }
}

/// Plays the cues, and writes the samples and what the channels did.
pub fn run(rom: Rom, cues: &[Cue], length: usize, prefix: &str) -> Result<(), Box<dyn Error>> {
    let mut speaker = Speaker::new(Arc::new(rom))?;
    speaker.keep_log();

    let mut cues = cues.to_vec();
    cues.sort_by_key(|cue| cue.time);

    let mut samples = vec![[0; 2]; length];
    let mut done = 0;
    for cue in &cues {
        let until = cue.time.clamp(done, length);
        speaker.play(&mut samples[done..until]);
        speaker.ask(&cue.request);
        done = until;
    }
    speaker.play(&mut samples[done..]);

    let bytes: Vec<u8> = samples
        .iter()
        .flatten()
        .flat_map(|side| side.to_le_bytes())
        .collect();
    fs::write(format!("{prefix}mix"), bytes)?;

    let mut log = BufWriter::new(File::create(format!("{prefix}log"))?);
    for event in speaker.take_log() {
        writeln!(log, "{}", describe(&event))?;
    }
    log.flush()?;

    Ok(())
}

fn describe(event: &Event) -> String {
    let change = match &event.change {
        Change::Start {
            source,
            period,
            volume,
            pan,
        } => {
            let source = match source {
                Source::Wave(wave) => format!("{:08x}", wave.digest),
                Source::Square(width) => format!("square{width}"),
                Source::Noise => "noise".to_owned(),
            };
            format!(
                "start {source} {period} {} {} {pan}",
                volume.level, volume.shift
            )
        }
        Change::Period(period) => format!("period {period}"),
        Change::Volume(volume) => format!("volume {} {}", volume.level, volume.shift),
        Change::Pan(pan) => format!("pan {pan}"),
        Change::Stop => "stop".to_owned(),
    };

    format!("{} {} {change}", event.time, event.channel)
}
