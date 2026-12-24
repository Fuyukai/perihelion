//! What the game asks to hear.

use std::mem;

use perihelion_script::ScriptState;
use perihelion_sound::Request;

use crate::{World, cutscene::Cue};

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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sounds {
    requests: Vec<Request>,
    /// Name of the recording that plays in place of music.
    recorded_music: Option<String>,
}

impl Sounds {
    /// Takes the requests that were made since the last time.
    pub fn take(&mut self) -> Vec<Request> {
        mem::take(&mut self.requests)
    }

    /// Returns what has to play to continue from this moment.
    pub fn music(&self, script: &ScriptState) -> Request {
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

    /// Ends everything that played before the first of the requests.
    pub(crate) fn begin_in_silence(&mut self) {
        let silence = [
            Request::StopMusic { fade: 0 },
            Request::StopEffect {
                effect: None,
                fade: 0,
            },
            Request::StopRecording,
        ];
        self.requests.splice(0..0, silence);
    }

    /// Answers the player.
    pub(crate) fn reply(&mut self, reply: Reply) {
        self.requests.push(Request::Effect(reply as u16));
    }

    pub(crate) fn play_music(&mut self, script: &mut ScriptState, number: i32) {
        let playing = &mut script.variables[MUSIC].value;
        if *playing == RECORDED_MUSIC || i32::from(*playing) == number {
            return;
        }

        if let Ok(number) = u16::try_from(number) {
            *playing = number.cast_signed();
            self.requests.push(Request::Music(number));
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

    pub(crate) fn play_effect(&mut self, number: i32) {
        if let Ok(number @ 1..) = u16::try_from(number) {
            self.requests.push(Request::Effect(number));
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

    pub(crate) fn stop_recording(&mut self, script: &ScriptState) {
        if script.variables[MUSIC].value != RECORDED_MUSIC {
            self.requests.push(Request::StopRecording);
        }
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
            Cue::Recording(number) => self.sounds.play_recording(script, recording(number)),
        }
    }
}

/// Returns the name of a recording that only has a number.
pub(crate) fn recording(number: i32) -> Option<String> {
    (number >= 0).then(|| format!("{number:05}"))
}

fn frames(fade: i32) -> u16 {
    fade.clamp(0, u16::MAX.into()) as u16
}
