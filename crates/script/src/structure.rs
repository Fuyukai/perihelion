//! Finds the decisions and loops in the segments of a group.

use std::collections::BTreeSet;

/// What the shape of a group depends on, for one segment.
#[derive(Debug, Clone, Default)]
pub struct Node {
    /// Where it can go. The last way is taken if none of the others is.
    pub ways: Vec<Way>,
    /// Whether it only ends the script, so that it can be repeated wherever something leads to it.
    pub is_brief: bool,
    /// Whether the player's choice decides where it goes.
    pub is_choice: bool,
}

/// One way onward from a segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    /// Positions of the branches that lead there, which follow each other.
    pub branches: Vec<usize>,
    /// Position of the next segment in the group, or nothing if the script stops.
    pub target: Option<usize>,
}

/// A part of a structured script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// What a segment does, without where it goes.
    Segment(usize),
    /// A decision of a segment.
    If {
        /** The segment. */
        owner: usize,
        /** What follows the ways that a test decides. */
        arms: Vec<Arm>,
        /** What follows if no arm runs. */
        otherwise: Vec<Self>,
    },
    /// What follows each option of the choice in a segment.
    Choose {
        /** The segment. */
        owner: usize,
        /** What follows each way. */
        arms: Vec<Arm>,
    },
    /// Something that starts again at its end.
    Loop(Vec<Self>),
    /// Goes on at a segment that stands somewhere else.
    Go {
        /** The segment that leads there. */
        owner: usize,
        /** The segment that runs next. */
        target: usize,
    },
    /// Leaves the innermost loop.
    Break(usize),
    /// Starts the innermost loop again.
    Continue(usize),
    /// Ends the script until the scene runs it again.
    Stop(usize),
}

/// What follows one way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arm {
    /// Position of the way.
    pub way: usize,
    /// Whether this is for when the way is not taken.
    pub is_negated: bool,
    /// What runs.
    pub body: Vec<Block>,
}

/// Puts the segments of a group into blocks. Each block follows the one before if nothing else is said.
///
/// Every segment is there once, apart from brief ones.
pub fn structure(nodes: &[Node]) -> Vec<Block> {
    let shape = Shape::new(nodes);
    let context = Context {
        next: None,
        inside: None,
    };
    shape.sequence(&shape.roots, context)
}

/// Where a block leads.
#[derive(Debug, Clone, Copy)]
struct Context {
    /// The segment that runs after the block.
    next: Option<usize>,
    /// The first segment of the innermost loop, and the one that runs after the loop.
    inside: Option<(usize, Option<usize>)>,
}

/// The places of all segments of a group.
struct Shape<'group> {
    nodes: &'group [Node],
    /// The segments on the outermost level.
    roots: Vec<usize>,
    /// For each segment, those that stand after it on the same level.
    after: Vec<Vec<usize>>,
    /// The same for loops, by their first segment.
    after_loop: Vec<Vec<usize>>,
    /// Segments that stand right where the only way to them starts.
    is_inline: Vec<bool>,
    /// The segments of the loop that starts with each segment, if one does.
    loops: Vec<Option<BTreeSet<usize>>>,
}

impl<'group> Shape<'group> {
    fn new(nodes: &'group [Node]) -> Self {
        let mut shape = Self {
            nodes,
            roots: Vec::new(),
            after: vec![Vec::new(); nodes.len()],
            after_loop: vec![Vec::new(); nodes.len()],
            is_inline: vec![false; nodes.len()],
            loops: vec![None; nodes.len()],
        };

        let starts = shape.starts();
        let order = shape.order(&starts);
        let sources = shape.sources();
        let parents = dominators(&order, &starts, &sources);
        shape.loops = find_loops(&order, &sources, &parents);

        for &node in &order {
            let Some(parent) = parents[node] else {
                shape.roots.push(node);
                continue;
            };

            let forward = sources[node]
                .iter()
                .filter(|source| !dominates(&parents, node, **source))
                .count();
            // The outermost loop around the parent that this is not a part of.
            let left = ancestors(&parents, parent)
                .filter(|start| {
                    let around = shape.loops[*start].as_ref();
                    around.is_some_and(|around| around.contains(&parent) && !around.contains(&node))
                })
                .last();

            match left {
                Some(start) if forward > 1 || shape.is_only_exit(start, node) => {
                    shape.after_loop[start].push(node);
                }
                _ if forward > 1 => shape.after[parent].push(node),
                _ => shape.is_inline[node] = true,
            }
        }

        shape
    }

    /// Returns the segments that a segment leads to, apart from brief ones.
    fn targets(&self, node: usize) -> impl DoubleEndedIterator<Item = usize> {
        let targets = self.nodes[node].ways.iter().filter_map(|way| way.target);
        targets.filter(|target| !self.nodes[*target].is_brief)
    }

    /// Returns the segments that lead to each segment, once for each way.
    fn sources(&self) -> Vec<Vec<usize>> {
        let mut sources = vec![Vec::new(); self.nodes.len()];
        for node in 0..self.nodes.len() {
            for target in self.targets(node) {
                sources[target].push(node);
            }
        }
        sources
    }

    /// Finds the first segment, and those that the group does not lead to from there.
    fn starts(&self) -> Vec<usize> {
        let mut is_target = vec![false; self.nodes.len()];
        for way in self.nodes.iter().flat_map(|node| &node.ways) {
            if let Some(target) = way.target {
                is_target[target] = true;
            }
        }

        let mut starts = Vec::new();
        let mut found = BTreeSet::new();
        let first = (0..self.nodes.len()).take(1);
        let unused = (0..self.nodes.len()).filter(|node| !is_target[*node]);
        // Loops that nothing leads to come last.
        let others = (0..self.nodes.len()).filter(|node| !self.nodes[*node].is_brief);

        for start in first.chain(unused).chain(others) {
            if found.contains(&start) {
                continue;
            }
            starts.push(start);

            let mut waiting = vec![start];
            while let Some(node) = waiting.pop() {
                if found.insert(node) {
                    waiting.extend(self.targets(node));
                }
            }
        }
        starts
    }

    /// Lists all segments so that each comes before those that it leads to, apart from loops.
    fn order(&self, starts: &[usize]) -> Vec<usize> {
        fn visit(shape: &Shape<'_>, node: usize, seen: &mut [bool], order: &mut Vec<usize>) {
            if std::mem::replace(&mut seen[node], true) {
                return;
            }
            for target in shape.targets(node).rev() {
                visit(shape, target, seen, order);
            }
            order.push(node);
        }

        let mut seen = vec![false; self.nodes.len()];
        let mut order = Vec::new();
        for start in starts.iter().rev() {
            visit(self, *start, &mut seen, &mut order);
        }
        order.reverse();
        order
    }

    /// Tells whether a loop always ends at the same segment.
    fn is_only_exit(&self, start: usize, node: usize) -> bool {
        let Some(around) = &self.loops[start] else {
            return false;
        };
        let targets = around.iter().flat_map(|inner| self.targets(*inner));
        targets
            .filter(|target| !around.contains(target))
            .all(|target| target == node)
    }

    /// Puts segments after each other, each with everything that belongs to it.
    fn sequence(&self, parts: &[usize], context: Context) -> Vec<Block> {
        let mut blocks = Vec::new();
        for (position, part) in parts.iter().enumerate() {
            let next = parts.get(position + 1).copied().or(context.next);
            blocks.extend(self.whole(*part, Context { next, ..context }));
        }
        blocks
    }

    /// Returns a segment, or the loop that it starts, with everything that stands after it.
    fn whole(&self, node: usize, context: Context) -> Vec<Block> {
        if self.loops[node].is_none() {
            return self.with_rest(node, context);
        }

        let rest = &self.after_loop[node];
        let end = rest.first().copied().or(context.next);
        let inner = Context {
            next: Some(node),
            inside: Some((node, end)),
        };
        let mut blocks = vec![Block::Loop(self.with_rest(node, inner))];
        blocks.extend(self.sequence(rest, context));
        blocks
    }

    fn with_rest(&self, node: usize, context: Context) -> Vec<Block> {
        let rest = &self.after[node];
        let next = rest.first().copied().or(context.next);

        let mut blocks = vec![Block::Segment(node)];
        blocks.extend(self.decision(node, Context { next, ..context }));
        blocks.extend(self.sequence(rest, context));
        blocks
    }

    /// Returns what follows the commands of a segment.
    fn decision(&self, owner: usize, context: Context) -> Vec<Block> {
        let node = &self.nodes[owner];
        let mut arms: Vec<_> = node
            .ways
            .iter()
            .enumerate()
            .map(|(way, onward)| Arm {
                way,
                is_negated: false,
                body: self.follow(owner, onward.target, context),
            })
            .collect();
        if node.is_choice && arms.len() > 1 {
            return vec![Block::Choose { owner, arms }];
        }
        let Some(last) = arms.pop() else {
            return Vec::new();
        };
        let mut otherwise = last.body;
        if arms.is_empty() {
            return otherwise;
        }

        // Whatever ends early comes first, so that the rest does not have to be indented.
        let mut rest = Vec::new();
        if let [arm] = arms.as_mut_slice()
            && (arm.body.is_empty() || self.goes_on(&arm.body) && !self.goes_on(&otherwise))
        {
            arm.is_negated = true;
            rest = std::mem::replace(&mut arm.body, std::mem::take(&mut otherwise));
        } else if arms.iter().all(|arm| !self.goes_on(&arm.body)) {
            rest = std::mem::take(&mut otherwise);
        }

        let mut blocks = vec![Block::If {
            owner,
            arms,
            otherwise,
        }];
        blocks.extend(rest);
        blocks
    }

    /// Goes on from a segment to another one, which can stand right there.
    fn follow(&self, owner: usize, target: Option<usize>, context: Context) -> Vec<Block> {
        let Some(target) = target else {
            return vec![Block::Stop(owner)];
        };
        if self.nodes[target].is_brief {
            let mut blocks = vec![Block::Segment(target)];
            blocks.extend(self.decision(target, context));
            return blocks;
        }

        if context.next == Some(target) {
            return Vec::new();
        }
        if let Some((start, end)) = context.inside {
            if start == target {
                return vec![Block::Continue(owner)];
            }
            if end == Some(target) {
                return vec![Block::Break(owner)];
            }
        }

        if self.is_inline[target] && !self.is_open_loop(owner, target) {
            return self.whole(target, context);
        }
        vec![Block::Go { owner, target }]
    }

    /// Tells whether a way leads back into a loop that it is a part of.
    fn is_open_loop(&self, owner: usize, target: usize) -> bool {
        let around = self.loops[target].as_ref();
        around.is_some_and(|around| around.contains(&owner))
    }

    /// Tells whether what stands after some blocks can run after them.
    fn goes_on(&self, blocks: &[Block]) -> bool {
        match blocks.last() {
            None => true,
            Some(Block::Segment(node)) => !self.nodes[*node].ways.is_empty(),
            Some(Block::If {
                arms, otherwise, ..
            }) => self.goes_on(otherwise) || arms.iter().any(|arm| self.goes_on(&arm.body)),
            Some(Block::Choose { arms, .. }) => arms.iter().any(|arm| self.goes_on(&arm.body)),
            Some(Block::Loop(body)) => has_break(body),
            Some(Block::Go { .. } | Block::Break(_) | Block::Continue(_) | Block::Stop(_)) => false,
        }
    }
}

/// Tells whether something in a loop leaves it, without looking at loops inside of it.
fn has_break(blocks: &[Block]) -> bool {
    blocks.iter().any(|block| match block {
        Block::Break(_) => true,
        Block::If {
            arms, otherwise, ..
        } => has_break(otherwise) || arms.iter().any(|arm| has_break(&arm.body)),
        Block::Choose { arms, .. } => arms.iter().any(|arm| has_break(&arm.body)),
        _ => false,
    })
}

/// Finds the last segment before each one that every way to it passes, or nothing if there is none.
fn dominators(order: &[usize], starts: &[usize], sources: &[Vec<usize>]) -> Vec<Option<usize>> {
    // Ranks follow the order. Rank 0 stands for what comes before all starts.
    let mut ranks = vec![0; sources.len()];
    for (position, node) in order.iter().enumerate() {
        ranks[*node] = position + 1;
    }
    let mut parents: Vec<Option<usize>> = vec![None; order.len() + 1];
    parents[0] = Some(0);

    loop {
        let mut is_settled = true;
        for (position, node) in order.iter().enumerate() {
            let before = sources[*node].iter().map(|source| ranks[*source]);
            let start = starts.contains(node).then_some(0);
            let known = before.chain(start).filter(|rank| parents[*rank].is_some());
            let parent = known.reduce(|mut one, mut other| {
                while one != other {
                    if one > other {
                        one = parents[one].unwrap_or_default();
                    } else {
                        other = parents[other].unwrap_or_default();
                    }
                }
                one
            });

            if parents[position + 1] != parent {
                parents[position + 1] = parent;
                is_settled = false;
            }
        }
        if is_settled {
            break;
        }
    }

    let mut found = vec![None; sources.len()];
    for (position, node) in order.iter().enumerate() {
        let parent = parents[position + 1].and_then(|rank| rank.checked_sub(1));
        found[*node] = parent.map(|parent| order[parent]);
    }
    found
}

/// Lists a segment, and then those that every way to it passes, nearest first.
fn ancestors(parents: &[Option<usize>], node: usize) -> impl Iterator<Item = usize> {
    std::iter::successors(Some(node), |node| parents[*node])
}

fn dominates(parents: &[Option<usize>], node: usize, other: usize) -> bool {
    ancestors(parents, other).any(|ancestor| ancestor == node)
}

/// Finds the segments of the loop that starts with each segment, if one does.
fn find_loops(
    order: &[usize],
    sources: &[Vec<usize>],
    parents: &[Option<usize>],
) -> Vec<Option<BTreeSet<usize>>> {
    let mut loops = vec![None; sources.len()];

    for &start in order {
        let ends = sources[start].iter().copied();
        let mut waiting: Vec<_> = ends.filter(|end| dominates(parents, start, *end)).collect();
        if waiting.is_empty() {
            continue;
        }

        let mut around = BTreeSet::from([start]);
        while let Some(node) = waiting.pop() {
            if around.insert(node) {
                waiting.extend(&sources[node]);
            }
        }
        loops[start] = Some(around);
    }

    loops
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes a group from the targets of each segment. Those without any end the script.
    fn group(targets: &[&[usize]]) -> Vec<Node> {
        let ways = |targets: &[usize]| {
            let ways = targets.iter().enumerate();
            ways.map(|(position, target)| Way {
                branches: vec![position],
                target: Some(*target),
            })
            .collect()
        };
        let nodes = targets.iter().map(|targets| Node {
            ways: ways(targets),
            ..Node::default()
        });
        nodes.collect()
    }

    fn arm(is_negated: bool, body: Vec<Block>) -> Arm {
        Arm {
            way: 0,
            is_negated,
            body,
        }
    }

    #[test]
    fn ways_that_meet_go_on_after_the_decision() {
        let blocks = structure(&group(&[&[1, 2], &[3], &[3], &[]]));

        let decision = Block::If {
            owner: 0,
            arms: vec![arm(false, vec![Block::Segment(1)])],
            otherwise: vec![Block::Segment(2)],
        };
        assert_eq!(blocks, [Block::Segment(0), decision, Block::Segment(3)]);
    }

    #[test]
    fn a_loop_ends_before_what_follows_it() {
        let blocks = structure(&group(&[&[1], &[2, 3], &[1], &[]]));

        let decision = Block::If {
            owner: 1,
            arms: vec![arm(true, vec![Block::Break(1)])],
            otherwise: Vec::new(),
        };
        let body = vec![Block::Segment(1), decision, Block::Segment(2)];
        assert_eq!(
            blocks,
            [Block::Segment(0), Block::Loop(body), Block::Segment(3)]
        );
    }

    #[test]
    fn loops_with_two_starts_need_jumps() {
        let blocks = structure(&group(&[&[1, 2], &[2], &[1]]));

        let jump = Block::Go {
            owner: 1,
            target: 2,
        };
        assert_eq!(blocks.last(), Some(&jump));
    }
}
