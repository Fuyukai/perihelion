use std::collections::VecDeque;

use perihelion_script::{Command, Engine, Operand, ScriptFault, ScriptHost, TextPart};
use serde::{Deserialize, Serialize};

use super::{Font, stage::BLANK};

const TEXT_LEFT: i32 = 8;
const TEXT_TOP: i32 = 140;
const TEXT_WIDTH: i32 = 240;
const LINE_HEIGHT: i32 = 16;
/// Where the first line starts that does not fit on the screen.
const TEXT_BOTTOM: i32 = TEXT_TOP + 3 * LINE_HEIGHT;

const CHOICE_LEFT: i32 = 32;
const CHOICE_TOP: i32 = 76;
const CHOICE_SPACING: i32 = 32;

const CHOICE_CODE: &[u8] = b"[\\x";

/// What a place in a page stands for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    /// A character of dialogue.
    Text(Glyph),
    /// A character in the text of a choice.
    Choice(Glyph),
    /// A code that acts once the reveal reaches it, if the game knows it.
    Code(Option<TextPart>),
}

/// A character on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glyph {
    /// Number of the character in the font.
    pub code: u16,
    /// Left edge of its cell.
    pub x: i32,
    /// Top edge of its cell.
    pub y: i32,
    /// Number of the palette that colours it.
    pub palette: i32,
}

impl Glyph {
    pub(super) fn trace(&self, kind: i32, delay: i32) -> String {
        let Self {
            code,
            x,
            y,
            palette,
        } = self;
        format!("{kind}:{code}:{x}:{y}:{delay}:{palette}")
    }
}

/// One element of a page, in the order in which it is revealed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// What it stands for.
    pub mark: Mark,
    /// Reveal steps that remain before it shows.
    pub delay: i32,
    /// Whether its code has already acted.
    pub fired: bool,
}

/// Choices offered by a page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    /// Number of choices on the screen.
    pub count: i32,
    /// Variable that receives the selection.
    pub result: Option<Operand>,
}

/// Places the characters of a page, and runs the commands between them.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Layout {
    colour: i32,
    line: i32,
    line_top: i32,
    pub choices: Choices,
    pub window: Option<i32>,
}

struct Cursor {
    x: i32,
    choice: i32,
    choice_x: i32,
    codes: i32,
    items: Vec<Item>,
    lines: Vec<i32>,
}

impl Layout {
    /// Lays out a page, and returns its elements in order.
    pub fn arrange<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
        font: &Font,
        ship_name: &[u8],
        page: &[u8],
    ) -> Result<Vec<Item>, ScriptFault> {
        if !page.starts_with(b"[\\y") {
            self.line = 0;
            self.line_top = 0;
        }

        let mut cursor = Cursor {
            x: 0,
            choice: 0,
            choice_x: 0,
            codes: 0,
            items: Vec::new(),
            lines: Vec::new(),
        };
        let mut inserted = VecDeque::new();
        let mut rest = page;

        loop {
            if let Some(code) = inserted.pop_front() {
                self.place(font, &mut cursor, code);
                continue;
            }

            match rest {
                [] => break,
                [b'[', ..] => {
                    let end = rest.iter().position(|byte| *byte == b']');
                    let (body, tail) = rest.split_at(end.map_or(rest.len(), |end| end + 1));
                    let part = TextPart::from_code(body);

                    if let Some(part) = &part {
                        inserted = self.act(engine, &mut cursor, font, ship_name, part, rest)?;
                    }

                    let position = cursor.position();
                    let delay = if position == 0 { 0 } else { position + 2 };
                    cursor.push(Mark::Code(part), delay, -1);
                    cursor.codes += 1;
                    rest = tail;
                }
                [b'\n' | b'\r', tail @ ..] => rest = tail,
                [first, second, tail @ ..] => {
                    let code = u16::from_be_bytes([*first, *second]) & 0xfff;
                    self.place(font, &mut cursor, code);
                    rest = tail;
                }
                [_] => break,
            }
        }

        Ok(self.finish(cursor))
    }

    fn place(&mut self, font: &Font, cursor: &mut Cursor, code: u16) {
        let width = font.advance(code);
        let palette = self.colour + 1;
        let delay = cursor.position() + 2;

        if self.choices.count != 0 {
            let glyph = Glyph {
                code,
                x: cursor.choice_x + CHOICE_LEFT,
                y: cursor.choice * CHOICE_SPACING + CHOICE_TOP - self.choices.count * LINE_HEIGHT,
                palette,
            };
            cursor.push(Mark::Choice(glyph), delay, -1);
            cursor.choice_x += width;
            return;
        }

        if cursor.x + width > TEXT_WIDTH {
            cursor.x = 0;
            self.line += 1;
        }

        let glyph = Glyph {
            code,
            x: cursor.x + TEXT_LEFT,
            y: 0,
            palette,
        };
        cursor.push(Mark::Text(glyph), delay, self.line);
        cursor.x += width;
    }

    /// Gives every line its height, now that all of them are known.
    fn finish(&mut self, mut cursor: Cursor) -> Vec<Item> {
        for line in 0..=self.line {
            let mut height = 0;

            for (item, _) in cursor
                .items
                .iter_mut()
                .zip(&cursor.lines)
                .filter(|(_, at)| **at == line)
            {
                if let Mark::Text(glyph) = &mut item.mark {
                    glyph.y = self.line_top + TEXT_TOP;
                    height = LINE_HEIGHT;
                }
            }

            self.line_top += height;
        }

        cursor.items
    }

    /// Carries out the part of a code that takes effect before the page shows.
    fn act<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
        cursor: &mut Cursor,
        font: &Font,
        ship_name: &[u8],
        part: &TextPart,
        rest: &[u8],
    ) -> Result<VecDeque<u16>, ScriptFault> {
        match part {
            TextPart::NewLine => {
                cursor.x = 0;
                self.line += 1;
            }
            TextPart::Colour(colour) => self.colour = *colour,
            TextPart::Window(shown) => self.window = Some(engine.read(*shown)?),
            TextPart::Number(value) => {
                let digits = engine.read(*value)?.to_string();
                return Ok(digits
                    .bytes()
                    .map(|digit| font_code(digit.wrapping_sub(b'0')))
                    .collect());
            }
            TextPart::ShipName(value) => {
                if engine.read(*value)? == 0 {
                    return Ok(ship_name.iter().copied().map(font_code).collect());
                }
            }
            TextPart::CharacterName(value) => {
                let name = font.name(engine.read(*value)?);
                return Ok(name.iter().map(|code| u16::from(*code) * 2 + 3).collect());
            }
            TextPart::ChoiceStart { count, result } => {
                engine.read(*count)?;
                let written = rest
                    .windows(CHOICE_CODE.len())
                    .filter(|window| *window == CHOICE_CODE)
                    .count();

                self.choices = Choices {
                    count: i32::try_from(written).unwrap_or(i32::MAX),
                    result: Some(*result),
                };
                cursor.choice = 0;
                cursor.choice_x = 0;
            }
            TextPart::ChoiceEnd => {
                cursor.choice += 1;
                cursor.choice_x = 0;
            }
            TextPart::Command(command) if acts_early(command) => engine.run(command)?,
            _ => {}
        }

        Ok(VecDeque::new())
    }
}

impl Cursor {
    /// Counts the characters so far.
    fn position(&self) -> i32 {
        i32::try_from(self.items.len()).unwrap_or(i32::MAX) - self.codes
    }

    fn push(&mut self, mark: Mark, delay: i32, line: i32) {
        self.items.push(Item {
            mark,
            delay,
            fired: false,
        });
        self.lines.push(line);
    }
}

/// Cuts a page after the last line that fits on the screen, and returns both parts.
///
/// The first part then ends as other pages do. The second is empty if the whole page fits, and
/// can itself be too long.
pub(super) fn split(mut page: Vec<Item>) -> (Vec<Item>, Vec<Item>) {
    let is_lost = |item: &Item| matches!(item.mark, Mark::Text(glyph) if glyph.y >= TEXT_BOTTOM && glyph.code > BLANK);
    let fits = |item: &Item| matches!(item.mark, Mark::Text(glyph) if glyph.y < TEXT_BOTTOM);

    let Some(lost) = page.iter().position(is_lost) else {
        return (page, Vec::new());
    };
    let Some(last) = page[..lost].iter().rposition(fits) else {
        return (page, Vec::new());
    };

    // What stands between the parts, such as a change of speaker, belongs to the second.
    let mut rest = page.split_off(last + 1);
    let characters = page
        .iter()
        .filter(|item| !matches!(item.mark, Mark::Code(_)))
        .count();
    let shift = i32::try_from(characters).unwrap_or(i32::MAX);
    page.push(Item {
        mark: Mark::Code(Some(TextPart::PageEnd)),
        delay: shift + 2,
        fired: false,
    });

    for item in &mut rest {
        item.delay -= shift;
        match &mut item.mark {
            Mark::Text(glyph) => glyph.y -= TEXT_BOTTOM - TEXT_TOP,
            // Codes at the start of a page act at once.
            Mark::Code(_) if item.delay == 2 => item.delay = 0,
            _ => {}
        }
    }

    (page, rest)
}

/// Converts a character of a name to its number in the font.
fn font_code(character: u8) -> u16 {
    match character {
        b'y' => 1,
        other => u16::from(other) * 2 + 3,
    }
}

/// Tells whether a command runs while its page is laid out.
const fn acts_early(command: &Command) -> bool {
    matches!(
        command,
        Command::Assign { .. }
            | Command::Compute { .. }
            | Command::ReadTable { .. }
            | Command::WriteTable { .. }
            | Command::CopyPartyRow { .. }
            | Command::LoadArea { .. }
            | Command::ReadNative { .. }
            | Command::WriteNative { .. }
            | Command::UpdateUnlocks(_)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter(line: i32, delay: i32) -> Item {
        let glyph = Glyph {
            code: 0x17,
            x: TEXT_LEFT,
            y: TEXT_TOP + line * LINE_HEIGHT,
            palette: 1,
        };
        Item {
            mark: Mark::Text(glyph),
            delay,
            fired: false,
        }
    }

    fn code(part: TextPart, delay: i32) -> Item {
        Item {
            mark: Mark::Code(Some(part)),
            delay,
            fired: false,
        }
    }

    #[test]
    fn page_with_four_lines_gets_a_break() {
        let page = vec![
            letter(0, 2),
            letter(1, 3),
            letter(2, 4),
            code(TextPart::Speaker(5), 5),
            letter(3, 5),
            code(TextPart::PageEnd, 6),
        ];

        let (first, rest) = split(page);

        assert_eq!(
            first,
            [
                letter(0, 2),
                letter(1, 3),
                letter(2, 4),
                code(TextPart::PageEnd, 5),
            ]
        );
        assert_eq!(
            rest,
            [
                code(TextPart::Speaker(5), 0),
                letter(0, 2),
                code(TextPart::PageEnd, 3),
            ]
        );
    }

    #[test]
    fn page_with_three_lines_stays_whole() {
        let page = vec![letter(0, 2), letter(2, 3), code(TextPart::PageEnd, 4)];

        assert_eq!(split(page.clone()), (page, Vec::new()));
    }
}
