use std::ops::Range;

use perihelion_game::Choice;
use perihelion_script::StepReason;
use serde::Serialize;

use crate::Record;

/// Longest loop that is recognised, in entries.
const LONGEST_LOOP: usize = 8;
const FEWEST_ROUNDS: usize = 3;

/// A line in the outline of a visit to a scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Row {
    /// The name of the group that the following steps belong to.
    Group {
        /** Nesting depth. */
        depth: usize,
        /** Segment in the group. */
        segment: usize,
    },
    /// A call whose steps are not shown.
    Call {
        /** Nesting depth. */
        depth: usize,
        /** Position of its first step. */
        at: usize,
        /** Segment in the called group. */
        segment: usize,
        /** Number of steps in it. */
        steps: usize,
    },
    /// A step.
    Step {
        /** Nesting depth. */
        depth: usize,
        /** Position in the history. */
        at: usize,
    },
    /// Steps without decisions, which are not shown.
    Straight {
        /** Nesting depth. */
        depth: usize,
        /** Number of steps. */
        steps: usize,
        /** Position of the first. */
        at: usize,
    },
    /// A loop, of which the following rows show one round.
    Loop {
        /** Nesting depth. */
        depth: usize,
        /** Number of rounds. */
        rounds: usize,
        /** Round being shown, counted from one. */
        round: usize,
        /** Position at which the last round starts. */
        last: usize,
        /** Position at which the first round starts. */
        first: usize,
    },
}

/// A step, or a call with all of its steps.
#[derive(Debug, Clone)]
enum Node {
    Step(usize),
    Call(Range<usize>),
}

/// Outlines the records in a range, unfolding the calls that lead to a position.
pub fn outline(records: &[Record], range: Range<usize>, position: usize) -> Vec<Row> {
    let mut outline = Outline {
        records,
        position,
        rows: Vec::new(),
        straight: 0..0,
    };
    outline.frame(range, 0);
    outline.rows
}

struct Outline<'records> {
    records: &'records [Record],
    position: usize,
    rows: Vec<Row>,
    straight: Range<usize>,
}

impl Outline<'_> {
    fn frame(&mut self, range: Range<usize>, depth: usize) {
        let nodes = self.nodes(range, depth);
        let mut group = None;
        let mut start = 0;

        while start < nodes.len() {
            if let Some((length, rounds)) = self.find_loop(&nodes[start..]) {
                let shown = (0..rounds)
                    .find(|round| {
                        nodes[start + round * length..][..length]
                            .iter()
                            .any(|node| self.contains(node))
                    })
                    .unwrap_or(0);

                self.end_straight(depth);
                self.rows.push(Row::Loop {
                    depth,
                    rounds,
                    round: shown + 1,
                    first: nodes[start].position(),
                    last: nodes[start + (rounds - 1) * length].position(),
                });

                for node in &nodes[start + shown * length..][..length] {
                    self.node(node, depth, &mut group);
                }
                self.end_straight(depth);
                start += rounds * length;
                continue;
            }

            self.node(&nodes[start], depth, &mut group);
            start += 1;
        }

        self.end_straight(depth);
    }

    /// Collects the steps of one call frame, with deeper frames as single nodes.
    fn nodes(&self, range: Range<usize>, depth: usize) -> Vec<Node> {
        let mut nodes = Vec::new();
        let mut at = range.start;

        while at < range.end {
            if self.records[at].calls.len() <= depth {
                nodes.push(Node::Step(at));
                at += 1;
                continue;
            }

            let end = (at..range.end)
                .find(|at| self.records[*at].calls.len() <= depth)
                .unwrap_or(range.end);
            nodes.push(Node::Call(at..end));
            at = end;
        }

        nodes
    }

    fn node(&mut self, node: &Node, depth: usize, group: &mut Option<usize>) {
        let at = match node {
            Node::Step(at) => *at,
            Node::Call(range) if self.contains(node) => {
                self.end_straight(depth);
                self.frame(range.clone(), depth + 1);
                return;
            }
            Node::Call(range) => {
                self.end_straight(depth);
                self.rows
                    .extend(self.records[range.start].segment.map(|segment| Row::Call {
                        depth: depth + 1,
                        at: range.start,
                        segment,
                        steps: range.len(),
                    }));
                return;
            }
        };

        let record = &self.records[at];
        if let Some(segment) = record.segment
            && group.is_none()
        {
            *group = Some(segment);
            self.rows.push(Row::Group { depth, segment });
        }

        let reason = record.step.map(|step| step.reason);
        let jumps = matches!(reason, Some(StepReason::Jump | StepReason::ReturnToStart));
        let passes = record.choice.is_some_and(Choice::is_passive);
        let is_told = record.decides || record.segment.is_none() && !passes;
        if at == self.position || is_told || jumps {
            self.end_straight(depth);
            self.rows.push(Row::Step { depth, at });
        } else if reason != Some(StepReason::Call) {
            if self.straight.is_empty() {
                self.straight.start = at;
            }
            self.straight.end = at + 1;
        }

        if jumps {
            *group = None;
        }
    }

    fn end_straight(&mut self, depth: usize) {
        let straight = std::mem::take(&mut self.straight);
        if !straight.is_empty() {
            self.rows.push(Row::Straight {
                depth,
                at: straight.start,
                steps: straight.len(),
            });
        }
    }

    /// Finds the shortest loop that the nodes start with, and its number of rounds.
    fn find_loop(&self, nodes: &[Node]) -> Option<(usize, usize)> {
        (1..=LONGEST_LOOP)
            .take_while(|length| length * FEWEST_ROUNDS <= nodes.len())
            .find_map(|length| {
                let rounds = nodes
                    .chunks_exact(length)
                    .take_while(|round| {
                        round
                            .iter()
                            .zip(nodes)
                            .all(|(node, first)| self.key(node) == self.key(first))
                    })
                    .count();
                (rounds >= FEWEST_ROUNDS).then_some((length, rounds))
            })
    }

    fn key(&self, node: &Node) -> (bool, Option<usize>, Option<Choice>) {
        let record = &self.records[node.position()];

        (
            matches!(node, Node::Call(_)),
            record.segment,
            record.choice.filter(|_| record.segment.is_none()),
        )
    }

    fn contains(&self, node: &Node) -> bool {
        match node {
            Node::Step(at) => *at == self.position,
            Node::Call(range) => range.contains(&self.position),
        }
    }
}

impl Node {
    const fn position(&self) -> usize {
        match self {
            Self::Step(at) => *at,
            Self::Call(range) => range.start,
        }
    }
}
