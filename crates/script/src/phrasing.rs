use std::fmt::Display;

use crate::{
    Annotations, BinaryOp, ColumnNames, Command, Condition, Join, Labels, Operand, Relation,
    RouteReader, RouteReaders, Script, SpeakerNames, Table, TextPart, Translations, VariableNames,
    table_behind,
};

/// Name of the value 1 of a variable that is only true or false.
pub const TRUE: &str = "true";
/// Name of the value 0 of a variable that is only true or false.
pub const FALSE: &str = "false";

/// A readable line that describes part of a segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// The character who says the lines that follow.
    Speaker(String),
    /// A line of dialogue.
    Text(String),
    /// The start of a list of choices, with the variable that receives the selection.
    Choose(String),
    /// One of the choices.
    Choice(String),
    /// A cutscene or still background.
    Cutscene {
        /** Which of the two layers to replace. */
        layer: usize,
        /** Cutscene number. */
        id: i32,
        /** Whether the text waits for the change to complete. */
        wait: bool,
    },
    /// A command that also exists outside of dialogue.
    Command(Command),
    /// Anything else that happens during dialogue.
    Direction(String),
}

/// Describes scripts in words, using the names of the things they refer to.
#[derive(Debug, Clone)]
pub struct Phrasing {
    /// Names of variables.
    pub variables: VariableNames,
    /// Names on nameplates.
    pub speakers: SpeakerNames,
    /// Who the characters in dialogue are.
    pub labels: Labels,
    /// Names of everything else.
    pub translations: Translations,
    /// Names of the columns of tables.
    pub columns: ColumnNames,
    /// Who reads the routes of each script.
    pub readers: RouteReaders,
    /// What the reader knows about variables. Their names replace those of the developers.
    pub annotations: Annotations,
}

impl Phrasing {
    /// Uses the developers' names for variables, the game's names for people, and translations for the rest.
    pub fn new(
        script: &Script,
        variables: VariableNames,
        speakers: SpeakerNames,
    ) -> serde_json::Result<Self> {
        Ok(Self {
            columns: ColumnNames::new(script, &variables),
            readers: RouteReaders::of_script(script),
            variables,
            speakers,
            labels: script.labels().clone(),
            translations: Translations::read()?,
            annotations: Annotations::default(),
        })
    }

    /// Uses the reader's names where there are any.
    #[must_use]
    pub fn annotated(self, annotations: Annotations) -> Self {
        Self {
            annotations,
            ..self
        }
    }

    /// Lays out a segment's commands and dialogue in the order they are read.
    pub fn lines(&self, parts: &[TextPart]) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut text = String::new();
        let mut speaker = None;
        let mut choosing = false;

        for part in parts {
            match part {
                TextPart::Text(part) => text.push_str(part),
                TextPart::Number(value) => text.push_str(&format!("{{{}}}", self.operand(*value))),
                TextPart::CharacterName(value) => {
                    text.push_str(&format!("{{name of character {}}}", self.operand(*value)));
                }
                TextPart::ShipName(_) => text.push_str("{ship name}"),
                TextPart::NewLine if choosing => text.push(' '),
                TextPart::Colour(_) => {}
                TextPart::ChoiceEnd => lines.push(Line::Choice(std::mem::take(&mut text))),
                TextPart::PageEnd => {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push('\u{25bc}');
                    end_line(&mut lines, &mut speaker, &mut text);
                }
                _ => {
                    end_line(&mut lines, &mut speaker, &mut text);
                    lines.extend(self.line(part));
                }
            }

            match part {
                TextPart::Portrait { character, .. } | TextPart::Speaker(character) => {
                    speaker = Some(self.speaker(*character));
                }
                TextPart::HidePortraits | TextPart::ClearSpeaker => speaker = None,
                TextPart::ChoiceStart { .. } => choosing = true,
                _ => {}
            }
        }

        end_line(&mut lines, &mut speaker, &mut text);
        lines
    }

    /// Describes an element that is not part of a line of text.
    fn line(&self, part: &TextPart) -> Option<Line> {
        let direction = match part {
            TextPart::ChoiceStart { result, .. } => {
                return Some(Line::Choose(self.operand(*result)));
            }
            TextPart::Cutscene { layer, id, wait } => {
                return Some(Line::Cutscene {
                    layer: *layer,
                    id: *id,
                    wait: *wait,
                });
            }
            TextPart::Command(command) => return Some(Line::Command(command.clone())),
            TextPart::HidePortrait(character) => format!("hide {}", self.speaker(*character)),
            TextPart::SoundEffect(id) => {
                format!(
                    "play sound effect {}",
                    labelled(id, self.translations.sound(*id))
                )
            }
            TextPart::StopSoundEffect { id, fade } => format!(
                "stop sound effect {} over {fade} frames",
                labelled(id, self.translations.sound(*id))
            ),
            TextPart::RecordedMusic {
                ends: Operand::Literal(0),
                recording,
            } => format!("play recording {} as music", self.operand(*recording)),
            TextPart::RecordedMusic {
                ends: Operand::Literal(1),
                ..
            } => "end the recording that plays as music".to_owned(),
            TextPart::RecordedMusic { ends, recording } => format!(
                "play recording {} as music, or end it if {} == 1",
                self.operand(*recording),
                self.operand(*ends)
            ),
            TextPart::Pictures(pictures) => {
                format!("cutscene 0 = files {}", self.operands(pictures))
            }
            TextPart::ShipPicture => "cutscene 0 = flagship bridge".to_owned(),
            TextPart::Window(Operand::Literal(shown)) => {
                let action = if *shown == 1 { "show" } else { "hide" };
                format!("{action} dialogue window")
            }
            TextPart::Window(shown) => {
                format!("show dialogue window if {} == 1", self.operand(*shown))
            }
            TextPart::Shake(strength) => {
                format!("shake screen, strength {}", self.operand(*strength))
            }
            TextPart::Pause { steps, skippable } => {
                let note = if *skippable { "" } else { ", always" };
                format!("pause for {} characters{note}", self.operand(*steps))
            }
            _ => return None,
        };

        Some(Line::Direction(direction))
    }

    /// Returns the name of the character that dialogue refers to by a number.
    pub fn speaker(&self, number: i32) -> String {
        let character = self.labels.character(number);

        character
            .and_then(|character| self.speakers.get(character.nameplate))
            .map_or_else(|| format!("character {number}"), str::to_owned)
    }

    /// Returns the name of what a row of a table describes.
    pub fn row(&self, table: Table, row: i32) -> Option<&str> {
        match table {
            Table::Character => self.speakers.of_character(row),
            _ => self.translations.row(table, row),
        }
    }

    /// Returns the number and name of a script group.
    pub fn group(&self, group: u16) -> String {
        labelled(format_args!("{group:#x}"), self.translations.group(group))
    }

    /// Returns the number and name of a cutscene.
    pub fn cutscene(&self, id: i32) -> String {
        labelled(id, self.translations.cutscene(id))
    }

    /// Returns the number of a route with which a script group leaves, and what it means there.
    pub fn route(&self, group: u16, route: u16) -> String {
        let reader = self.readers.of(group);
        let kind = match reader {
            RouteReader::Router => "scene",
            _ => "route",
        };
        labelled(
            format_args!("{kind} {route}"),
            reader.name(route).as_deref(),
        )
    }

    /// Returns the name of what a value stands for in a certain variable, such as a person or a place.
    pub fn value_name(&self, script: &Script, variable: Operand, value: Operand) -> Option<&str> {
        let Operand::Variable(id) = variable else {
            return None;
        };
        let table = table_behind(self.variables.get(id)?)?;
        self.row(table, script.fixed_value(value)?)
    }

    /// Returns the names of what a command refers to by numbers.
    pub fn names_in(&self, script: &Script, command: &Command) -> Option<String> {
        let names = match *command {
            Command::Assign { target, value } => [self.value_name(script, target, value), None],
            Command::ReadTable { table, row, .. } => {
                [self.row(table, script.fixed_value(row)?), None]
            }
            Command::WriteTable {
                value,
                table,
                row,
                column,
            } => {
                let named = script.fixed_value(row).and_then(|row| self.row(table, row));
                [named, self.value_name(script, column, value)]
            }
            Command::WriteNative {
                selector: Operand::Literal(1),
                first,
                ..
            } => [self.row(Table::Ship, script.fixed_value(first)?), None],
            Command::WriteNative {
                selector: Operand::Literal(0) | Operand::Variable(1280),
                first,
                ..
            } => [self.row(Table::Character, script.fixed_value(first)?), None],
            Command::UpdateUnlocks([Operand::Literal(0), _, place, _]) => {
                [self.row(Table::MapS, script.fixed_value(place)?), None]
            }
            _ => return None,
        };

        let names: Vec<_> = names.into_iter().flatten().collect();
        (!names.is_empty()).then(|| names.join(", "))
    }

    /// Describes a line in one line of text.
    pub(crate) fn describe(&self, line: &Line) -> String {
        match line {
            Line::Speaker(name) => format!("{name}:"),
            Line::Choose(result) => format!("choose {result}:"),
            Line::Text(text) | Line::Choice(text) | Line::Direction(text) => text.clone(),
            Line::Cutscene { layer, id, wait } => {
                let wait = if *wait { "" } else { ", without waiting" };
                format!("cutscene {layer} = {}{wait}", self.cutscene(*id))
            }
            Line::Command(command) => self.command(command),
        }
    }

    /// Describes a condition.
    pub fn condition(&self, condition: &Condition) -> String {
        condition.describe(|operand, other| self.value(operand, other))
    }

    /// Describes a command.
    pub fn command(&self, command: &Command) -> String {
        match command {
            Command::Assign { target, value } => {
                format!(
                    "{} = {}",
                    self.operand(*target),
                    self.value(*value, *target)
                )
            }
            Command::Compute {
                target,
                left,
                op,
                right,
            } => {
                let op = op.symbol();
                format!(
                    "{} = {} {op} {}",
                    self.operand(*target),
                    self.operand(*left),
                    self.operand(*right)
                )
            }
            Command::ReadTable {
                target,
                table,
                row,
                column,
            } => format!(
                "{} = {table:?}[{}][{}]",
                self.operand(*target),
                self.operand(*row),
                self.operand(*column)
            ),
            Command::WriteTable {
                value,
                table,
                row,
                column,
            } => format!(
                "{table:?}[{}][{}] = {}",
                self.operand(*row),
                self.operand(*column),
                self.value(*value, *column)
            ),
            Command::CopyPartyRow { from, to } => {
                format!(
                    "Party[{}] = Party[{}]",
                    self.operand(*to),
                    self.operand(*from)
                )
            }
            Command::PlayMusic(id) => {
                format!("play music {}", labelled(id, self.translations.music(*id)))
            }
            Command::PlayMusicFrom(value) => format!("play music {}", self.operand(*value)),
            Command::StopMusic { fade } => format!("stop music over {fade} frames"),
            Command::PlayRecording(id) => format!("play recording {id}"),
            Command::StopRecording => "stop recording".to_owned(),
            Command::SetParameter { index, value } => {
                let fade = if *index == 0 { "cutscene" } else { "music" };
                format!("{fade} fade = {}", self.operand(*value))
            }
            Command::QueueBattleEffect(values) => self.battle_effect(*values),
            Command::PrepareEnemies(table) => format!("prepare enemies {}", self.operand(*table)),
            Command::LoadArea {
                selector: Operand::Literal(0),
                area,
            } => format!("load area {}", self.operand(*area)),
            Command::LoadArea { selector, area } => {
                format!(
                    "load area {} if {} == 0",
                    self.operand(*area),
                    self.operand(*selector)
                )
            }
            Command::ReadNative {
                selector,
                target,
                index,
            } => format!(
                "{} = {}[{}]",
                self.operand(*target),
                self.native(*selector),
                self.operand(*index)
            ),
            Command::WriteNative {
                selector: Operand::Literal(2),
                first,
                second,
                record: Some(record),
            } => format!(
                "OwnShip[{}]: order {}, place {}",
                self.operand(*record),
                self.operand(*first),
                self.operand(*second)
            ),
            Command::WriteNative {
                selector,
                first,
                second,
                ..
            } => format!(
                "{}[{}] = {}",
                self.native(*selector),
                self.operand(*second),
                self.operand(*first)
            ),
            Command::UpdateUnlocks([Operand::Literal(0), target, place, _]) => format!(
                "{} = is place {} ahead",
                self.operand(*target),
                self.operand(*place)
            ),
            Command::UpdateUnlocks([Operand::Literal(1), ..]) => {
                "unlock crew and blueprints".to_owned()
            }
            Command::UpdateUnlocks([Operand::Literal(2), ..]) => "reset map display".to_owned(),
            Command::UpdateUnlocks(values) => {
                format!("update unlocks {}", self.operands(values))
            }
            Command::NoOperation(values) => format!("no-op {}", self.operands(values)),
            Command::Ignored(source) => source.clone(),
        }
    }

    /// Returns the name of the values that a selector stands for.
    fn native(&self, selector: Operand) -> String {
        match selector {
            // The scripts choose the posts with `IPD_W_JOB`, a constant of 0.
            Operand::Literal(0) | Operand::Variable(1280) => "Post".to_owned(),
            Operand::Literal(1) => "OwnShip".to_owned(),
            _ => format!("native {}", self.operand(selector)),
        }
    }

    /// Says what the battle shows, by the constant for the kind of effect.
    fn battle_effect(&self, effect: [Operand; 4]) -> String {
        const NONE: Operand = Operand::Literal(0);
        const HIT: Operand = Operand::Literal(1);
        const END_OF_EVENT: Operand = Operand::Variable(668);

        let [_, first, second, third] = effect.map(|operand| self.operand(operand));
        let Operand::Variable(kind) = effect[0] else {
            return format!("battle effect {}", self.operands(&effect));
        };

        match (kind, [effect[1], effect[2], effect[3]]) {
            (837, [END_OF_EVENT, NONE, NONE]) => "end battle event".to_owned(),
            (837, _) => format!("start battle event {first} at Party[{second}], variant {third}"),
            (838, _) => {
                format!("show shot from Party[{first}], weapon slot {second}, unused {third}")
            }
            (839, [_, _, NONE]) => format!("show miss of weapon {second} at Party[{first}]"),
            (839, [_, _, HIT]) => format!("show hit of weapon {second} on Party[{first}]"),
            (840, _) => format!("show damage {second} to Party[{first}] by weapon {third}"),
            (841, [_, NONE, NONE]) => format!("show Party[{first}] as wreck"),
            (842, [_, NONE, NONE]) => format!("show fighters leaving Party[{first}]"),
            (843, [_, NONE, NONE]) => format!("show fighters returning to Party[{first}]"),
            (844, [_, _, NONE]) => {
                format!("show anti-air fire from Party[{first}], weapon slot {second}")
            }
            (688, [_, _, NONE]) => format!("show damage {second} to Party[{first}] by fighters"),
            (1352, [_, _, NONE]) => format!("show repair {second} of Party[{first}]"),
            (1656, [_, NONE, NONE]) => format!("show Party[{first}] intact again"),
            _ => format!("battle effect {}", self.operands(&effect)),
        }
    }

    fn operands(&self, operands: &[Operand]) -> String {
        operands
            .iter()
            .map(|operand| self.operand(*operand))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Returns a number, or the name of a variable.
    pub fn operand(&self, operand: Operand) -> String {
        let id = match operand {
            Operand::Literal(value) => return value.to_string(),
            Operand::Variable(id) => id,
        };

        let own = self.annotations.variables.get(&id);
        let own = own.map(|annotation| annotation.name.as_str());
        own.or_else(|| self.variables.get(id))
            .map_or_else(|| format!("variable_{id}"), str::to_owned)
    }

    /// Returns the name of a variable, or of a value that another variable is set to or compared
    /// with. Values without a name are numbers.
    pub fn value(&self, value: Operand, of: Operand) -> String {
        let named = match (value, of) {
            (Operand::Literal(value), Operand::Variable(id)) => self.annotations.value(id, value),
            _ => None,
        };
        named.map_or_else(|| self.operand(value), str::to_owned)
    }
}

impl Condition {
    /// Describes the condition, with a name for each operand, given the one that it is compared with.
    ///
    /// Each comparison can decide it at once, so whatever follows an "and" belongs together. If a value is
    /// called [`TRUE`] or [`FALSE`], a test for it is written in short: `A` or `!A`.
    pub fn describe(&self, name: impl Fn(Operand, Operand) -> String) -> String {
        let mut text = String::new();
        let mut open = 0;

        for (position, comparison) in self.comparisons.iter().enumerate() {
            let after = self.comparisons.get(position + 1);
            let groups =
                comparison.join == Join::And && after.is_some_and(|next| next.join == Join::Or);
            let left = name(comparison.left, comparison.right);
            let right = name(comparison.right, comparison.left);
            text.push_str(&match (comparison.relation, right.as_str()) {
                (Relation::Equal, TRUE) => left,
                (Relation::Equal, FALSE) => format!("!{left}"),
                (relation, _) => format!("{left} {} {right}", relation.symbol()),
            });
            text.push_str(match comparison.join {
                Join::Last => "",
                Join::Or => " || ",
                Join::And => " && ",
                Join::Discard => " (ignored), ",
            });
            if groups {
                text.push('(');
                open += 1;
            }
        }

        text.push_str(&")".repeat(open));
        text
    }
}

impl BinaryOp {
    /// Returns the operator as it is usually written.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
            Self::Remainder => "%",
            Self::Percent => "percent",
        }
    }
}

impl Relation {
    /// Returns the operator as it is usually written.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Equal => "==",
            Self::NotEqual => "!=",
            Self::AtLeast => ">=",
            Self::AtMost => "<=",
            Self::Greater => ">",
            Self::Less => "<",
            Self::Never => "never",
        }
    }
}

/// Finishes a line of dialogue, naming the speaker if that has changed.
fn end_line(lines: &mut Vec<Line>, speaker: &mut Option<String>, text: &mut String) {
    if text.is_empty() {
        return;
    }

    lines.extend(speaker.take().map(Line::Speaker));
    lines.push(Line::Text(std::mem::take(text)));
}

fn labelled(id: impl Display, label: Option<&str>) -> String {
    label.map_or_else(|| id.to_string(), |label| format!("{id} ({label})"))
}
