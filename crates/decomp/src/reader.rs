use std::collections::BTreeMap;

use perihelion_script::{Condition, glyph_character};

use crate::{
    DecompError, Exit, Group, ScriptFile, Segment, Sources,
    jumps::{Start, is_jump},
    labels,
    notation::Notation,
    resolve::{Arm, Item, Part, Resolver},
    tokens,
    variables::read_variables,
};

/// The directory with the scripts.
pub const SCRIPTS: &str = "scripts/";

/// The glyphs of the plain characters. Those without one have 0.
const GLYPHS: [u8; 128] = {
    let mut glyphs = [0; 128];
    let mut glyph = u8::MAX;
    // The first glyph of a character counts, so it comes last here.
    while glyph > 0 {
        let character = glyph_character(glyph);
        if character.is_ascii() {
            glyphs[character as usize] = glyph;
        }
        glyph -= 1;
    }
    glyphs
};

/// Turns source files into a script file.
pub fn compile(sources: &Sources) -> Result<Vec<u8>, DecompError> {
    let definitions = read_variables(sources)?;
    let notation = Notation::new(&definitions);

    let mut groups: Vec<Option<Group>> = Vec::new();
    for (path, text) in sources.iter().filter(|(path, _)| path.starts_with(SCRIPTS)) {
        let mut reader = Reader::new(&notation, text);
        let (id, group) = reader.script().map_err(|message| DecompError::Source {
            path: path.clone(),
            line: reader.number(),
            message,
        })?;

        let id = usize::from(id);
        if groups.len() <= id {
            groups.resize(id + 1, None);
        }
        if groups[id].replace(group).is_some() {
            let message = format!("{path} has script {id:#05x}, which is there already");
            return Err(DecompError::Incomplete(message));
        }
    }

    let groups = groups.into_iter().enumerate().map(|(id, group)| {
        group.ok_or_else(|| DecompError::Incomplete(format!("script {id:#05x} is missing")))
    });
    let file = ScriptFile {
        groups: groups.collect::<Result<_, _>>()?,
        variables: definitions
            .into_iter()
            .map(|definition| definition.variable)
            .collect(),
        labels: labels::read_labels(sources)?,
    };
    file.encode()
}

/// Where a line of the source stands in the script file.
pub struct Place {
    /// Number of the line.
    pub line: usize,
    /// Position of the segment in its group.
    pub segment: usize,
    /// Bytes of the segment's text that come before the line.
    pub position: usize,
}

/// Reads the source of one script, line by line.
pub struct Reader<'source> {
    notation: &'source Notation,
    /// The lines that say something, with their numbers.
    pub lines: Vec<(usize, &'source str)>,
    /// Lines that have been read.
    position: usize,
    /// The places of lines that belong to a segment, in the order of the lines.
    pub places: Vec<Place>,
    /// The segments that have labels.
    labels: BTreeMap<&'source str, usize>,
}

impl<'source> Reader<'source> {
    /// Starts to read a file.
    pub fn new(notation: &'source Notation, text: &'source str) -> Self {
        let lines = text.lines().map(tokens::without_comment);
        Self {
            notation,
            lines: (1..)
                .zip(lines)
                .filter(|(_, line)| !line.is_empty())
                .collect(),
            position: 0,
            places: Vec::new(),
            labels: BTreeMap::new(),
        }
    }

    /// Returns the number of the line that was read last.
    pub fn number(&self) -> usize {
        let line = self.lines.get(self.position.saturating_sub(1));
        line.map_or(1, |(number, _)| *number)
    }

    fn peek(&self) -> Option<&'source str> {
        self.lines.get(self.position).map(|(_, line)| *line)
    }

    fn next(&mut self) -> Option<&'source str> {
        let line = self.peek()?;
        self.position += 1;
        Some(line)
    }

    /// Reads the whole file, which holds one script.
    pub fn script(&mut self) -> Result<(u16, Group), String> {
        let first = tokens::quoted(self.next().unwrap_or_default());
        let id = match first.as_slice() {
            [start, _, ""] => start.strip_prefix("script ").and_then(tokens::number),
            _ => None,
        };
        let id = id.ok_or("a file starts with script, its number, and its name in quotes")?;

        self.find_labels()?;
        let parts = self.block()?;
        if self.next().is_some() {
            return Err("this bracket closes nothing".to_owned());
        }

        let resolved = Resolver::resolve(parts);
        let segments = resolved.map_err(|(line, message)| {
            // Mistakes are reported where the segment starts.
            let found = self.lines.iter().position(|(number, _)| *number == line);
            self.position = found.map_or(0, |found| found + 1);
            message
        })?;
        let name = first[1].to_owned();
        Ok((id, Group { name, segments }))
    }

    /// Collects the labels, as jumps can stand before the segments that they lead to.
    fn find_labels(&mut self) -> Result<(), String> {
        for (position, (_, line)) in self.lines.iter().enumerate() {
            let Ok(start) = Start::read(line) else {
                continue;
            };
            let Some(label) = start.label else {
                continue;
            };
            if self.labels.insert(label, start.id.into()).is_some() {
                self.position = position + 1;
                return Err(format!("the label {label} is there twice"));
            }
        }
        Ok(())
    }

    /// Reads a line that only says where the script goes on.
    fn jump(&self, line: &str) -> Result<Part, String> {
        let target = match line {
            "break" => return Ok(Part::Break),
            "continue" => return Ok(Part::Continue),
            "stop" => return Ok(Part::Stop),
            _ => line.strip_prefix("go to ").unwrap_or(line),
        };

        if let Some(target) = target.strip_prefix('+') {
            let id = tokens::number(target).ok_or(format!("{target} should be a number"))?;
            return Ok(Part::Go(id.into()));
        }
        let id = self.labels.get(target);
        let id = id.ok_or_else(|| format!("there is no label {target}"))?;
        Ok(Part::Go(*id))
    }

    /// Reads up to the bracket that closes the block, or to the end.
    fn block(&mut self) -> Result<Vec<Item>, String> {
        let mut items: Vec<Item> = Vec::new();
        while let Some(line) = self.peek().filter(|line| !line.starts_with('}')) {
            self.position += 1;
            let ended = items.last().is_some_and(|item| item.part.is_jump());

            let part = if line.starts_with('+') {
                self.segment(line)?
            } else if line == "loop {" {
                let body = self.block()?;
                self.close()?;
                Part::Loop(body)
            } else if ended {
                return Err("nothing leads here, as this is not a segment".to_owned());
            } else if is_jump(line) {
                self.jump(line)?
            } else {
                return Err("a segment starts with its number, as in +0:".to_owned());
            };
            items.push(Item {
                line: self.lines[self.position - 1].0,
                part,
            });
        }
        Ok(items)
    }

    fn close(&mut self) -> Result<(), String> {
        match self.next() {
            Some("}") => Ok(()),
            _ => Err("a closing bracket is missing".to_owned()),
        }
    }

    fn segment(&mut self, start: &str) -> Result<Part, String> {
        let Start { id, slots, .. } = Start::read(start)?;
        let slots = slots.map(|slots| {
            let slots = slots
                .chars()
                .map(|digit| digit.to_digit(4).map(|slot| slot as usize));
            slots.collect::<Option<Vec<_>>>()
        });
        let slots = match slots {
            Some(None) => return Err("the places of branches go from 0 to 3".to_owned()),
            Some(slots) => slots,
            None => None,
        };

        let segment_id = usize::from(id);
        self.places.push(Place {
            line: self.number(),
            segment: segment_id,
            position: 0,
        });

        let mut segment = Segment::default();
        let mut checks = Vec::new();
        while let Some(line) = self.peek() {
            let is_over = line.starts_with(['+', '}'])
                || line == "loop {"
                || is_decision(line)
                || is_jump(line);
            if is_over {
                break;
            }

            self.position += 1;
            self.places.push(Place {
                line: self.number(),
                segment: segment_id,
                position: segment.text.len(),
            });
            if let Some(test) = line.strip_prefix("check ") {
                checks.extend(self.notation.read_conditions(test)?);
                continue;
            }
            self.statement(line, &mut segment)?;
        }

        let mut arms = Vec::new();
        let mut otherwise = Vec::new();
        if self.peek().is_some_and(is_decision) {
            self.places.push(Place {
                line: self.lines[self.position].0,
                segment: segment_id,
                position: segment.text.len(),
            });
            (arms, otherwise) = self.decision()?;
        }
        Ok(Part::Segment {
            id: segment_id,
            segment: Box::new(segment),
            slots,
            checks,
            arms,
            otherwise,
        })
    }

    fn decision(&mut self) -> Result<(Vec<Arm>, Vec<Item>), String> {
        let mut arms = Vec::new();
        let mut line = self.next().unwrap_or_default();
        loop {
            let test = line
                .strip_suffix('{')
                .ok_or("this line should end with {")?;
            let (is_negated, test) = match test.strip_prefix("unless ") {
                Some(test) => (true, test),
                None => (false, test.strip_prefix("if ").unwrap_or(test)),
            };
            let conditions: Vec<Condition> = self.notation.read_conditions(test)?;
            arms.push(Arm {
                conditions,
                is_negated,
                body: self.block()?,
            });

            match self.next() {
                Some("}") => return Ok((arms, Vec::new())),
                Some("} else {") => {
                    let otherwise = self.block()?;
                    self.close()?;
                    return Ok((arms, otherwise));
                }
                Some(next) => {
                    let next = next
                        .strip_prefix("} else ")
                        .filter(|next| is_decision(next));
                    line = next.ok_or("a closing bracket is missing")?;
                }
                None => return Err("a closing bracket is missing".to_owned()),
            }
        }
    }

    /// Adds what a line says to a segment.
    fn statement(&self, line: &str, segment: &mut Segment) -> Result<(), String> {
        if line.starts_with(['>', '*']) {
            return self.shown(line, &mut segment.text);
        }
        if segment.exit != Exit::None && !line.starts_with("ignored ") {
            return Err("the segment has ended already".to_owned());
        }

        let words = tokens::tokens(line);
        let value = |word: &str| tokens::number(word).ok_or(format!("{word} should be a number"));
        match words.as_slice() {
            ["call", group] => segment.call = Some(value(group)?),
            ["ignored", "call", group] => segment.call = Some(value(group)?),
            ["return"] => segment.exit = Exit::Return,
            ["leave", "for", route] => {
                segment.exit = Exit::Scene;
                segment.route = value(route)?;
            }
            ["ignored", "route", route] => segment.route = value(route)?,
            ["ignored", "branch", slot, "to", "+", target, ..] => {
                let place = segment.branches.get_mut(usize::from(value(slot)?));
                let guard = line.split_once(" if ").map(|(_, test)| test);
                let guard = guard
                    .map(|test| self.notation.read_conditions(test))
                    .transpose()?;
                *place.ok_or("the places of branches go from 0 to 3")? = Some(crate::Branch {
                    condition: guard.into_iter().flatten().next(),
                    target: value(target)?.into(),
                });
            }
            _ if segment.call.is_some() => return Err("a call comes last".to_owned()),
            _ => return self.command(line, &mut segment.text),
        }
        Ok(())
    }

    fn command(&self, line: &str, text: &mut Vec<u8>) -> Result<(), String> {
        let (line, ends_chunk) = match line.strip_suffix(';') {
            Some(line) => (line.trim_end(), true),
            None => (line, false),
        };

        if !line.is_empty() {
            let codes = match speaker(line) {
                Some(code) => vec![code.into_bytes()],
                None => self.notation.read_commands(line)?,
            };
            for code in codes {
                add_code(text, &code);
            }
        }
        if ends_chunk {
            add_code(text, b"z");
        }
        Ok(())
    }

    /// Adds a line that the player sees.
    fn shown(&self, line: &str, text: &mut Vec<u8>) -> Result<(), String> {
        let (is_option, shown) = match line.strip_prefix('*') {
            Some(shown) => (true, shown),
            None => (false, &line[1..]),
        };
        let shown = shown.strip_prefix(' ').unwrap_or(shown);
        let (shown, end) = if is_option {
            (shown, Some(b"x"))
        } else if let Some(shown) = shown.strip_suffix('\u{25bc}') {
            (shown.strip_suffix(' ').unwrap_or(shown), Some(b"r"))
        } else if let Some(shown) = shown.strip_suffix('\\') {
            (shown, None)
        } else {
            (shown, Some(b"n"))
        };

        let mut rest = shown;
        while let Some(first) = rest.chars().next() {
            if let Some(inner) = rest.strip_prefix('{') {
                let (code, after) = inner.split_once('}').ok_or("this text lacks a }")?;
                add_code(text, self.notation.read_inline(code)?.as_bytes());
                rest = after;
                continue;
            }

            let wanted = if first == '\u{2423}' { ' ' } else { first };
            let glyph = glyph(wanted).ok_or_else(|| format!("the game has no character {first}"));
            text.extend([0x80, glyph?]);
            rest = &rest[first.len_utf8()..];
        }

        if let Some(end) = end {
            add_code(text, end);
        }
        Ok(())
    }
}

/// Returns the glyph that shows a character.
fn glyph(character: char) -> Option<u8> {
    if character.is_ascii() {
        return Some(GLYPHS[character as usize]).filter(|glyph| *glyph != 0);
    }
    let glyph = (1..=u8::MAX).find(|glyph| glyph_character(*glyph) == character);
    glyph.filter(|_| character != char::REPLACEMENT_CHARACTER)
}

fn add_code(text: &mut Vec<u8>, code: &[u8]) {
    text.extend_from_slice(b"[\\");
    text.extend_from_slice(code);
    text.push(b']');
}

/// Reads a line that names who speaks. Only the numbers count, not the name.
pub fn speaker(line: &str) -> Option<String> {
    let (_, numbers) = line.strip_suffix("):")?.rsplit_once('(')?;
    let (slot, character) = numbers.split_once(", ")?;
    let slot: u8 = slot.parse().ok().filter(|slot| *slot < 3)?;
    let character: u16 = character.parse().ok()?;
    Some(format!("c,{slot},{character}"))
}

fn is_decision(line: &str) -> bool {
    line.starts_with("if ") || line.starts_with("unless ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const VARIABLES: &str = "0 number A = 0\n1 number B = 5 // a comment\n";

    fn sources(script: &str) -> Sources {
        let labels = ["cutscenes", "characters", "sounds", "music"];
        let labels = labels.map(|name| (format!("{name}.txt"), String::new()));
        let mut sources = Sources::from(labels);
        sources.insert("variables.txt".to_owned(), VARIABLES.to_owned());
        let script = format!("script 0x000 \"a\"\n{script}");
        sources.insert("scripts/a.txt".to_owned(), script);
        sources
    }

    /// Returns the places and targets of each segment's branches, with a sign for tests.
    fn branches(script: &str) -> Vec<String> {
        let file = compile(&sources(script)).unwrap();
        let file = ScriptFile::parse(&file).unwrap();
        let segments = file.groups[0].segments.iter().map(|segment| {
            let branches = segment.branches.iter().map(|branch| match branch {
                Some(branch) if branch.condition.is_some() => format!("?{}", branch.target),
                Some(branch) => branch.target.to_string(),
                None => "-".to_owned(),
            });
            branches.collect::<Vec<_>>().join(" ")
        });
        segments.collect()
    }

    fn mistake(script: &str) -> (usize, String) {
        match compile(&sources(script)) {
            Err(DecompError::Source { line, message, .. }) => (line, message),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn blocks_become_branches() {
        let script = "
            +0:
            loop {
                +1 [30]:
                unless A == 1 {
                    +2:
                    if A == 2 or B == 2 { // a comment
                        break
                    } else if B == A {
                        go to +5
                    }
                    +3:
                    check A > 0
                }
                +4 [0]:
            }
            +5:
            return";

        let expected = [
            "- - 1 -",
            "2 - - ?4",
            "?5 ?5 ?5 3",
            "- ?4 4 -",
            "1 - - -",
            "- - - -",
        ];
        assert_eq!(branches(script), expected);
    }

    #[test]
    fn mistakes_name_their_line() {
        assert_eq!(mistake("+0:\nC = 1").0, 3);
        assert_eq!(mistake("+0:\n+2:").1, "segment +1 is missing");
        assert_eq!(mistake("+0:\nbreak").1, "this is not in a loop");
        assert_eq!(mistake("+0:\n> caf\u{e9}").0, 3);
        assert_eq!(
            mistake("+0:\nif A == 1 {\n+1:\n").1,
            "a closing bracket is missing"
        );
        assert_eq!(mistake("+0:\ngo to +7").1, "there is no segment +7");
    }
}
