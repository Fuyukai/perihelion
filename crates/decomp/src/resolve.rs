//! Finds out where each segment leads from the blocks that it stands in.

use std::collections::BTreeMap;

use perihelion_script::Condition;

use crate::{Branch, Exit, Segment};

/// A part of a script's source.
pub struct Item {
    /// The line that it ends with, or starts with if it is a segment without blocks.
    pub line: usize,
    pub part: Part,
}

/// What a part of a script's source says.
pub enum Part {
    /// A segment, with the blocks that belong to its tests.
    Segment {
        id: usize,
        segment: Box<Segment>,
        /// The places of its branches, if they are not the usual ones.
        slots: Option<Vec<usize>>,
        /// Tests that make no difference.
        checks: Vec<Condition>,
        arms: Vec<Arm>,
        otherwise: Vec<Item>,
    },
    /// Something that starts again at its end.
    Loop(Vec<Item>),
    /// Goes on at a segment.
    Go(usize),
    /// Leaves the innermost loop.
    Break,
    /// Starts the innermost loop again.
    Continue,
    /// Ends the script.
    Stop,
}

impl Part {
    /// Tells whether nothing goes on after it.
    pub const fn is_jump(&self) -> bool {
        matches!(
            self,
            Self::Go(_) | Self::Break | Self::Continue | Self::Stop
        )
    }
}

/// A block that runs if one of some tests holds, or if none does.
pub struct Arm {
    pub conditions: Vec<Condition>,
    pub is_negated: bool,
    pub body: Vec<Item>,
}

/// The places of a segment's branches if the source does not give them, by their number.
///
/// Branches with tests come first. The game does not care which places are free.
pub const fn default_slots(count: usize) -> &'static [usize] {
    match count {
        0 => &[],
        1 => &[2],
        2 => &[1, 2],
        3 => &[1, 2, 3],
        _ => &[0, 1, 2, 3],
    }
}

/// A mistake, with the line that it belongs to.
type Mistake = (usize, String);

/// Where a block leads.
#[derive(Clone, Copy)]
struct Context {
    /// The segment that runs after the block.
    next: Option<usize>,
    /// The first segment of the innermost loop, and the one that runs after the loop.
    inside: Option<(Option<usize>, Option<usize>)>,
}

/// Collects the segments of a script, with their branches.
pub struct Resolver {
    segments: BTreeMap<usize, (usize, Segment)>,
}

impl Resolver {
    /// Returns the segments of a script by position.
    pub fn resolve(items: Vec<Item>) -> Result<Vec<Segment>, Mistake> {
        let mut resolver = Self {
            segments: BTreeMap::new(),
        };
        let context = Context {
            next: None,
            inside: None,
        };
        resolver.sequence(items, context)?;

        let count = resolver.segments.len();
        for (position, (id, (line, _))) in resolver.segments.iter().enumerate() {
            if *id != position {
                return Err((*line, format!("segment +{position} is missing")));
            }
        }
        for (line, segment) in resolver.segments.values() {
            let mut targets = segment
                .branches
                .iter()
                .flatten()
                .map(|branch| branch.target);
            if let Some(target) = targets.find(|target| *target >= count) {
                return Err((*line, format!("there is no segment +{target}")));
            }
        }
        Ok(resolver
            .segments
            .into_values()
            .map(|(_, segment)| segment)
            .collect())
    }

    fn sequence(&mut self, items: Vec<Item>, context: Context) -> Result<(), Mistake> {
        // What follows each item is known only once the ones after it are.
        let mut after = vec![context.next];
        for position in (1..items.len()).rev() {
            let next = after[after.len() - 1];
            let entry = entry(&items[position..=position], Context { next, ..context });
            after.push(entry);
        }

        for (item, next) in items.into_iter().zip(after.into_iter().rev()) {
            self.item(item, Context { next, ..context })?;
        }
        Ok(())
    }

    fn item(&mut self, item: Item, context: Context) -> Result<(), Mistake> {
        let line = item.line;
        let (id, mut segment, slots, checks, arms, otherwise) = match item.part {
            Part::Segment {
                id,
                segment,
                slots,
                checks,
                arms,
                otherwise,
            } => (id, segment, slots, checks, arms, otherwise),
            Part::Loop(body) => {
                let start = entry(&body, context);
                let inner = Context {
                    next: start,
                    inside: Some((start, context.next)),
                };
                return self.sequence(body, inner);
            }
            Part::Break | Part::Continue if context.inside.is_none() => {
                return Err((line, "this is not in a loop".to_owned()));
            }
            Part::Go(_) | Part::Break | Part::Continue | Part::Stop => return Ok(()),
        };

        let mut fallback = entry(&otherwise, context);
        let mut ways = Vec::new();
        for arm in &arms {
            let mut target = entry(&arm.body, context);
            if arm.is_negated {
                if arms.len() > 1 {
                    return Err((line, "unless cannot be combined with else if".to_owned()));
                }
                std::mem::swap(&mut target, &mut fallback);
            }
            ways.extend(
                arm.conditions
                    .iter()
                    .map(|condition| (condition.clone(), target)),
            );
        }
        ways.extend(checks.into_iter().map(|condition| (condition, fallback)));

        if segment.exit == Exit::None {
            let branches = branches(ways, fallback).map_err(|message| (line, message))?;
            place(branches, slots, &mut segment).map_err(|message| (line, message))?;
        } else if !ways.is_empty() {
            return Err((
                line,
                "nothing can follow in a segment that ends the script".to_owned(),
            ));
        }
        if self.segments.insert(id, (line, *segment)).is_some() {
            return Err((line, format!("segment +{id} is there twice")));
        }

        for arm in arms {
            self.sequence(arm.body, context)?;
        }
        self.sequence(otherwise, context)
    }
}

/// Finds the segment that some items start with.
fn entry(items: &[Item], context: Context) -> Option<usize> {
    let Some(first) = items.first() else {
        return context.next;
    };
    match &first.part {
        Part::Segment { id, .. } => Some(*id),
        Part::Loop(body) => entry(body, context),
        Part::Go(target) => Some(*target),
        Part::Break => context.inside?.1,
        Part::Continue => context.inside?.0,
        Part::Stop => None,
    }
}

/// Lists the branches of a segment in the order of the source.
fn branches(
    ways: Vec<(Condition, Option<usize>)>,
    fallback: Option<usize>,
) -> Result<Vec<Branch>, String> {
    let guarded = ways.into_iter().map(|(condition, target)| {
        Some(Branch {
            condition: Some(condition),
            target: target?,
        })
    });
    let guarded: Option<Vec<_>> = guarded.collect();
    let mut branches = guarded.ok_or("a test cannot lead to the end of the script")?;
    branches.extend(fallback.map(|target| Branch {
        condition: None,
        target,
    }));

    if branches.len() > 4 {
        return Err("a segment has at most four branches".to_owned());
    }
    Ok(branches)
}

/// Puts the branches into their places.
fn place(
    branches: Vec<Branch>,
    slots: Option<Vec<usize>>,
    segment: &mut Segment,
) -> Result<(), String> {
    let slots = slots.unwrap_or_else(|| default_slots(branches.len()).to_vec());
    if slots.len() != branches.len() {
        let count = branches.len();
        return Err(format!(
            "this segment has {count} branches, but {} places",
            slots.len()
        ));
    }

    let guarded = branches
        .iter()
        .filter(|branch| branch.condition.is_some())
        .count();
    if !slots[..guarded].is_sorted_by(|one, other| one < other) {
        return Err("the game would look at these tests in another order".to_owned());
    }

    for (slot, branch) in slots.into_iter().zip(branches) {
        if segment.branches[slot].replace(branch).is_some() {
            return Err(format!("two branches are in place {slot}"));
        }
    }
    Ok(())
}
