use perihelion_script::{
    Arm, Block, Command, Condition, Node, Operand, Phrasing, Requirement, Script, TextPart, Way,
    glyph_character, structure,
};

use crate::{
    DecompError, Exit, ScriptFile, Segment, Sources, labels,
    notation::Notation,
    resolve::default_slots,
    variables::{Definition, write_variables},
};

/// Turns a script file into source files, with names for what it refers to in comments.
///
/// This fails if the source would not give the same script file again.
pub fn decompile(script: &Script, phrasing: &Phrasing) -> Result<Sources, DecompError> {
    let file = ScriptFile::parse(script.data())?;
    let definitions = file.variables.iter().cloned().map(Definition::new);
    let definitions: Vec<_> = definitions.collect();

    let mut sources = write_scripts(&file, script, phrasing, &definitions)?;
    write_variables(&definitions, &mut sources);
    labels::write_labels(&file.labels, phrasing, &mut sources);

    let again = crate::compile(&sources)?;
    if again != script.data() {
        let same = again
            .iter()
            .zip(script.data())
            .take_while(|(one, other)| one == other);
        return Err(DecompError::Inexact(same.count()));
    }
    Ok(sources)
}

/// Writes the source of every script, with some names for the variables.
pub fn write_scripts(
    file: &ScriptFile,
    script: &Script,
    phrasing: &Phrasing,
    definitions: &[Definition],
) -> Result<Sources, DecompError> {
    let notation = Notation::new(definitions);
    let mut sources = Sources::new();

    for (group, id) in file.groups.iter().zip(0..) {
        let start = script.group_start(id).ok_or(DecompError::Truncated)?;
        let segments = &script.segments()[start..start + group.segments.len()];
        let nodes = nodes(segments, &group.segments);

        let mut writer = Writer {
            script,
            phrasing,
            id,
            notation: &notation,
            segments: &group.segments,
            start,
            nodes: &nodes,
            depth: 0,
            text: String::new(),
        };
        writer.write(&structure(&nodes));
        for node in (0..nodes.len()).filter(|node| nodes[*node].is_brief) {
            writer.segment(node);
        }

        let name = phrasing.translations.group(id).unwrap_or_default();
        let text = format!(
            "// {name}\nscript {id:#05x} \"{}\"\n\n{}",
            group.name, writer.text
        );
        sources.insert(path(id, name), text);
    }
    Ok(sources)
}

/// Describes where the segments of a script lead.
fn nodes(segments: &[perihelion_script::Segment], records: &[Segment]) -> Vec<Node> {
    let ways: Vec<_> = segments
        .iter()
        .map(perihelion_script::Segment::ways)
        .collect();
    let mut sources = vec![0; segments.len()];
    for target in ways.iter().flatten().filter_map(|way| way.target) {
        sources[target] += 1;
    }

    // Ends that several segments share stand after everything else, to keep the rest flat.
    let is_shared = |node: usize| node > 0 && sources[node] > 1 && records[node].only_ends();
    let nodes = ways.into_iter().enumerate();
    nodes
        .map(|(node, ways)| Node {
            ways,
            is_brief: is_shared(node),
            is_choice: false,
        })
        .collect()
}

/// Returns the path of a script's file. The part before a slash in its name becomes a directory.
fn path(id: u16, name: &str) -> String {
    let (kind, name) = name.split_once(" / ").unwrap_or(("other", name));
    let [kind, name] = [kind, name].map(|part| {
        let words = part.split(|character: char| !character.is_ascii_alphanumeric());
        let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
        words.join("-").to_lowercase()
    });
    format!("scripts/{kind}/{name}-{id:#05x}.txt")
}

/// Writes the source of one script.
struct Writer<'script> {
    script: &'script Script,
    phrasing: &'script Phrasing,
    /// Number of the script.
    id: u16,
    notation: &'script Notation,
    segments: &'script [Segment],
    /// Number of the first segment.
    start: usize,
    nodes: &'script [Node],
    depth: usize,
    text: String,
}

/// A line of a segment, without the comment at its end.
struct Line {
    text: String,
    note: Option<String>,
    /// The commands that it stands for, as long as more can follow in the same line.
    codes: Vec<Vec<u8>>,
}

/// A part of a segment's text.
enum Piece<'text> {
    Glyph(char),
    Code(&'text [u8]),
}

impl<'script> Writer<'script> {
    fn write(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Segment(node) if self.nodes[*node].is_brief => self.go(*node),
                Block::Segment(node) => self.segment(*node),
                Block::If {
                    owner,
                    arms,
                    otherwise,
                } => self.decision(*owner, arms, otherwise),
                Block::Loop(body) => {
                    self.line("loop {", None);
                    self.nested(body);
                    self.line("}", None);
                }
                Block::Go { target, .. } => self.go(*target),
                Block::Break(_) => self.line("break", None),
                Block::Continue(_) => self.line("continue", None),
                Block::Stop(_) => self.line("stop", None),
                Block::Choose { .. } => unreachable!("no node is marked as a choice"),
            }
        }
    }

    fn nested(&mut self, blocks: &[Block]) {
        self.depth += 1;
        self.write(blocks);
        self.depth -= 1;
    }

    fn line(&mut self, text: &str, note: Option<String>) {
        self.text.push_str(&"    ".repeat(self.depth));
        self.text.push_str(text);
        if let Some(note) = note.filter(|note| !note.is_empty()) {
            self.text.push_str(&format!(" // {note}"));
        }
        self.text.push('\n');
    }

    fn go(&mut self, node: usize) {
        let segment = &self.segments[node];
        let note = match segment.exit {
            Exit::Return if segment.only_ends() => Some("return".to_owned()),
            Exit::Scene if segment.only_ends() => Some(format!(
                "leave for {}",
                self.phrasing.route(self.id, segment.route)
            )),
            _ => None,
        };
        self.line(&format!("go to +{node}"), note);
    }

    fn segment(&mut self, node: usize) {
        let segment = &self.segments[node];
        let ways = &self.nodes[node].ways;

        // The order in which the source gives the branches: those with tests, then the last one.
        let enabled: Vec<_> = (0..4)
            .filter(|slot| segment.branches[*slot].is_some())
            .collect();
        let used = ways.iter().flat_map(|way| &way.branches);
        let slots: Vec<_> = used.map(|branch| enabled[*branch]).collect();
        let places = if slots == default_slots(slots.len()) {
            String::new()
        } else {
            let digits: String = slots.iter().map(ToString::to_string).collect();
            format!(" [{digits}]")
        };
        self.line(&format!("+{node}{places}:"), None);

        for line in self.lines(&segment.text) {
            self.line(&line.text, line.note);
        }

        if segment.exit == Exit::None
            && let Some(group) = segment.call
        {
            let name = self.phrasing.translations.group(group).map(str::to_owned);
            self.line(&format!("call {group:#05x}"), name);
        }
        match segment.exit {
            Exit::None => {}
            Exit::Return => self.line("return", None),
            Exit::Scene => {
                let name = self.phrasing.readers.of(self.id).name(segment.route);
                self.line(&format!("leave for {}", segment.route), name);
            }
        }

        if segment.exit != Exit::None
            && let Some(group) = segment.call
        {
            self.line(&format!("ignored call {group:#05x}"), None);
        }
        if segment.exit != Exit::Scene && segment.route != 0 {
            self.line(&format!("ignored route {}", segment.route), None);
        }
        for slot in enabled.iter().filter(|slot| !slots.contains(slot)) {
            let Some(branch) = &segment.branches[*slot] else {
                continue;
            };
            let guard = branch.condition.as_ref();
            let guard = guard.map(|guard| format!(" if {}", self.notation.condition(guard)));
            let guard = guard.unwrap_or_default();
            self.line(
                &format!("ignored branch {slot} to +{}{guard}", branch.target),
                None,
            );
        }

        // The last way is taken in any case, so these tests change nothing.
        for condition in ways
            .last()
            .map(|way| self.conditions(node, way))
            .unwrap_or_default()
        {
            let note = Some("makes no difference".to_owned());
            self.line(
                &format!("check {}", self.notation.condition(condition)),
                note,
            );
        }
    }

    /// Returns the conditions of the branches that lead one way.
    fn conditions(&self, node: usize, way: &Way) -> Vec<&'script Condition> {
        let script = self.script;
        let branches = &script.segments()[self.start + node].branches;
        let ids = way
            .branches
            .iter()
            .filter_map(|branch| branches[*branch].condition);
        ids.map(|id| &script.conditions()[id]).collect()
    }

    fn decision(&mut self, owner: usize, arms: &[Arm], otherwise: &[Block]) {
        let notation = self.notation;
        let options = self.options(owner);

        for (position, arm) in arms.iter().enumerate() {
            let conditions = self.conditions(owner, &self.nodes[owner].ways[arm.way]);
            let word = if arm.is_negated { "unless" } else { "if" };
            let start = if position == 0 { "" } else { "} else " };
            let text = format!("{start}{word} {} {{", notation.conditions(&conditions));

            let way = if arm.is_negated { arm.way + 1 } else { arm.way };
            let note = options
                .get(way)
                .cloned()
                .unwrap_or_else(|| self.values(&conditions));
            self.line(&text, Some(note));
            self.nested(&arm.body);
        }

        if !otherwise.is_empty() {
            self.line("} else {", options.last().cloned());
            self.nested(otherwise);
        }
        self.line("}", None);
    }

    /// Names what conditions compare variables with.
    fn values(&self, conditions: &[&Condition]) -> String {
        let comparisons = conditions
            .iter()
            .flat_map(|condition| &condition.comparisons);
        let names = comparisons.filter_map(|comparison| {
            self.phrasing
                .value_name(self.script, comparison.left, comparison.right)
        });
        names.collect::<Vec<_>>().join(", ")
    }

    /// Returns the texts of the options that lead each way, if the player's choice decides that.
    fn options(&self, node: usize) -> Vec<String> {
        let lines = self.lines(&self.segments[node].text);
        let texts: Vec<_> = lines
            .iter()
            .filter_map(|line| line.text.strip_prefix("* "))
            .collect();
        let mut left: Vec<_> = (0..texts.len()).collect();
        let mut found = Vec::new();

        for way in &self.nodes[node].ways {
            let mut options = Vec::new();
            for branch in &way.branches {
                let requirement = Requirement {
                    owner: self.start + node,
                    branch: *branch,
                };
                let Some(chosen) = self.script.options_for(requirement) else {
                    return Vec::new();
                };
                options.extend(chosen);
            }
            left.retain(|option| !options.contains(option));
            found.push(options);
        }

        // The last way is for whatever the others leave.
        if let Some(last) = found.last_mut() {
            last.extend(left);
        }
        let names = found.iter().map(|options| {
            let names = options
                .iter()
                .filter_map(|option| texts.get(*option).copied());
            names.collect::<Vec<_>>().join(" / ")
        });
        names.collect()
    }

    /// Writes the commands and the text of a segment.
    fn lines(&self, text: &[u8]) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        let mut shown = String::new();
        let mut is_open = false;

        for piece in pieces(text) {
            let code = match piece {
                Piece::Glyph(glyph) => {
                    shown.push(glyph);
                    is_open = true;
                    continue;
                }
                Piece::Code(code) => code,
            };
            let inline = str::from_utf8(code).ok();
            if let Some(inline) = inline.and_then(|code| self.notation.inline(code)) {
                shown.push_str(&format!("{{{inline}}}"));
                is_open = true;
                continue;
            }

            let ending = match code {
                b"n" => Some(("> ", "")),
                b"r" => Some(("> ", " \u{25bc}")),
                b"x" => Some(("* ", "")),
                _ if is_open => {
                    lines.push(Line::shown("> ", &std::mem::take(&mut shown), "\\"));
                    None
                }
                _ => None,
            };
            is_open = false;
            if let Some((start, end)) = ending {
                lines.push(Line::shown(start, &std::mem::take(&mut shown), end));
                continue;
            }

            let last = lines.last_mut().filter(|line| !line.codes.is_empty());
            if code != b"z" {
                let line = self.command(code);
                match last.and_then(|last| Some((last.joined(&line, self.notation)?, last))) {
                    Some((joined, last)) => *last = joined,
                    None => lines.push(line),
                }
                continue;
            }
            match last {
                Some(line) => {
                    line.text.push_str(" ;");
                    line.codes.clear();
                }
                None => lines.push(Line {
                    text: ";".to_owned(),
                    note: None,
                    codes: Vec::new(),
                }),
            }
        }

        if is_open {
            lines.push(Line::shown("> ", &shown, "\\"));
        }
        lines
    }

    fn command(&self, code: &[u8]) -> Line {
        let part = TextPart::from_code(&[b"[\\", code, b"]"].concat());
        let (text, note) = match &part {
            Some(TextPart::Portrait { slot, character }) => {
                let name = self.phrasing.speaker(*character);
                (Some(format!("{name} ({slot}, {character}):")), None)
            }
            Some(TextPart::Speaker(character)) => {
                let name = self.phrasing.speaker(*character);
                (Some(format!("{name} (2, {character}):")), None)
            }
            Some(part) => (None, self.note(part)),
            None => (None, None),
        };

        Line {
            text: text.unwrap_or_else(|| self.notation.command(code)),
            note,
            codes: vec![code.to_vec()],
        }
    }

    /// Names what a command refers to by a number.
    fn note(&self, part: &TextPart) -> Option<String> {
        let names = &self.phrasing.translations;
        let name = match part {
            TextPart::HidePortrait(character) => return Some(self.phrasing.speaker(*character)),
            TextPart::Cutscene { id, .. } => names.cutscene(*id),
            TextPart::SoundEffect(id) | TextPart::StopSoundEffect { id, .. } => names.sound(*id),
            TextPart::Command(Command::PlayMusic(id)) => names.music(*id),
            TextPart::Command(Command::PlayMusicFrom(Operand::Literal(id))) => names.music(*id),
            TextPart::Command(command) => return self.phrasing.names_in(self.script, command),
            _ => None,
        };
        name.map(str::to_owned)
    }
}

impl Line {
    /// Writes text that the player sees. A space at its end gets a visible sign.
    fn shown(start: &str, text: &str, end: &str) -> Self {
        let text = match text.strip_suffix(' ') {
            Some(text) => format!("{text}\u{2423}"),
            None => text.to_owned(),
        };
        Self {
            text: match text.as_str() {
                "" => format!("{start}{}", end.trim_start()).trim_end().to_owned(),
                _ => format!("{start}{text}{end}"),
            },
            note: None,
            codes: Vec::new(),
        }
    }

    /// Puts the next line into this one, if both compute the same value and at most one has a note.
    fn joined(&self, next: &Self, notation: &Notation) -> Option<Self> {
        if self.note.is_some() && next.note.is_some() {
            return None;
        }
        let codes = [self.codes.as_slice(), &next.codes].concat();
        Some(Self {
            text: notation.joined(&codes)?,
            note: self.note.clone().or_else(|| next.note.clone()),
            codes,
        })
    }
}

/// Splits the text of a segment into characters and codes, which are given without their brackets.
fn pieces(mut text: &[u8]) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    while let [first, second, rest @ ..] = text {
        if [*first, *second] != *b"[\\" {
            pieces.push(Piece::Glyph(glyph_character(*second)));
            text = rest;
            continue;
        }

        let end = rest
            .iter()
            .position(|byte| *byte == b']')
            .unwrap_or(rest.len());
        pieces.push(Piece::Code(&rest[..end]));
        text = rest.get(end + 1..).unwrap_or_default();
    }
    pieces
}
