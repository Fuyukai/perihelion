use std::{
    collections::{HashMap, VecDeque},
    hash::{Hash, Hasher},
    ops::Range,
};

use super::{Command, Matrix, MatrixMode};
use crate::{HEIGHT, WIDTH, flow::LEAP};

/// How far a change has come, where 4096 stands for the whole.
pub type Share = i32;

/// A model, a particle, or anything else that a list of commands draws after it was placed.
#[derive(Debug, Clone)]
struct Unit {
    range: Range<usize>,
    /// Stands for all that stays the same while it moves.
    look: u64,
}

/// Where a command puts the origin of a part.
#[derive(Debug, Clone, Copy)]
struct Spot {
    /// Pixels from the middle of the screen.
    place: [f64; 2],
    /// Distance from the viewer.
    depth: i32,
}

/// What a list of commands draws, and where.
#[derive(Debug, Clone)]
pub(super) struct Things {
    units: Vec<Unit>,
    /// Where each command that places a part puts it.
    spots: HashMap<usize, Spot>,
}

impl Things {
    pub fn new(commands: &[Command]) -> Self {
        Self {
            units: units(commands),
            spots: spots(commands),
        }
    }
}

/// Sums up what a thing looks like. Many of them are compared in every step.
#[derive(Default)]
struct Look(u64);

impl Hasher for Look {
    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..part.len()].copy_from_slice(part);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u32(&mut self, number: u32) {
        self.write_u64(number.into());
    }

    fn write_u64(&mut self, number: u64) {
        const FACTOR: u64 = 0x9e37_79b9_7f4a_7c15;

        let mixed = (self.0 ^ number).wrapping_mul(FACTOR);
        self.0 = mixed ^ mixed >> 32;
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// What changes from one list of commands to a later one that draws the same things.
#[derive(Debug, Clone, Default)]
pub struct Motion {
    /// Positions in the earlier list, each with the command that it turns into.
    changes: Vec<(usize, Command)>,
    /// How far each thing in the later list has moved, by its first command.
    strides: HashMap<usize, f64>,
    /// The matrix that turns the lights at the start of the later list.
    direction: Option<Matrix>,
    /// Whether the later list shows something else.
    pub is_cut: bool,
}

impl Motion {
    /// Returns the change to something else altogether.
    pub fn cut() -> Self {
        Self {
            is_cut: true,
            ..Self::default()
        }
    }

    /// Sets the matrix that turns the lights at the start of the later list.
    pub(super) fn with_direction(mut self, direction: Matrix) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Returns the matrix that turns the lights on the way to the later list.
    pub(super) fn direction(&self, share: Share, before: &Matrix) -> Matrix {
        match &self.direction {
            Some(now) => turn(before, now, share),
            None => *before,
        }
    }

    /// Compares two lists, which come with what they draw. `last` is what led to the earlier one.
    pub(super) fn new(
        last: &Self,
        (before, old): (&[Command], &Things),
        (now, new): (&[Command], &Things),
    ) -> Self {
        let mut later: HashMap<u64, VecDeque<Range<usize>>> = HashMap::new();
        for unit in &new.units {
            let ranges = later.entry(unit.look).or_default();
            ranges.push_back(unit.range.clone());
        }

        let mut motion = Self::default();
        let mut leaps = 0;
        let mut count = 0;
        for unit in &old.units {
            count += 1;
            let Some(range) = later.get_mut(&unit.look).and_then(VecDeque::pop_front) else {
                leaps += 1;
                continue;
            };

            let start = unit.range.start;
            let [from, to] = [&before[unit.range.clone()], &now[range.clone()]];
            let stride = stride(from, to);
            let usual = last.strides.get(&start).copied().unwrap_or_default();
            motion.strides.insert(range.start, stride);
            if is_leap(stride, usual) {
                leaps += 1;
                continue;
            }

            let spots = (0..from.len()).filter_map(|at| {
                let old = old.spots.get(&(start + at))?;
                Some((at, *old, *new.spots.get(&(range.start + at))?))
            });
            let strays = strays(&spots.collect::<Vec<_>>());

            let changed = from.iter().zip(to).enumerate();
            let changed = changed.filter(|(at, (from, to))| from != to && !strays.contains(at));
            motion
                .changes
                .extend(changed.map(|(at, (_, to))| (start + at, *to)));
        }

        motion.is_cut = leaps * 2 > count;
        motion
    }

    /// Tells whether nothing moves.
    pub const fn is_still(&self) -> bool {
        self.changes.is_empty()
    }

    /// Returns the earlier list with everything on its way to the later one.
    pub(super) fn at(&self, share: Share, before: &[Command]) -> impl Iterator<Item = Command> {
        let mut changes = self.changes.iter().peekable();

        before.iter().enumerate().map(move |(at, from)| {
            match changes.next_if(|(changed, _)| *changed == at) {
                Some((_, to)) => between(*from, *to, share),
                None => *from,
            }
        })
    }
}

impl Spot {
    /// Returns where a place is, unless it is behind the viewer.
    fn new(lens: &Matrix, place: [i32; 4]) -> Option<Self> {
        let [x, y, _, depth] = lens.apply(place.map(i64::from));
        let scale =
            |value: i32, size: usize| f64::from(value) / f64::from(depth) * size as f64 / 2.0;

        (depth > 0).then(|| Self {
            place: [scale(x, WIDTH), scale(y, HEIGHT)],
            depth,
        })
    }
}

/// Finds where each command that places a part puts it.
fn spots(commands: &[Command]) -> HashMap<usize, Spot> {
    let mut spots = HashMap::new();
    let mut mode = None;
    let mut lens = Matrix::IDENTITY;

    for (at, command) in commands.iter().enumerate() {
        match (command, mode) {
            (Command::Mode(new), _) => mode = Some(*new),
            (Command::Load(matrix), Some(MatrixMode::Projection)) => lens = *matrix,
            (Command::Load(matrix), Some(MatrixMode::Position)) => {
                spots.extend(Spot::new(&lens, matrix.0[3]).map(|spot| (at, spot)));
            }
            _ => {}
        }
    }

    spots
}

/// Returns the parts of a thing that leap across the screen while most of it does not.
///
/// Each comes with where it was and where it is. Through a narrow lens, a leap can be a small change
/// of the matrix. What only flies past also changes its distance.
fn strays(parts: &[(usize, Spot, Spot)]) -> Vec<usize> {
    let shift = |old: &Spot, new: &Spot, axis: usize| new.place[axis] - old.place[axis];
    let usual = [0, 1].map(|axis| {
        let shifts = parts.iter().map(|(_, old, new)| shift(old, new, axis));
        let mut shifts: Vec<_> = shifts.collect();
        shifts.sort_by(f64::total_cmp);
        shifts.get(shifts.len() / 2).copied().unwrap_or_default()
    });

    let leaps = |(_, old, new): &&(usize, Spot, Spot)| {
        let [x, y] = [0, 1].map(|axis| shift(old, new, axis) - usual[axis]);
        old.depth == new.depth && x.hypot(y) >= f64::from(LEAP)
    };
    parts.iter().filter(leaps).map(|(at, ..)| *at).collect()
}

/// Splits a list into the things that it draws.
fn units(commands: &[Command]) -> Vec<Unit> {
    let mut units = Vec::new();
    let mut start = 0;
    let mut end = 0;
    let mut is_placed = false;

    for (at, command) in commands.iter().enumerate() {
        match command {
            Command::Load(_) => is_placed = true,
            // Things that are placed once can have several surfaces.
            Command::Begin(_) if is_placed => {
                if end > start {
                    units.push(Unit::new(commands, start..end));
                    start = end;
                }
                is_placed = false;
            }
            Command::End => end = at + 1,
            _ => {}
        }
    }

    units.push(Unit::new(commands, start..commands.len()));
    units
}

impl Unit {
    fn new(commands: &[Command], range: Range<usize>) -> Self {
        /// The parts of the attributes that say how opaque polygons are, and which belong together.
        const ALPHA: u32 = 31 << 16;
        const GROUP: u32 = 63 << 24;

        let commands = &commands[range.clone()];
        let is_named = commands.iter().any(|it| matches!(it, Command::Name(_)));
        // Something with a name can get another group in each picture.
        let ignored = if is_named { ALPHA | GROUP } else { ALPHA };

        let mut look = Look::default();
        for command in commands {
            hash(command, ignored, &mut look);
        }

        Self {
            range,
            look: look.finish(),
        }
    }
}

/// Adds what a command says about the look of a thing, without the `ignored` attributes.
fn hash(command: &Command, ignored: u32, look: &mut impl Hasher) {
    std::mem::discriminant(command).hash(look);
    match command {
        Command::Attributes(attributes) => (attributes & !ignored).hash(look),
        Command::Name(name) => name.hash(look),
        Command::Texture(texture) => texture.hash(look),
        Command::TexturePalette(palette) => palette.hash(look),
        Command::Vertex(corner) => corner.hash(look),
        Command::VertexBy(distance) => distance.hash(look),
        Command::TexturePoint(point) => point.hash(look),
        _ => {}
    }
}

/// Measures the largest movement in a thing, compared with its size and distance.
fn stride(from: &[Command], to: &[Command]) -> f64 {
    let strides = from.iter().zip(to).filter_map(|pair| match pair {
        (Command::Load(from), Command::Load(to)) => Some(matrix_stride(from, to)),
        _ => None,
    });

    strides.fold(0.0, f64::max)
}

fn matrix_stride(from: &Matrix, to: &Matrix) -> f64 {
    let rows = from.0.iter().zip(&to.0).map(|(from, to)| {
        let size = length(*from).max(length(*to));
        let change = length(std::array::from_fn(|at| to[at].wrapping_sub(from[at])));

        if size > 0.0 { change / size } else { 0.0 }
    });

    rows.fold(0.0, f64::max)
}

/// Tells whether a stride is a leap to another place, for something that usually takes others.
fn is_leap(stride: f64, usual: f64) -> bool {
    const SLACK: f64 = 0.2;
    const FACTOR: f64 = 3.0;

    stride > usual * FACTOR + SLACK
}

/// Returns a command on the way to another one of the same kind.
fn between(from: Command, to: Command, share: Share) -> Command {
    match (from, to) {
        (Command::Load(from), Command::Load(to)) => Command::Load(turn(&from, &to, share)),
        (Command::Multiply(from), Command::Multiply(to)) => {
            Command::Multiply(turn(&from, &to, share))
        }
        (Command::Scale(from), Command::Scale(to)) => {
            Command::Scale(std::array::from_fn(|at| part(from[at], to[at], share)))
        }
        _ => from,
    }
}

/// Returns a number on the way to another one.
pub(crate) fn part(from: i32, to: i32, share: Share) -> i32 {
    let distance = i64::from(to) - i64::from(from);
    let moved = i64::from(from) + ((distance * i64::from(share) + 0x800) >> 12);
    moved as i32
}

/// Returns a matrix on the way to another one. What turns keeps its size.
fn turn(from: &Matrix, to: &Matrix, share: Share) -> Matrix {
    let share_of_one = f64::from(share) / 4096.0;

    Matrix(std::array::from_fn(|row| {
        let [from, to] = [from.0[row], to.0[row]];
        let straight = std::array::from_fn(|at| part(from[at], to[at], share));
        // The last row is a place, and has no size.
        if row == 3 {
            return straight;
        }

        let size = length(from) + (length(to) - length(from)) * share_of_one;
        let shrunk = length(straight);
        if shrunk == 0.0 {
            return straight;
        }
        straight.map(|value| (f64::from(value) * size / shrunk).round() as i32)
    }))
}

fn length(row: [i32; 4]) -> f64 {
    row.map(|value| f64::from(value).powi(2))
        .iter()
        .sum::<f64>()
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(x: f64, y: f64) -> Spot {
        Spot {
            place: [x, y],
            depth: 1,
        }
    }

    #[test]
    fn names_find_things_in_other_groups() {
        let thing = |name: u64, group: u32, x: i32| {
            let mut matrix = Matrix::IDENTITY;
            matrix.0[3][0] = x;
            [
                Command::Name(name),
                Command::Attributes(group << 24),
                Command::Load(matrix),
                Command::Begin(crate::Primitive::Quads),
                Command::End,
            ]
        };
        let before = [thing(1, 1, 0), thing(2, 2, 100)].concat();
        let now = [thing(3, 1, 200), thing(1, 2, 0), thing(2, 3, 100)].concat();

        let [old, new] = [&before, &now].map(|commands| Things::new(commands));
        let motion = Motion::new(&Motion::default(), (&before, &old), (&now, &new));
        assert!(!motion.is_cut);
        assert!(motion.at(2048, &before).eq(before.iter().copied()));
    }

    #[test]
    fn only_parts_that_leave_the_rest_are_strays() {
        let rest = (0..3).map(|at| (at, spot(0.0, 0.0), spot(0.0, 90.0)));
        let mut parts: Vec<_> = rest.collect();
        assert!(strays(&parts).is_empty());

        parts.push((3, spot(-200.0, 0.0), spot(0.0, 90.0)));
        assert_eq!(strays(&parts), [3]);
    }
}
