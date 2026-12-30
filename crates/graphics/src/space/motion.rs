use std::{
    borrow::Cow,
    collections::HashMap,
    hash::{BuildHasherDefault, Hash, Hasher},
    mem::discriminant,
    ops::Range,
};

use super::{Command, Matrix, MatrixMode};
use crate::{
    HEIGHT, WIDTH,
    flow::LEAP,
    pairing::{Place, Trace, change, pair},
};

/// How far a change has come, where 4096 stands for the whole.
pub type Share = i32;

/// The numbers of a matrix that say where and how something stands.
const PLACE_SIZE: usize = 12;

/// A model, a particle, or anything else that a list of commands draws after it was placed.
#[derive(Debug, Clone)]
struct Unit {
    /// Its own commands, without those for cameras and lights before it.
    range: Range<usize>,
    /// Stands for all that stays the same while it moves.
    look: u64,
    /// Where it is in the world, so that nothing seems to move only because the camera does.
    place: Place<PLACE_SIZE>,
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
    /// The commands that belong to none of them, such as those for cameras and lights.
    settings: Vec<usize>,
    /// Where each command that places a part puts it.
    spots: Table<usize, Spot>,
}

impl Things {
    pub fn new(commands: &[Command]) -> Self {
        let units = units(commands);
        let mut settings = Vec::new();
        let mut end = 0;
        for unit in &units {
            settings.extend(end..unit.range.start);
            end = unit.range.end;
        }
        settings.extend(end..commands.len());

        Self {
            units,
            settings,
            spots: spots(commands),
        }
    }
}

/// A table whose keys are numbers, of which many are looked up in every step.
type Table<Key, Value> = HashMap<Key, Value, BuildHasherDefault<Look>>;

/// Sums up what a thing looks like. Many of them are compared in every step.
#[derive(Default)]
pub(super) struct Look(u64);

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

    fn write_usize(&mut self, number: usize) {
        self.write_u64(number as u64);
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
    /// How far each thing and each camera in the later list has moved, by its first command.
    strides: Table<usize, f64>,
    /// The way that each thing in the later list has come, by its first command.
    drifts: Table<usize, Place<PLACE_SIZE>>,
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
        let mut motion = Self::default();
        let partners = last.partners(&old.units, &new.units, &mut motion.drifts);

        // How many things there are of each look, and how many of them leap.
        let mut looks: Table<u64, [usize; 2]> = Table::default();
        for (unit, partner) in old.units.iter().zip(partners) {
            let [count, leaps] = looks.entry(unit.look).or_default();
            *count += 1;
            let Some(range) = partner.map(|partner| new.units[partner].range.clone()) else {
                *leaps += 1;
                continue;
            };

            let start = unit.range.start;
            let [from, to] = [&before[unit.range.clone()], &now[range.clone()]];
            let stride = stride(from, to);
            let usual = last.strides.get(&start).copied().unwrap_or_default();
            motion.strides.insert(range.start, stride);
            if is_leap(stride, usual) {
                *leaps += 1;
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
                .extend(changed.map(|(at, (_, to))| (start + at, to.clone())));
        }

        motion.follow_settings(last, (before, old), (now, new));
        motion.changes.sort_unstable_by_key(|(at, _)| *at);
        // Many copies of one thing, such as dust, do not decide this alone.
        let gone = looks.values().filter(|[count, leaps]| leaps * 2 > *count);
        let leaps: usize = looks.values().map(|[_, leaps]| leaps).sum();
        motion.is_cut = gone.count() * 2 > looks.len() && leaps * 2 > old.units.len();
        motion
    }

    /// Finds things in a later list, after this motion has led to the earlier one.
    ///
    /// `drifts` takes the way that each of them has come.
    fn partners(
        &self,
        old: &[Unit],
        new: &[Unit],
        drifts: &mut Table<usize, Place<PLACE_SIZE>>,
    ) -> Vec<Option<usize>> {
        let mut groups: Table<u64, [Vec<usize>; 2]> = Table::default();
        for (side, units) in [old, new].into_iter().enumerate() {
            for (at, unit) in units.iter().enumerate() {
                groups.entry(unit.look).or_default()[side].push(at);
            }
        }

        let mut partners = vec![None; old.len()];
        for [before, now] in groups.values() {
            let trace = |at: &usize| Trace {
                place: old[*at].place,
                drift: self
                    .drifts
                    .get(&old[*at].range.start)
                    .copied()
                    .unwrap_or_default(),
            };
            let traces: Vec<_> = before.iter().map(trace).collect();
            let places: Vec<_> = now.iter().map(|at| new[*at].place).collect();

            for (index, partner) in pair(&traces, &places).into_iter().enumerate() {
                partners[before[index]] = partner.map(|partner| now[partner]);

                // Something that starts too fast to be certain is found again in the next step.
                let likely = (before.len() == now.len()).then_some(index);
                if let Some(to) = partner.or(likely) {
                    let drift = change(&traces[index].place, &places[to]);
                    drifts.insert(new[now[to]].range.start, drift);
                }
            }
        }
        partners
    }

    /// Lets cameras follow those in the later list, if it has the same ones.
    fn follow_settings(
        &mut self,
        last: &Self,
        (before, old): (&[Command], &Things),
        (now, new): (&[Command], &Things),
    ) {
        let pairs = || {
            old.settings
                .iter()
                .copied()
                .zip(new.settings.iter().copied())
        };
        let is_alike =
            |(from, to): (usize, usize)| discriminant(&before[from]) == discriminant(&now[to]);
        if old.settings.len() != new.settings.len() || !pairs().all(is_alike) {
            return;
        }

        for (from, to) in pairs().filter(|(from, to)| before[*from] != now[*to]) {
            let stride = stride(&before[from..=from], &now[to..=to]);
            let usual = last.strides.get(&from).copied().unwrap_or_default();
            self.strides.insert(to, stride);
            if !is_leap(stride, usual) {
                self.changes.push((from, now[to].clone()));
            }
        }
    }

    /// Tells whether nothing moves.
    pub const fn is_still(&self) -> bool {
        self.changes.is_empty()
    }

    /// Returns the earlier list with everything on its way to the later one.
    pub(super) fn at<'scene>(
        &'scene self,
        share: Share,
        before: &'scene [Command],
    ) -> impl Iterator<Item = Cow<'scene, Command>> {
        let mut changes = self.changes.iter().peekable();

        before.iter().enumerate().map(move |(at, from)| {
            match changes.next_if(|(changed, _)| *changed == at) {
                Some((_, to)) => Cow::Owned(between(from, to, share)),
                None => Cow::Borrowed(from),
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
fn spots(commands: &[Command]) -> Table<usize, Spot> {
    let mut spots = Table::default();
    let mut mode = None;
    let mut lens = Matrix::IDENTITY;

    for (at, command) in commands.iter().enumerate() {
        match (command, mode) {
            (Command::Mode(new), _) => mode = Some(*new),
            (Command::Load(matrix), Some(MatrixMode::Projection)) => lens = **matrix,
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
    let mut camera = Matrix::IDENTITY;

    for (at, command) in commands.iter().enumerate() {
        match command {
            Command::Load(_) => is_placed = true,
            // Things that are placed once can have several surfaces.
            Command::Begin(_) | Command::Shell(_) if is_placed => {
                if end > start {
                    units.push(Unit::new(commands, start..end, &camera));
                }
                start = end + settings(&commands[end..at]);
                camera = last_camera(&commands[end..start]).unwrap_or(camera);
                is_placed = false;
            }
            _ => {}
        }
        if matches!(command, Command::End | Command::Shell(_)) {
            end = at + 1;
        }
    }

    if end > start {
        units.push(Unit::new(commands, start..end, &camera));
    }
    units
}

/// Returns the matrix of the last camera among commands that place no thing.
fn last_camera(settings: &[Command]) -> Option<Matrix> {
    let mut pairs = settings.windows(2).rev();

    pairs.find_map(|pair| match pair {
        [
            Command::Mode(MatrixMode::PositionAndDirection),
            Command::Load(matrix),
        ] => Some(**matrix),
        _ => None,
    })
}

/// Counts the commands for cameras and lights in front of those that place a thing.
fn settings(commands: &[Command]) -> usize {
    let mut mode = None;
    let mut count = 0;

    for (at, command) in commands.iter().enumerate() {
        let next = commands.get(at + 1);
        let is_setting = match command {
            Command::Mode(new) => {
                mode = Some(*new);
                // Another one follows at once.
                at == count && matches!(next, Some(Command::Mode(_)))
            }
            // The direction of a part comes right before its position.
            Command::Load(_) if mode == Some(MatrixMode::PositionAndDirection) => !matches!(
                next,
                Some(Command::Store(_) | Command::Mode(MatrixMode::Position))
            ),
            Command::Load(_) | Command::Store(_) => mode == Some(MatrixMode::Projection),
            Command::Viewport(_)
            | Command::Pop(_)
            | Command::Swap
            | Command::LightDirection(..)
            | Command::LightColour(..) => true,
            _ => false,
        };
        if is_setting {
            count = at + 1;
        }
    }

    count
}

impl Unit {
    fn new(commands: &[Command], range: Range<usize>, camera: &Matrix) -> Self {
        /// The parts of the attributes that say how opaque polygons are, and which belong together.
        const ALPHA: u32 = 31 << 16;
        const GROUP: u32 = 63 << 24;

        let commands = &commands[range.clone()];
        let place = place(commands, camera);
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
            place,
        }
    }
}

/// Returns where the first part of a thing is in the world that a camera looks at.
fn place(commands: &[Command], camera: &Matrix) -> Place<PLACE_SIZE> {
    const ONE: f64 = 4096.0;

    let pairs = commands.windows(2);
    let mut matrices = pairs.filter_map(|pair| match pair {
        [Command::Mode(MatrixMode::Position), Command::Load(matrix)] => Some(matrix),
        _ => None,
    });

    let rows = matrices.next().map(|matrix| matrix.0).unwrap_or_default();
    std::array::from_fn(|at| {
        let [row, axis] = [at / 3, at % 3];
        // Only the last row is a place, and the others are directions.
        let origin = if row == 3 { camera.0[3] } else { [0; 4] };
        let parts = (0..3).map(|part| {
            let way = f64::from(rows[row][part]) - f64::from(origin[part]);
            way * f64::from(camera.0[axis][part]) / ONE
        });
        parts.sum()
    })
}

/// Adds what a command says about the look of a thing, without the `ignored` attributes.
pub(super) fn hash(command: &Command, ignored: u32, look: &mut impl Hasher) {
    discriminant(command).hash(look);
    match command {
        Command::Attributes(attributes) => (attributes & !ignored).hash(look),
        Command::Name(name) => name.hash(look),
        Command::Texture(texture) => texture.hash(look),
        Command::TexturePalette(palette) => palette.hash(look),
        Command::Vertex(corner) => corner.hash(look),
        Command::VertexBy(distance) => distance.hash(look),
        Command::TexturePoint(point) => point.hash(look),
        Command::Shell(shell) => shell.hash(look),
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
fn between(from: &Command, to: &Command, share: Share) -> Command {
    match (from, to) {
        (Command::Load(from), Command::Load(to)) => Command::Load(turn(from, to, share).into()),
        (Command::Multiply(from), Command::Multiply(to)) => {
            Command::Multiply(turn(from, to, share).into())
        }
        (Command::Scale(from), Command::Scale(to)) => {
            Command::Scale(std::array::from_fn(|at| part(from[at], to[at], share)))
        }
        _ => from.clone(),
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
                Command::Load(matrix.into()),
                Command::Begin(crate::Primitive::Quads),
                Command::End,
            ]
        };
        let before = [thing(1, 1, 0), thing(2, 2, 100)].concat();
        let now = [thing(3, 1, 200), thing(1, 2, 0), thing(2, 3, 100)].concat();

        let [old, new] = [&before, &now].map(|commands| Things::new(commands));
        let motion = Motion::new(&Motion::default(), (&before, &old), (&now, &new));
        assert!(!motion.is_cut);
        assert!(
            motion
                .at(2048, &before)
                .eq(before.iter().map(Cow::Borrowed))
        );
    }

    #[test]
    fn a_camera_moves_what_stays_in_the_world() {
        let at = |x: i32| {
            let mut matrix = Matrix::IDENTITY;
            matrix.0[3][0] = x;
            Command::Load(matrix.into())
        };
        let scene = |camera: i32, things: &[i32]| {
            let aim = [
                Command::Mode(MatrixMode::PositionAndDirection),
                at(camera),
                Command::Mode(MatrixMode::PositionAndDirection),
                at(camera),
            ];
            let things = things.iter().flat_map(|x| {
                [
                    Command::Mode(MatrixMode::PositionAndDirection),
                    Command::Mode(MatrixMode::Position),
                    at(camera + x),
                    Command::Store(0),
                    Command::Begin(crate::Primitive::Quads),
                    Command::End,
                ]
            });
            aim.into_iter().chain(things).collect::<Vec<_>>()
        };
        let before = scene(0, &[0, 1000, 2000]);
        let now = scene(1000, &[1000, 2000]);

        let [old, new] = [&before, &now].map(|commands| Things::new(commands));
        let partners = Motion::default().partners(&old.units, &new.units, &mut Table::default());
        assert_eq!(partners, [None, Some(0), Some(1)]);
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
