use std::{
    collections::{HashMap, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
};

use super::{Command, Matrix};

/// How far a change has come, where 4096 stands for the whole.
pub type Share = i32;

/// A model, a particle, or anything else that a list of commands draws after it was placed.
#[derive(Debug)]
struct Unit {
    range: Range<usize>,
    /// Stands for all that stays the same while it moves.
    look: u64,
}

/// What changes from one list of commands to a later one that draws the same things.
#[derive(Debug, Clone, Default)]
pub struct Motion {
    /// Positions in the earlier list, each with the command that it turns into.
    changes: Vec<(usize, Command)>,
    /// How far each thing in the later list has moved, by its first command.
    strides: HashMap<usize, f64>,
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

    /// Compares two lists. `last` is what led to the earlier one.
    pub(super) fn new(last: &Self, before: &[Command], now: &[Command]) -> Self {
        let mut later: HashMap<u64, VecDeque<Range<usize>>> = HashMap::new();
        for unit in units(now) {
            later.entry(unit.look).or_default().push_back(unit.range);
        }

        let mut motion = Self::default();
        let mut leaps = 0;
        let mut count = 0;
        for unit in units(before) {
            count += 1;
            let Some(range) = later.get_mut(&unit.look).and_then(VecDeque::pop_front) else {
                leaps += 1;
                continue;
            };

            let start = unit.range.start;
            let [from, to] = [&before[unit.range], &now[range.clone()]];
            let stride = stride(from, to);
            let usual = last.strides.get(&start).copied().unwrap_or_default();
            motion.strides.insert(range.start, stride);
            if is_leap(stride, usual) {
                leaps += 1;
                continue;
            }

            let changed = from.iter().zip(to).enumerate();
            let changed = changed.filter(|(_, (from, to))| from != to);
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
        let mut look = DefaultHasher::new();
        for command in &commands[range.clone()] {
            hash(command, &mut look);
        }

        Self {
            range,
            look: look.finish(),
        }
    }
}

/// Adds what a command says about the look of a thing.
fn hash(command: &Command, look: &mut impl Hasher) {
    /// The part of the attributes that says how opaque polygons are.
    const ALPHA: u32 = 31 << 16;

    std::mem::discriminant(command).hash(look);
    match command {
        Command::Attributes(attributes) => (attributes & !ALPHA).hash(look),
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
