use std::fmt::{self, Display, Formatter};

use serde::Serialize;

use crate::{
    BinaryOp, Command, Condition, Line, Phrasing, Requirement, Script, Segment, TextPart, Transfer,
    structure::{Arm, Block, Node, Way, structure},
};

/// A script group in the form of a program, with blocks in place of most jumps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Source {
    /// The lines of the program.
    pub lines: Vec<SourceLine>,
}

/// A line of a [`Source`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceLine {
    /// Position in the group of the segment that it belongs to.
    pub offset: Option<usize>,
    /// Whether the segment starts with it.
    pub is_start: bool,
    /// Number of blocks that it is in.
    pub depth: usize,
    /// What it is.
    pub kind: LineKind,
    /// The line itself.
    pub text: String,
    /// Names of what it refers to by a number.
    pub note: Option<String>,
    /// The group that it calls or jumps to.
    pub group: Option<u16>,
    /// Position of the segment that it goes to.
    pub target: Option<usize>,
}

/// What a line of a [`Source`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    /// It decides what runs.
    Flow,
    /// It does something.
    Command,
    /// It names who says the lines that follow.
    Speaker,
    /// It is shown to the player.
    Text,
    /// It is a remark about the script.
    Remark,
    /// It is a comment by the reader of the scripts.
    Comment,
    /// It is the reader's label for the segment that starts here.
    Label,
}

impl Source {
    /// Writes a group as a program. Returns nothing if there is no such group.
    pub fn new(script: &Script, phrasing: &Phrasing, group: u16) -> Option<Self> {
        let range = script.group(group)?;
        let start = range.start;
        let nodes: Vec<_> = range.map(|id| script.node(id)).collect();

        let mut writer = Writer {
            script,
            phrasing,
            group,
            start,
            nodes: &nodes,
            lines: Vec::new(),
            depth: 0,
            started: None,
        };
        writer.write(&structure(&nodes));

        Some(Self {
            lines: writer.lines,
        })
    }
}

impl Script {
    /// Describes where a segment can go.
    fn node(&self, id: usize) -> Node {
        let segment = &self.segments()[id];
        let ways = segment.ways();
        let parts = TextPart::parse(self.source(segment));
        let ends = ways.iter().all(|way| way.target.is_none());

        Node {
            is_brief: parts.is_empty() && ends,
            is_choice: ways.len() > 1 && ends_with_choice(&parts) && self.is_choice(id, segment),
            ways,
        }
    }

    fn is_choice(&self, owner: usize, segment: &Segment) -> bool {
        (0..segment.branches.len())
            .all(|branch| self.options_for(Requirement { owner, branch }).is_some())
    }
}

/// Tells whether nothing comes after the options of a choice.
fn ends_with_choice(parts: &[TextPart]) -> bool {
    matches!(parts.last(), Some(TextPart::ChoiceEnd))
}

impl Segment {
    /// Lists where the segment can go. What follows if no condition holds comes last.
    pub fn ways(&self) -> Vec<Way> {
        if !self.transfer.reaches_branches() {
            return Vec::new();
        }

        let target = |position: usize| usize::try_from(self.branches[position].offset).ok();
        let conditional = (0..self.branches.len())
            .filter(|position| self.branches[*position].condition.is_some())
            .map(|position| (Some(position), target(position)));
        let fallback = self.fallback();
        let last = (fallback, fallback.and_then(target));

        let mut ways: Vec<Way> = Vec::new();
        for (position, target) in conditional.chain([last]) {
            match ways.last_mut() {
                Some(way) if way.target == target => way.branches.extend(position),
                _ => ways.push(Way {
                    branches: position.into_iter().collect(),
                    target,
                }),
            }
        }
        ways
    }
}

/// Turns blocks into lines.
struct Writer<'script> {
    script: &'script Script,
    phrasing: &'script Phrasing,
    /// Number of the group.
    group: u16,
    /// Number of the first segment.
    start: usize,
    nodes: &'script [Node],
    lines: Vec<SourceLine>,
    depth: usize,
    /// The segment that starts with the next line.
    started: Option<usize>,
}

impl<'script> Writer<'script> {
    fn write(&mut self, blocks: &[Block]) {
        for (position, block) in blocks.iter().enumerate() {
            match block {
                Block::Segment(node) => {
                    self.started = Some(*node);
                    self.segment(*node);

                    let next = blocks.get(position + 1).and_then(Block::owner);
                    if self.started.is_some() && next != Some(*node) {
                        self.add(*node, LineKind::Remark, "nothing");
                    }
                }
                Block::If {
                    owner,
                    arms,
                    otherwise,
                } => self.decision(*owner, arms, otherwise),
                Block::Choose { owner, arms } => self.choice(*owner, arms),
                Block::Loop(body) => {
                    self.brace("loop {");
                    self.nested(body);
                    self.brace("}");
                }
                Block::Go { owner, target } => {
                    let label = self.phrasing.annotations.label(self.group, *target);
                    let text = match label {
                        Some(label) => format!("go to {label}"),
                        None => format!("go to +{target}"),
                    };
                    let line = self.add(*owner, LineKind::Flow, text);
                    line.target = Some(*target);
                }
                Block::Break(owner) => {
                    self.add(*owner, LineKind::Flow, "break");
                }
                Block::Continue(owner) => {
                    self.add(*owner, LineKind::Flow, "continue");
                }
                Block::Stop(owner) => {
                    self.add(*owner, LineKind::Flow, "stop");
                }
            }
        }
    }

    fn nested(&mut self, blocks: &[Block]) {
        self.depth += 1;
        self.write(blocks);
        self.depth -= 1;
    }

    fn add(&mut self, node: usize, kind: LineKind, text: impl Into<String>) -> &mut SourceLine {
        self.lines.push(SourceLine {
            offset: Some(node),
            is_start: self.started.take().is_some(),
            depth: self.depth,
            kind,
            text: text.into(),
            note: None,
            group: None,
            target: None,
        });
        let last = self.lines.len() - 1;
        &mut self.lines[last]
    }

    /// Adds a line that only starts or ends a block.
    fn brace(&mut self, text: &str) {
        self.add(0, LineKind::Flow, text).offset = None;
    }

    fn segment(&mut self, node: usize) {
        let script = self.script;
        let phrasing = self.phrasing;
        let segment = &script.segments()[self.start + node];
        let is_choice = self.nodes[node].is_choice;
        let mut comments = self.comments(node).into_iter().peekable();
        let mut option = 0;

        // A brief segment stands in place of the jumps to it, so nothing says its label.
        let label = phrasing.annotations.label(self.group, node);
        if let Some(label) = label.filter(|_| !self.nodes[node].is_brief) {
            self.add(node, LineKind::Label, format!("{label}:"));
        }

        let lines = phrasing.lines(&TextPart::parse(script.source(segment)));
        for (position, line) in lines.into_iter().enumerate() {
            while let Some((_, text)) = comments.next_if(|(line, _)| *line <= position) {
                self.add(node, LineKind::Comment, text);
            }

            let kind = match line {
                // The options stand where they lead.
                Line::Choose(_) | Line::Choice(_) if is_choice => continue,
                Line::Speaker(_) => LineKind::Speaker,
                Line::Text(_) | Line::Choice(_) => LineKind::Text,
                _ => LineKind::Command,
            };
            if matches!(line, Line::Choice(_)) {
                let text = format!("{option}: {}", phrasing.describe(&line));
                self.add(node, kind, text);
                option += 1;
                continue;
            }
            let Line::Command(command) = line else {
                self.add(node, kind, phrasing.describe(&line));
                continue;
            };

            let text = self.command(&command);
            self.add(node, kind, text).note = phrasing.names_in(script, &command);
        }

        for (_, text) in comments {
            self.add(node, LineKind::Comment, text);
        }

        let (text, group) = match segment.transfer {
            Transfer::None => (None, None),
            Transfer::Call(group) => (Some(format!("call {}", phrasing.group(group))), Some(group)),
            Transfer::Jump(group) => {
                let text = format!("jump to {}", phrasing.group(group));
                (Some(text), Some(group))
            }
            Transfer::Return => (Some("return".to_owned()), None),
            Transfer::Scene(route) => {
                let text = format!("leave for {}", phrasing.route(segment.group, route));
                (Some(text), None)
            }
            Transfer::SpecialScene { route, parameter } => {
                let text = format!(
                    "leave for {} with {parameter}",
                    phrasing.route(segment.group, route)
                );
                (Some(text), None)
            }
        };
        if let Some(text) = text {
            self.add(node, LineKind::Flow, text).group = group;
        }

        // The last way is taken in any case, so checks for it only matter to whoever wrote them.
        let last = self.nodes[node].ways.last().filter(|_| !is_choice);
        let conditions = last.map(|way| self.conditions(node, way));
        for condition in conditions.unwrap_or_default() {
            let text = format!("makes no difference: {}", phrasing.condition(condition));
            self.add(node, LineKind::Remark, text);
        }
    }

    /// Returns the comments on a segment, with the number of its lines that come before each.
    fn comments(&self, node: usize) -> Vec<(usize, &'script str)> {
        let phrasing = self.phrasing;
        let source = self
            .script
            .source(&self.script.segments()[self.start + node]);
        let comments = phrasing.annotations.comments.get(&self.group);
        let comments = comments.into_iter().flatten();

        comments
            .filter(|comment| comment.segment as usize == node)
            .map(|comment| {
                let end = source.len().min(comment.position as usize);
                let before = phrasing.lines(&TextPart::parse(&source[..end]));
                (before.len(), comment.text.as_str())
            })
            .collect()
    }

    /// Describes a command, and shortens those that only change a variable a bit.
    fn command(&self, command: &Command) -> String {
        if let Command::Compute {
            target,
            left,
            op,
            right,
        } = command
            && target == left
            && *op != BinaryOp::Percent
        {
            let [target, right] = [*target, *right].map(|operand| self.phrasing.operand(operand));
            return format!("{target} {}= {right}", op.symbol());
        }

        self.phrasing.command(command)
    }

    /// Returns the conditions of the branches that lead one way.
    fn conditions(&self, node: usize, way: &Way) -> Vec<&'script Condition> {
        let script = self.script;
        let segment = &script.segments()[self.start + node];
        let ids = way.branches.iter();
        let ids = ids.filter_map(|branch| segment.branches[*branch].condition);
        ids.map(|id| &script.conditions()[id]).collect()
    }

    fn decision(&mut self, owner: usize, arms: &[Arm], otherwise: &[Block]) {
        for (position, arm) in arms.iter().enumerate() {
            let conditions = self.conditions(owner, &self.nodes[owner].ways[arm.way]);
            let test = self.test(&conditions, arm.is_negated);
            let comparisons = conditions
                .iter()
                .flat_map(|condition| &condition.comparisons);
            let names: Vec<_> = comparisons
                .filter_map(|comparison| {
                    self.phrasing
                        .value_name(self.script, comparison.left, comparison.right)
                })
                .collect();
            let note = (!names.is_empty()).then(|| names.join(", "));

            let start = if position == 0 { "" } else { "} else " };
            self.add(owner, LineKind::Flow, format!("{start}if {test} {{"))
                .note = note;
            self.nested(&arm.body);
        }

        if !otherwise.is_empty() {
            self.brace("} else {");
            self.nested(otherwise);
        }
        self.brace("}");
    }

    /// Describes when at least one of some conditions holds, or when none does.
    fn test(&self, conditions: &[&Condition], is_negated: bool) -> String {
        if let [condition] = conditions {
            let opposite = condition.opposite().filter(|_| is_negated);
            return match opposite {
                Some(opposite) => self.phrasing.condition(&opposite),
                None if is_negated => format!("not ({})", self.phrasing.condition(condition)),
                None => self.phrasing.condition(condition),
            };
        }

        let tests: Vec<_> = conditions
            .iter()
            .map(|condition| {
                let text = self.phrasing.condition(condition);
                if condition.comparisons.len() > 1 {
                    format!("({text})")
                } else {
                    text
                }
            })
            .collect();
        let tests = tests.join(" || ");
        if is_negated {
            format!("not ({tests})")
        } else {
            tests
        }
    }

    fn choice(&mut self, owner: usize, arms: &[Arm]) {
        let script = self.script;
        let id = self.start + owner;
        let parts = TextPart::parse(script.source(&script.segments()[id]));
        let mut texts = Vec::new();
        for line in self.phrasing.lines(&parts) {
            match line {
                Line::Choose(result) => {
                    let text = format!("choose {result} {{");
                    self.add(owner, LineKind::Flow, text);
                }
                Line::Choice(text) => texts.push(text),
                _ => {}
            }
        }

        // The last way is for whatever the others leave.
        let mut left: Vec<_> = (0..texts.len()).collect();
        let mut options: Vec<_> = arms
            .iter()
            .map(|arm| {
                let branches = &self.nodes[owner].ways[arm.way].branches;
                let options: Vec<_> = branches
                    .iter()
                    .filter_map(|branch| {
                        script.options_for(Requirement {
                            owner: id,
                            branch: *branch,
                        })
                    })
                    .flatten()
                    .collect();
                left.retain(|option| !options.contains(option));
                (options, arm)
            })
            .collect();
        if let Some((last, _)) = options.last_mut() {
            last.append(&mut left);
        }
        options.sort_by_key(|(options, _)| options.iter().min().copied().unwrap_or(usize::MAX));

        self.depth += 1;
        for (mut options, arm) in options {
            options.sort_unstable();
            let names = options.iter().map(|option| {
                let text = texts[*option].trim();
                format!("{option} “{text}”")
            });
            let names: Vec<_> = names.collect();
            let names = if names.is_empty() {
                "otherwise".to_owned()
            } else {
                names.join(" or ")
            };

            self.add(owner, LineKind::Flow, format!("{names} => {{"));
            self.nested(&arm.body);
            self.brace("}");
        }
        self.depth -= 1;
        self.brace("}");
    }
}

impl Block {
    /// Returns the segment that decides what the block does.
    fn owner(&self) -> Option<usize> {
        match self {
            Self::If { owner, .. }
            | Self::Choose { owner, .. }
            | Self::Go { owner, .. }
            | Self::Break(owner)
            | Self::Continue(owner)
            | Self::Stop(owner) => Some(*owner),
            Self::Segment(_) | Self::Loop(_) => None,
        }
    }
}

impl Display for Source {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for line in &self.lines {
            let offset = line.offset.filter(|_| line.is_start);
            let number = offset
                .map(|offset| format!("+{offset}"))
                .unwrap_or_default();

            write!(f, "{number:>4} | {:1$}", "", line.depth * 4)?;
            match line.kind {
                LineKind::Text => write!(f, "> {}", line.text)?,
                LineKind::Remark | LineKind::Comment => write!(f, "// {}", line.text)?,
                _ => write!(f, "{}", line.text)?,
            }
            if let Some(note) = &line.note {
                write!(f, " // {note}")?;
            }
            writeln!(f)?;
        }

        Ok(())
    }
}
