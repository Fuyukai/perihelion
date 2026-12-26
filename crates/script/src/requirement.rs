use std::ops::Range;

use crate::{Join, Script, TextPart};

/// A branch that every way from the start of a group to a certain segment takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Requirement {
    /// The segment with the branch.
    pub owner: usize,
    /// Position of the branch.
    pub branch: usize,
}

/// A way from one segment of a group to another.
#[derive(Debug, Clone, Copy)]
struct Edge {
    requirement: Requirement,
    target: usize,
}

impl Script {
    /// Finds the branches that lead to a segment in any case, in the order in which they are passed.
    ///
    /// Returns nothing if the start of the group does not lead there.
    pub fn requirements(&self, segment: usize) -> Option<Vec<Requirement>> {
        let group = self.segments().get(segment)?.group;
        let start = self.group_start(group)?;
        let length = self.segments()[start..]
            .iter()
            .take_while(|segment| segment.group == group)
            .count();
        let edges = self.edges(start..start + length);

        let order = reach(&edges, start, None);
        if !order.contains(&segment) {
            return None;
        }

        let mut needed: Vec<_> = edges
            .iter()
            .map(|edge| edge.requirement)
            .filter(|requirement| self.segments()[requirement.owner].branches.len() > 1)
            .filter(|requirement| !reach(&edges, start, Some(*requirement)).contains(&segment))
            .collect();
        needed.sort_by_key(|requirement| order.iter().position(|id| *id == requirement.owner));
        Some(needed)
    }

    /// Returns the options of the choice in a segment with which one of its branches can be taken.
    ///
    /// Returns nothing if the branches do not depend on such a choice.
    pub fn options_for(&self, requirement: Requirement) -> Option<Vec<usize>> {
        let segment = &self.segments()[requirement.owner];
        let parts = TextPart::parse(self.source(segment));
        let result = parts.iter().find_map(|part| match part {
            TextPart::ChoiceStart { result, .. } => Some(*result),
            _ => None,
        })?;
        let count = parts
            .iter()
            .filter(|part| matches!(part, TextPart::ChoiceEnd))
            .count();

        // Conditions with several comparisons depend on more than the choice.
        let mut tests = Vec::new();
        for (position, branch) in segment.branches.iter().enumerate() {
            let Some(condition) = branch.condition else {
                continue;
            };
            let [comparison] = self.conditions()[condition].comparisons.as_slice() else {
                return None;
            };
            if comparison.left != result || comparison.join != Join::Last {
                return None;
            }
            tests.push((
                position,
                comparison.relation,
                self.fixed_value(comparison.right)?,
            ));
        }

        let options = (0..count).filter(|option| {
            let option = i32::try_from(*option).unwrap_or(i32::MAX);
            let taken = tests
                .iter()
                .find(|(_, relation, right)| relation.compare(option, *right))
                .map(|(position, ..)| *position);
            taken.or_else(|| segment.fallback()) == Some(requirement.branch)
        });
        Some(options.collect())
    }

    fn edges(&self, group: Range<usize>) -> Vec<Edge> {
        let start = group.start;

        group
            .flat_map(|owner| {
                let segment = &self.segments()[owner];
                let fallback = segment.fallback();
                let is_open = segment.transfer.reaches_branches();
                segment
                    .branches
                    .iter()
                    .enumerate()
                    .filter(move |(position, branch)| {
                        is_open && (branch.condition.is_some() || Some(*position) == fallback)
                    })
                    .map(move |(branch, to)| Edge {
                        requirement: Requirement { owner, branch },
                        target: start.wrapping_add_signed(to.offset.into()),
                    })
            })
            .collect()
    }
}

/// Lists the segments that can be reached, nearest first, without one of the branches.
fn reach(edges: &[Edge], start: usize, without: Option<Requirement>) -> Vec<usize> {
    let mut found = vec![start];
    let mut next = 0;

    while let Some(segment) = found.get(next).copied() {
        next += 1;
        for edge in edges {
            let is_open = edge.requirement.owner == segment && Some(edge.requirement) != without;
            if is_open && !found.contains(&edge.target) {
                found.push(edge.target);
            }
        }
    }

    found
}
