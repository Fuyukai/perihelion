use serde::{Deserialize, Serialize};

use crate::{Command, Operand, command::Arguments};

const GLYPH_LEAD: u8 = 0x80;

/// One element of a segment, as interpreted by the dialogue scene.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextPart {
    /// Characters to display.
    Text(String),
    /// The start of a new line.
    NewLine,
    /// A wait for the player, followed by an empty page.
    PageEnd,
    /// The end of a part that is loaded and processed on its own.
    ChunkEnd,
    /// A change of the text colour.
    Colour(i32),
    /// A number, displayed as part of the text.
    Number(Operand),
    /// The name of a character, displayed as part of the text.
    CharacterName(Operand),
    /// The name of the player's ship, displayed as part of the text.
    ShipName(Operand),
    /// Shows a portrait and makes that character the speaker.
    Portrait {
        /** Which of the two portraits to replace. */
        slot: i32,
        /** Character number. */
        character: i32,
    },
    /// Changes the speaker.
    Speaker(i32),
    /// Hides a character's portrait.
    HidePortrait(i32),
    /// Hides both portraits and clears the speaker.
    HidePortraits,
    /// Clears the speaker.
    ClearSpeaker,
    /// Clears the speaker, and leaves the portrait as it is.
    Narrator,
    /// A code that lacks a number it needs. No later code on its page acts.
    Broken,
    /// Starts a list of choices.
    ChoiceStart {
        /** Number of choices. */
        count: Operand,
        /** Variable that receives the selection. */
        result: Operand,
    },
    /// Ends the text of one choice.
    ChoiceEnd,
    /// Shows a cutscene, which can also be a still background.
    Cutscene {
        /** Which of the two layers to replace. */
        layer: usize,
        /** Cutscene number. */
        id: i32,
        /** Whether the text waits for the change to complete. */
        wait: bool,
    },
    /// Shows three event scenes in the first layer.
    Pictures([Operand; 3]),
    /// Shows the picture that belongs to a module of the player's ship.
    ShipPicture,
    /// Shows the dialogue window if the value is one, and hides it otherwise.
    Window(Operand),
    /// Shakes the screen with the given strength.
    Shake(Operand),
    /// Plays a numbered sound effect.
    SoundEffect(i32),
    /// Stops a numbered sound effect.
    StopSoundEffect {
        /** Sound effect number. */
        id: i32,
        /** Fade length, in frames. */
        fade: i32,
    },
    /// Plays a recording in place of the music if the first value is zero, and ends it if that
    /// is one.
    RecordedMusic {
        /// Whether it ends.
        ends: Operand,
        /// Recording number.
        recording: Operand,
    },
    /// Pauses for a number of reveal steps.
    Pause {
        /** Number of steps. */
        steps: Operand,
        /** Whether the player can cut the pause short. */
        skippable: bool,
    },
    /// A command that also exists outside of dialogue.
    Command(Command),
}

impl TextPart {
    /// Splits the source of a segment into its elements.
    pub fn parse(source: &[u8]) -> Vec<Self> {
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut rest = source;

        while let [first, tail @ ..] = rest {
            if *first == GLYPH_LEAD {
                let Some((glyph, tail)) = tail.split_first() else {
                    break;
                };
                text.push(glyph_character(*glyph));
                rest = tail;
                continue;
            }

            let end = rest.iter().position(|byte| *byte == b']');
            let Some(end) = end.filter(|_| rest.starts_with(b"[\\")) else {
                text.push(char::from(*first));
                rest = tail;
                continue;
            };

            if !text.is_empty() {
                parts.push(Self::Text(std::mem::take(&mut text)));
            }
            parts.extend(Self::from_code(&rest[..=end]));
            rest = &rest[end + 1..];
        }

        if !text.is_empty() {
            parts.push(Self::Text(text));
        }

        parts
    }

    /// Returns the variable that the element sets.
    pub const fn target(&self) -> Option<Operand> {
        match self {
            Self::ChoiceStart { result, .. } => Some(*result),
            Self::Command(command) => command.target(),
            _ => None,
        }
    }

    /// Returns the values that the element uses.
    pub fn sources(&self) -> Vec<Operand> {
        match self {
            Self::Number(value)
            | Self::CharacterName(value)
            | Self::ShipName(value)
            | Self::Window(value)
            | Self::Shake(value)
            | Self::ChoiceStart { count: value, .. }
            | Self::Pause { steps: value, .. } => vec![*value],
            Self::Pictures(values) => values.to_vec(),
            Self::RecordedMusic { ends, recording } => vec![*ends, *recording],
            Self::Command(command) => command.sources(),
            _ => Vec::new(),
        }
    }

    /// Parses one bracketed code, brackets included.
    pub fn from_code(body: &[u8]) -> Option<Self> {
        let mut arguments = Arguments::new(body);

        let part = match body.get(2)? {
            b'n' => Self::NewLine,
            b'r' => Self::PageEnd,
            b'z' => Self::ChunkEnd,
            b'x' => Self::ChoiceEnd,
            b'y' => Self::ChoiceStart {
                count: arguments.operand()?,
                result: arguments.operand()?,
            },
            b'f' => {
                arguments.number()?;
                arguments.number()?;
                Self::Colour(arguments.number()?)
            }
            b'c' => return Self::parse_speaker(body, &mut arguments),
            b'b' => {
                let mode = arguments.number()?;
                Self::Cutscene {
                    layer: usize::from(mode < 2),
                    id: arguments.number()?,
                    wait: mode % 2 == 0,
                }
            }
            b's' => match arguments.number()? {
                0 | 1 => Self::SoundEffect(arguments.number()?),
                mode @ (2 | 3) => Self::StopSoundEffect {
                    id: arguments.number()?,
                    fade: if mode == 3 { 20 } else { 0 },
                },
                _ => return Command::parse(body).map(Self::Command),
            },
            b'e' => match (arguments.number()?, arguments.operand()?) {
                (mode @ (0 | 1), steps) => Self::Pause {
                    steps,
                    skippable: mode == 0,
                },
                (8, _) => Self::Shake(arguments.operand()?),
                (9, value) => Self::Number(value),
                (10, value) => Self::ShipName(value),
                (32, shown) => Self::Window(shown),
                (58, value) => Self::CharacterName(value),
                (59, first) => Self::Pictures([first, arguments.operand()?, arguments.operand()?]),
                (60, _) => Self::ShipPicture,
                (61, ends) => Self::RecordedMusic {
                    ends,
                    recording: arguments.operand()?,
                },
                _ => return Command::parse(body).map(Self::Command),
            },
            _ => return Command::parse(body).map(Self::Command),
        };

        Some(part)
    }

    fn parse_speaker(body: &[u8], arguments: &mut Arguments<'_>) -> Option<Self> {
        let part = match arguments.number()? {
            slot @ (0 | 1) => Self::Portrait {
                slot,
                character: arguments.number()?,
            },
            2 => Self::Speaker(arguments.number()?),
            3 => Self::HidePortrait(arguments.number()?),
            4 => Self::HidePortraits,
            5 => Self::ClearSpeaker,
            6 => Self::Narrator,
            8 if arguments.number().is_none() => Self::Broken,
            _ => return Command::parse(body).map(Self::Command),
        };

        Some(part)
    }
}

/// Converts the second byte of a dialogue glyph to the character it depicts.
pub const fn glyph_character(glyph: u8) -> char {
    match glyph {
        0x01 => ' ',
        0x03..=0x15 if glyph % 2 == 1 => (b'0' + (glyph - 0x03) / 2) as char,
        0x17..=0x49 if glyph % 2 == 1 => (b'A' + (glyph - 0x17) / 2) as char,
        0x4b..=0x7d if glyph % 2 == 1 => (b'a' + (glyph - 0x4b) / 2) as char,
        0x7f => '!',
        0x81 => '?',
        0x83 => '-',
        0x89 => '/',
        0x8b => '.',
        0x8d => ',',
        0x8f => '(',
        0x91 => ')',
        0x93 => '\u{201c}',
        0x95 => '\u{201d}',
        0x97 => ':',
        0x99 => '\'',
        0x9b => '&',
        _ => char::REPLACEMENT_CHARACTER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracket_in_glyph_does_not_start_a_code() {
        assert_eq!(
            TextPart::parse(b"\x80[\x80o[\\x]"),
            [TextPart::Text("is".to_owned()), TextPart::ChoiceEnd]
        );
    }
}
