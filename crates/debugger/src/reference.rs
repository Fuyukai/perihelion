//! What the page shows of the scripts themselves, whatever the game is doing.

use std::collections::BTreeMap;

use perihelion_script::{
    Line, Listing, Operand, Segment, Site, SitePart, Source, TextPart, Transfer, VariableKind,
};
use serde::Serialize;

use crate::Session;

/// A script group to read.
#[derive(Debug, Serialize)]
pub struct Script {
    title: String,
    callers: Vec<Mention>,
    /// The group as a program.
    source: Source,
    /// The group as it is, segment by segment.
    listing: String,
    /// The variables in it that can change, by name.
    variables: BTreeMap<String, u16>,
}

/// Where scripts use a variable.
#[derive(Debug, Serialize)]
pub struct VariableUses {
    name: String,
    writes: Vec<Mention>,
    tests: Vec<Mention>,
    /// Uses that neither set nor test it.
    reads: Vec<Mention>,
}

/// A place in a script, and what it says there.
#[derive(Debug, Serialize)]
pub struct Mention {
    group: u16,
    offset: usize,
    name: String,
    text: String,
}

impl Session {
    /// Describes a script group and what leads to it.
    pub fn script(&self, group: u16) -> Option<Script> {
        let script = &self.data.script;
        let variables = script.segments()[script.group(group)?]
            .iter()
            .flat_map(|segment| self.variables_in(segment))
            .map(|id| (self.phrasing.operand(Operand::Variable(id)), id))
            .collect();

        Some(Script {
            title: self.group_name(group),
            callers: self.mentions(self.index.callers(group)),
            source: Source::new(script, &self.phrasing, group)?,
            listing: Listing::new(script, &self.phrasing, group).to_string(),
            variables,
        })
    }

    /// Returns what the reader of the scripts knows about variables, by their names.
    pub fn notes(&self) -> BTreeMap<String, String> {
        let known = self.phrasing.annotations.variables.iter();
        known
            .filter_map(|(id, annotation)| Some((annotation.name.clone(), self.note(*id)?)))
            .collect()
    }

    /// Returns what the reader knows about a variable: its name in the script file, what it is for,
    /// and its values.
    pub(crate) fn note(&self, id: u16) -> Option<String> {
        let annotation = self.phrasing.annotations.variables.get(&id)?;
        let original = self.phrasing.variables.get(id).unwrap_or_default();
        let original = (annotation.name != original).then(|| original.to_owned());
        let about = (!annotation.about.is_empty()).then(|| annotation.about.clone());
        let values = annotation.values.iter();
        let values = values.map(|(value, name)| format!("{value} = {name}"));

        let lines: Vec<_> = original.into_iter().chain(about).chain(values).collect();
        Some(lines.join("\n"))
    }

    /// Lists where scripts use a variable.
    pub fn uses(&self, id: u16) -> Option<VariableUses> {
        let uses = self.index.variable(id)?;
        let reads: Vec<_> = uses
            .reads
            .iter()
            .filter(|site| !uses.writes.contains(site))
            .copied()
            .collect();

        Some(VariableUses {
            name: self.phrasing.operand(Operand::Variable(id)),
            writes: self.mentions(&uses.writes),
            tests: self.mentions(&uses.tests),
            reads: self.mentions(&reads),
        })
    }

    pub(crate) fn segment(&self, id: usize) -> &Segment {
        &self.data.script.segments()[id]
    }

    /// Returns the position of a segment in its group.
    pub(crate) fn offset(&self, id: usize) -> usize {
        let group = self.segment(id).group;
        id - self.data.script.group_start(group).unwrap_or_default()
    }

    pub(crate) fn group_name(&self, group: u16) -> String {
        let name = self.phrasing.translations.group(group);
        name.map_or_else(|| format!("{group:#x}"), str::to_owned)
    }

    /// Returns the name of a segment's group, and its position there.
    pub(crate) fn place_name(&self, id: usize) -> String {
        let group = self.segment(id).group;
        format!("{} +{}", self.group_name(group), self.offset(id))
    }

    pub(crate) fn parts(&self, id: usize) -> Vec<TextPart> {
        TextPart::parse(self.data.script.source(self.segment(id)))
    }

    pub(crate) fn mentions(&self, sites: &[Site]) -> Vec<Mention> {
        sites
            .iter()
            .map(|site| {
                let group = self.segment(site.segment).group;
                Mention {
                    group,
                    offset: self.offset(site.segment),
                    name: self.group_name(group),
                    text: self.site_text(*site),
                }
            })
            .collect()
    }

    fn site_text(&self, site: Site) -> String {
        let segment = self.segment(site.segment);

        match site.part {
            SitePart::Text(position) => {
                let parts = self.parts(site.segment);
                let mut lines = self.phrasing.lines(&parts[position..=position]);
                lines
                    .pop()
                    .map(|line| self.line_text(line))
                    .unwrap_or_default()
            }
            SitePart::Branch(position) => {
                let branch = segment.branches[position];
                let condition = branch
                    .condition
                    .map(|id| &self.data.script.conditions()[id]);
                let condition = condition.map(|condition| self.phrasing.condition(condition));
                format!("{} → +{}", condition.unwrap_or_default(), branch.offset)
            }
            SitePart::Transfer => match segment.transfer {
                Transfer::Jump(_) => "jumps here".to_owned(),
                _ => "calls it".to_owned(),
            },
        }
    }

    /// Puts a line of a script into one line of text.
    pub(crate) fn line_text(&self, line: Line) -> String {
        match line {
            Line::Speaker(name) => format!("{name}:"),
            Line::Text(text) | Line::Direction(text) => text,
            Line::Choose(result) => format!("choose {result}"),
            Line::Choice(text) => format!("  {text}"),
            Line::Cutscene { id, .. } => format!("cutscene: {}", self.cutscene_name(id)),
            Line::Command(command) => self.phrasing.command(&command),
        }
    }

    pub(crate) fn cutscene_name(&self, id: i32) -> String {
        let name = self.phrasing.translations.cutscene(id);
        name.map_or_else(|| id.to_string(), str::to_owned)
    }

    /// Returns the variables that a segment uses and that can change.
    fn variables_in(&self, segment: &Segment) -> Vec<u16> {
        let script = &self.data.script;
        let parts = TextPart::parse(script.source(segment));
        let texts = parts
            .iter()
            .flat_map(|part| part.sources().into_iter().chain(part.target()));
        let conditions = segment
            .branches
            .iter()
            .filter_map(|branch| branch.condition)
            .flat_map(|id| &script.conditions()[id].comparisons)
            .flat_map(|comparison| [comparison.left, comparison.right]);

        texts
            .chain(conditions)
            .filter_map(|operand| match operand {
                Operand::Variable(id) => Some(id),
                Operand::Literal(_) => None,
            })
            .filter(|id| {
                let variable = script.variables().get(usize::from(*id));
                variable.is_some_and(|variable| variable.kind != VariableKind::Constant)
            })
            .collect()
    }
}
