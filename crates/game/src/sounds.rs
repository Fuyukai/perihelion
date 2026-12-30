//! What the game asks to hear.

use std::mem;

use perihelion_script::{ScriptState, Table};
use perihelion_sound::{PIECE_VOLUME, Request};
use serde::{Deserialize, Serialize};

use crate::{GameData, Reel, World, cutscene::Cue};

/// The highest volume of an effect.
pub(crate) const FULL_VOLUME: u8 = 127;

/// The variable with the number of the music that plays, or zero.
const MUSIC: usize = 569;
/// The number for a recording that plays in place of music. Nothing can interrupt it.
const RECORDED_MUSIC: i16 = 99;

/// Sounds with which scenes answer the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub(crate) enum Reply {
    /// Something was chosen from a few.
    Choose = 0x13,
    /// The scene has done its job.
    Decide = 0x14,
    /// Something was taken back.
    Return = 0x15,
    /// A button was pressed.
    Press = 0x16,
}

/// The requests that nobody has carried out yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sounds {
    requests: Vec<Request>,
    /// Name of the recording that plays in place of music.
    recorded_music: Option<String>,
    /// The film whose sound plays.
    film: Option<Reel>,
    /// Whether the effects of a melee can play.
    has_melee: bool,
}

impl Sounds {
    /// Takes the requests that were made since the last time.
    pub fn take(&mut self) -> Vec<Request> {
        mem::take(&mut self.requests)
    }

    /// Returns what has to play to continue from this moment.
    pub fn music(&self, script: &ScriptState) -> Request {
        if let Some(film) = self.film {
            return Request::Film {
                name: film.name().to_owned(),
            };
        }

        let number = script.variables[MUSIC].value;
        if let Some(name) = self
            .recorded_music
            .as_ref()
            .filter(|_| number == RECORDED_MUSIC)
        {
            return Request::Recording { name: name.clone() };
        }

        match u16::try_from(number) {
            Ok(number @ 1..) => Request::Music(number),
            _ => Request::StopMusic { fade: 0 },
        }
    }

    /// Tells whether the effects of a melee can play.
    pub const fn has_melee(&self) -> bool {
        self.has_melee
    }

    /// Ends everything that played before the first of the requests.
    pub(crate) fn begin_in_silence(&mut self) {
        let silence = [
            Request::StopMusic { fade: 0 },
            Request::StopEffect {
                effect: None,
                fade: 0,
            },
            Request::StopRecording,
            Request::StopFilm,
            Request::MeleeEffects(false),
        ];
        self.requests.splice(0..0, silence);
    }

    /// Answers the player.
    pub(crate) fn reply(&mut self, reply: Reply) {
        self.play_effect(reply as i32);
    }

    pub(crate) fn play_music(&mut self, script: &mut ScriptState, number: i32) {
        let playing = &mut script.variables[MUSIC].value;
        if *playing == RECORDED_MUSIC || i32::from(*playing) == number {
            return;
        }

        if let Ok(number) = u16::try_from(number) {
            *playing = number.cast_signed();
            self.requests.push(Request::Music(number));

            // The original makes room for the new music.
            if mem::take(&mut self.has_melee) {
                self.requests.push(Request::MeleeEffects(false));
            }
        }
    }

    pub(crate) fn stop_music(&mut self, script: &mut ScriptState, fade: i32) {
        script.variables[MUSIC].value = 0;
        self.requests
            .push(Request::StopMusic { fade: frames(fade) });
    }

    /// Starts the music of a loaded game from its beginning.
    pub(crate) fn restart_music(&mut self, script: &mut ScriptState) {
        let number = mem::take(&mut script.variables[MUSIC].value);
        self.play_music(script, number.into());
    }

    /// Loads the effects of a melee, which stay until the music changes.
    pub(crate) fn load_melee(&mut self) {
        self.has_melee = true;
        self.requests.push(Request::MeleeEffects(true));
    }

    pub(crate) fn play_effect(&mut self, number: i32) {
        self.play_effect_at(number, PIECE_VOLUME);
    }

    /// Plays an effect with another volume than usual.
    pub(crate) fn play_effect_at(&mut self, number: i32, volume: u8) {
        if let Ok(number @ 1..) = u16::try_from(number) {
            self.requests.push(Request::Effect { number, volume });
        }
    }

    pub(crate) fn stop_effect(&mut self, number: i32, fade: i32) {
        // Any number that is not an effect stands for all of them.
        self.requests.push(Request::StopEffect {
            effect: u16::try_from(number).ok(),
            fade: frames(fade),
        });
    }

    pub(crate) fn play_recording(&mut self, script: &ScriptState, name: Option<String>) {
        if script.variables[MUSIC].value != RECORDED_MUSIC {
            let request = name.map(|name| Request::Recording { name });
            self.requests.extend(request);
        }
    }

    /// Plays a recording that only has a number.
    pub(crate) fn play_number(&mut self, script: &ScriptState, number: i32) {
        self.play_recording(script, recording(number));
    }

    pub(crate) fn stop_recording(&mut self, script: &ScriptState) {
        if script.variables[MUSIC].value != RECORDED_MUSIC {
            self.requests.push(Request::StopRecording);
        }
    }

    pub(crate) fn play_film(&mut self, film: Reel) {
        self.film = Some(film);
        self.requests.push(Request::Film {
            name: film.name().to_owned(),
        });
    }

    pub(crate) fn stop_film(&mut self) {
        self.film = None;
        self.requests.push(Request::StopFilm);
    }

    /// Ends all sounds, but not the music.
    pub(crate) fn silence(&mut self, script: &ScriptState) {
        const EVERY_EFFECT: i32 = -1;

        self.stop_effect(EVERY_EFFECT, 0);
        self.stop_recording(script);
    }

    /// Plays a recording in place of music, or ends it.
    pub(crate) fn play_recorded_music(&mut self, script: &mut ScriptState, number: Option<i32>) {
        let Some(number) = number else {
            script.variables[MUSIC].value = 0;
            self.recorded_music = None;
            self.stop_recording(script);
            return;
        };

        let name = recording(number);
        self.stop_music(script, 0);
        self.play_recording(script, name.clone());
        self.recorded_music = name;
        script.variables[MUSIC].value = RECORDED_MUSIC;
    }
}

impl World {
    /// Plays what a cutscene asks for.
    pub(crate) fn play_cue(&mut self, script: &ScriptState, cue: Cue) {
        match cue {
            Cue::Burst(_) => {}
            Cue::Effect(number) => self.sounds.play_effect(number),
            Cue::Recording(number) => self.sounds.play_number(script, number),
        }
    }
}

/// Returns the name of a recording that only has a number.
pub(crate) fn recording(number: i32) -> Option<String> {
    (number >= 0).then(|| format!("{number:05}"))
}

/// Returns the name of what one of the crew on the bridge says.
///
/// The voice depends on who has the post, and for the hero's friends on the part of the story.
pub(crate) fn crew_recording(
    data: &GameData,
    world: &World,
    script: &ScriptState,
    post: i32,
    number: i32,
) -> Option<String> {
    const POSTS: [(usize, char); 4] = [(87, 'C'), (85, 'P'), (75, 'E'), (78, 'F')];
    const PART: usize = 1079;
    const HAS_GUEST_VOICE: usize = 906;
    const SEX: usize = 324;
    const AGE: usize = 321;
    const LAST_YOUNG_AGE: i32 = 18;

    let (column, letter) = *POSTS.get(usize::try_from(post).ok()?)?;
    let person = world.cell(data, Table::Party, 0, column);
    let voice = match person {
        1 => Some('Y'),
        2 => Some('C'),
        3 => Some('T'),
        45 if script.variables[HAS_GUEST_VOICE].value != 0 => Some('V'),
        _ => None,
    };
    let voice = match voice {
        Some(voice) => [
            voice,
            if script.variables[PART].value == 1 {
                'A'
            } else {
                'Y'
            },
        ],
        None => {
            // The original compares the sex with 18 instead of the age, so nobody is an adult.
            let of_person = |column| world.cell(data, Table::Character, person, column);
            let is_adult = of_person(AGE) > LAST_YOUNG_AGE;

            let first = match (of_person(SEX), is_adult) {
                (0, false) => 'B',
                (0, true) => 'M',
                (_, false) => 'G',
                (_, true) => 'L',
            };
            [first, 'X']
        }
    };

    let [first, second] = voice;
    Some(format!("{first}{second}{letter}{number:03}"))
}

fn frames(fade: i32) -> u16 {
    fade.clamp(0, u16::MAX.into()) as u16
}
