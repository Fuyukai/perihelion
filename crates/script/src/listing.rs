use std::fmt::{self, Display, Formatter};

use crate::{
    BinaryOp, Command, Condition, Join, Operand, Relation, Script, Segment, SpeakerNames, TextPart,
    Transfer, VariableNames, route_name,
};

/// A readable listing of one script group.
#[derive(Debug, Clone, Copy)]
pub struct Listing<'script> {
    script: &'script Script,
    names: &'script VariableNames,
    speakers: &'script SpeakerNames,
    group: u16,
}

impl<'script> Listing<'script> {
    /// Prepares the listing of a group.
    pub const fn new(
        script: &'script Script,
        names: &'script VariableNames,
        speakers: &'script SpeakerNames,
        group: u16,
    ) -> Self {
        Self {
            script,
            names,
            speakers,
            group,
        }
    }

    fn write_segment(&self, f: &mut Formatter<'_>, segment: &Segment) -> fmt::Result {
        self.write_text(f, &TextPart::parse(self.script.source(segment)))?;

        match segment.transfer {
            Transfer::None => {}
            Transfer::Call(group) => writeln!(f, "    call {}", self.group_name(group))?,
            Transfer::Jump(group) => {
                return writeln!(f, "    jump to {}", self.group_name(group));
            }
            Transfer::Return => return writeln!(f, "    return"),
            Transfer::Scene(route) => return writeln!(f, "    leave for {}", scene_name(route)),
            Transfer::SpecialScene { route, parameter } => {
                return writeln!(f, "    leave for {} with {parameter}", scene_name(route));
            }
        }

        let mut guarded = false;
        for branch in &segment.branches {
            let Some(condition) = branch.condition else {
                continue;
            };

            guarded = true;
            write!(f, "    if ")?;
            self.write_condition(f, &self.script.conditions()[condition])?;
            writeln!(f, " -> +{}", branch.offset)?;
        }

        let otherwise = if guarded { "else " } else { "" };
        match segment
            .branches
            .iter()
            .rfind(|branch| branch.condition.is_none())
        {
            Some(branch) => writeln!(f, "    {otherwise}-> +{}", branch.offset),
            None => writeln!(f, "    {otherwise}stop"),
        }
    }

    /// Writes commands and dialogue, with the dialogue laid out as it is read.
    fn write_text(&self, f: &mut Formatter<'_>, parts: &[TextPart]) -> fmt::Result {
        let mut line = String::new();
        let mut speaker = None;
        let mut choice = None;

        for part in parts {
            match part {
                TextPart::Text(text) => line.push_str(text),
                TextPart::Number(value) => line.push_str(&format!("{{{}}}", self.name(*value))),
                TextPart::CharacterName(value) => {
                    line.push_str(&format!("{{name of character {}}}", self.name(*value)));
                }
                TextPart::ShipName(_) => line.push_str("{ship name}"),
                TextPart::NewLine if choice.is_some() => line.push(' '),
                TextPart::Colour(_) => {}
                TextPart::ChoiceEnd => {
                    let index = choice.unwrap_or(0);
                    writeln!(f, "      {index}: {}", std::mem::take(&mut line))?;
                    choice = Some(index + 1);
                }
                TextPart::PageEnd => {
                    if !line.is_empty() {
                        line.push(' ');
                    }
                    line.push('\u{25bc}');
                    write_line(f, &mut speaker, &mut line)?;
                }
                _ => {
                    write_line(f, &mut speaker, &mut line)?;
                    self.write_part(f, part)?;
                }
            }

            match part {
                TextPart::Portrait { character, .. } | TextPart::Speaker(character) => {
                    speaker = Some(self.speaker_name(*character));
                }
                TextPart::HidePortraits | TextPart::ClearSpeaker => speaker = None,
                TextPart::ChoiceStart { .. } => choice = Some(0),
                _ => {}
            }
        }

        write_line(f, &mut speaker, &mut line)
    }

    /// Writes an element that is not part of a line of text.
    fn write_part(&self, f: &mut Formatter<'_>, part: &TextPart) -> fmt::Result {
        let labels = self.script.labels();

        match part {
            TextPart::HidePortrait(character) => {
                writeln!(f, "    hide {}", self.speaker_name(*character))
            }
            TextPart::ChoiceStart { result, .. } => {
                writeln!(f, "    choose {}:", self.name(*result))
            }
            TextPart::Background { layer, id, wait } => {
                write!(
                    f,
                    "    background {layer} = {}",
                    labelled(id, labels.background(*id))
                )?;
                writeln!(f, "{}", if *wait { "" } else { ", without waiting" })
            }
            TextPart::SoundEffect(id) => {
                writeln!(
                    f,
                    "    play sound effect {}",
                    labelled(id, labels.sound(*id))
                )
            }
            TextPart::StopSoundEffect { id, fade } => writeln!(
                f,
                "    stop sound effect {} over {fade} frames",
                labelled(id, labels.sound(*id))
            ),
            TextPart::Pictures(pictures) => {
                writeln!(f, "    background 0 = pictures {}", self.name_all(pictures))
            }
            TextPart::ShipPicture => {
                writeln!(f, "    background 0 = picture for the player's ship")
            }
            TextPart::Window(Operand::Literal(shown)) => {
                let action = if *shown == 1 { "show" } else { "hide" };
                writeln!(f, "    {action} dialogue window")
            }
            TextPart::Window(shown) => {
                writeln!(f, "    show dialogue window if {} == 1", self.name(*shown))
            }
            TextPart::Shake(strength) => {
                writeln!(f, "    shake screen, strength {}", self.name(*strength))
            }
            TextPart::Pause(frames) => writeln!(f, "    wait {} frames", self.name(*frames)),
            TextPart::Command(command) => self.write_command(f, command),
            _ => Ok(()),
        }
    }

    fn speaker_name(&self, character: i32) -> String {
        let Some(character) = self.script.labels().character(character) else {
            return format!("character {character}");
        };

        self.speakers
            .get(character.nameplate)
            .map_or_else(|| character.label.clone(), str::to_owned)
    }

    fn group_name(&self, group: u16) -> String {
        labelled(
            format_args!("{group:#x}"),
            self.script.labels().group(group),
        )
    }

    fn write_condition(&self, f: &mut Formatter<'_>, condition: &Condition) -> fmt::Result {
        for comparison in &condition.comparisons {
            let relation = match comparison.relation {
                Relation::Equal => "==",
                Relation::NotEqual => "!=",
                Relation::AtLeast => ">=",
                Relation::AtMost => "<=",
                Relation::Greater => ">",
                Relation::Less => "<",
                Relation::Never => "never",
            };

            write!(
                f,
                "{} {relation} {}",
                self.name(comparison.left),
                self.name(comparison.right)
            )?;
            match comparison.join {
                Join::Last => {}
                Join::Or => write!(f, " || ")?,
                Join::And => write!(f, " && ")?,
                Join::Discard => write!(f, " (ignored), ")?,
            }
        }

        Ok(())
    }

    fn write_command(&self, f: &mut Formatter<'_>, command: &Command) -> fmt::Result {
        write!(f, "    ")?;
        match command {
            Command::Assign { target, value } => {
                writeln!(f, "{} = {}", self.name(*target), self.name(*value))
            }
            Command::Compute {
                target,
                left,
                op,
                right,
            } => {
                let op = match op {
                    BinaryOp::Add => "+",
                    BinaryOp::Subtract => "-",
                    BinaryOp::Multiply => "*",
                    BinaryOp::Divide => "/",
                    BinaryOp::Remainder => "%",
                    BinaryOp::Percent => "percent",
                };
                writeln!(
                    f,
                    "{} = {} {op} {}",
                    self.name(*target),
                    self.name(*left),
                    self.name(*right)
                )
            }
            Command::ReadTable {
                target,
                table,
                row,
                column,
            } => writeln!(
                f,
                "{} = {table:?}[{}][{}]",
                self.name(*target),
                self.name(*row),
                self.name(*column)
            ),
            Command::WriteTable {
                value,
                table,
                row,
                column,
            } => writeln!(
                f,
                "{table:?}[{}][{}] = {}",
                self.name(*row),
                self.name(*column),
                self.name(*value)
            ),
            Command::CopyPartyRow { from, to } => {
                writeln!(f, "Party[{}] = Party[{}]", self.name(*to), self.name(*from))
            }
            Command::PlayMusic(id) => writeln!(
                f,
                "play music {}",
                labelled(id, self.script.labels().music(*id))
            ),
            Command::PlayMusicFrom(value) => writeln!(f, "play music {}", self.name(*value)),
            Command::StopMusic { fade } => writeln!(f, "stop music over {fade} frames"),
            Command::PlaySound(id) => writeln!(f, "play sound {id}"),
            Command::StopSound(mode) => writeln!(f, "stop sound, mode {mode}"),
            Command::SetParameter { index, value } => {
                writeln!(f, "parameter {index} = {}", self.name(*value))
            }
            Command::QueueBattleEffect(values) => {
                writeln!(f, "battle effect {}", self.name_all(values))
            }
            Command::PrepareEnemies(table) => writeln!(f, "prepare enemies {}", self.name(*table)),
            Command::LoadArea { selector, area } => {
                writeln!(
                    f,
                    "load area {} if {} == 0",
                    self.name(*area),
                    self.name(*selector)
                )
            }
            Command::ReadNative {
                selector,
                target,
                index,
            } => writeln!(
                f,
                "{} = native {}[{}]",
                self.name(*target),
                self.name(*selector),
                self.name(*index)
            ),
            Command::WriteNative {
                selector,
                first,
                second,
                record,
            } => {
                let values: Vec<_> = [*first, *second].into_iter().chain(*record).collect();
                writeln!(
                    f,
                    "write native {}: {}",
                    self.name(*selector),
                    self.name_all(&values)
                )
            }
            Command::UpdateUnlocks(values) => {
                writeln!(f, "update unlocks {}", self.name_all(values))
            }
            Command::Ignored(source) => writeln!(f, "{source}"),
        }
    }

    fn name_all(&self, operands: &[Operand]) -> String {
        operands
            .iter()
            .map(|operand| self.name(*operand))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn name(&self, operand: Operand) -> String {
        match operand {
            Operand::Literal(value) => value.to_string(),
            Operand::Variable(id) => self
                .names
                .get(id)
                .map_or_else(|| format!("variable_{id}"), str::to_owned),
        }
    }
}

impl Display for Listing<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Some(start) = self.script.group_start(self.group) else {
            return writeln!(f, "group {:#x} does not exist", self.group);
        };

        writeln!(f, "group {}", self.group_name(self.group))?;
        let segments = self.script.segments()[start..]
            .iter()
            .take_while(|segment| segment.group == self.group)
            .enumerate();

        for (offset, segment) in segments {
            writeln!(f, "+{offset} (segment {})", start + offset)?;
            self.write_segment(f, segment)?;
        }

        Ok(())
    }
}

/// Writes a line of dialogue, under the speaker's name if that has changed.
fn write_line(
    f: &mut Formatter<'_>,
    speaker: &mut Option<String>,
    line: &mut String,
) -> fmt::Result {
    if line.is_empty() {
        return Ok(());
    }

    if let Some(speaker) = speaker.take() {
        writeln!(f, "    {speaker}:")?;
    }

    writeln!(f, "      {}", std::mem::take(line))
}

fn labelled(id: impl Display, label: Option<&str>) -> String {
    label.map_or_else(|| id.to_string(), |label| format!("{id} ({label})"))
}

fn scene_name(route: u16) -> String {
    labelled(format_args!("scene {route}"), route_name(route))
}
