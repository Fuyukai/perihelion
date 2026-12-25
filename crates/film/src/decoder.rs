use std::mem;

use crate::{
    bits::Bits,
    intra::{Block, Mode},
    picture::{Picture, Plane},
    tables::{
        ADDITIONS, BLOCKS, COEFFICIENTS, LARGE_SCALES, MOTIONS, MOVED_BLOCKS, MOVED_QUARTERS,
        ORDERS, QUARTERS, SMALL_SCALES,
    },
};

const MACROBLOCK: usize = 16;
/// Mode of a neighbour that has none.
const NO_MODE: u8 = 9;

/// Turns the chunks of a film into pictures.
#[derive(Debug, Clone)]
pub struct Decoder {
    /// The last pictures. New ones take the place of the oldest.
    pictures: [Picture; 6],
    current: usize,
    precision: i32,
}

impl Decoder {
    /// Starts with black pictures.
    pub fn new(size: [usize; 2]) -> Self {
        Self {
            pictures: std::array::from_fn(|_| Picture::new(size)),
            current: 0,
            precision: 0,
        }
    }

    /// Returns the latest picture.
    pub fn latest(&self) -> &Picture {
        &self.pictures[(self.current + 5) % 6]
    }

    /// Decodes the next picture, and returns its size. Returns nothing if the data is damaged.
    pub fn decode(&mut self, data: &[u8]) -> Option<usize> {
        let mut bits = Bits::new(data);
        let is_key = bits.flag();
        let mut table = 0;

        if is_key {
            // The first of these bits stands for a variant that is not on the DS.
            if bits.flag() {
                return None;
            }
            table = usize::from(bits.flag());
            self.precision = bits.take(6).cast_signed();
        } else {
            self.precision += bits.signed();
        }

        let scales = scales(self.precision)?;
        let mut target = mem::take(&mut self.pictures[self.current]);
        let mut task = Task {
            bits,
            target: &mut target,
            past: &self.pictures,
            current: self.current,
            table,
            scales,
            modes: [NO_MODE; 20],
            motions: vec![[0; 2]; self.latest().planes[0].size[0] / MACROBLOCK + 3],
        };
        let result = task.picture(is_key);
        let size = task.bits.end();

        self.pictures[self.current] = target;
        self.current = (self.current + 1) % 6;
        result.map(|()| size)
    }
}

/// Tells whether a picture does not depend on others.
pub fn is_key(data: &[u8]) -> bool {
    Bits::new(data).flag()
}

/// Returns the factors for blocks of four and of eight.
fn scales(precision: i32) -> Option<[[i32; 64]; 2]> {
    let shift = u32::try_from(precision / 6 - 2)
        .ok()
        .filter(|shift| *shift < 25)?;
    let kind = usize::try_from(precision % 6).ok()?;

    let mut small = [0; 64];
    for (scale, factor) in small.iter_mut().zip(SMALL_SCALES[kind]) {
        *scale = i32::from(factor) << (shift + 2);
    }
    Some([
        small,
        LARGE_SCALES[kind].map(|factor| i32::from(factor) << shift),
    ])
}

/// A picture that is being decoded.
struct Task<'film> {
    bits: Bits<'film>,
    target: &'film mut Picture,
    past: &'film [Picture; 6],
    current: usize,
    /// Number of the table for coefficients.
    table: usize,
    scales: [[i32; 64]; 2],
    /// Modes of the small blocks in a macroblock, after a row of those above it.
    modes: [u8; 20],
    /// The expected motion, followed by that of the macroblocks in a row.
    motions: Vec<[i32; 2]>,
}

/// Part of a picture that moves.
#[derive(Clone, Copy)]
struct Part {
    corner: [usize; 2],
    size: [usize; 2],
}

impl Task<'_> {
    fn picture(&mut self, is_key: bool) -> Option<()> {
        let [width, height] = self.target.planes[0].size;

        for y in (0..height).step_by(MACROBLOCK) {
            for x in (0..width).step_by(MACROBLOCK) {
                if is_key {
                    let has_modes = self.bits.flag();
                    self.macroblock([x, y], has_modes)?;
                } else {
                    self.moved_macroblock([x, y])?;
                }
            }
        }

        Some(())
    }

    /// Decodes a macroblock that follows from its surroundings.
    fn macroblock(&mut self, corner: [usize; 2], has_modes: bool) -> Option<()> {
        let mut coded = *BLOCKS.get(self.bits.number())?;

        let mode = if has_modes {
            None
        } else {
            Some(self.common_mode(&[0], corner, 16))
        };
        for block in quarters(corner, 8) {
            self.block(0, block, mode, coded & 1 == 1)?;
            coded >>= 1;
        }

        let corner = corner.map(|part| part / 2);
        let mode = self.common_mode(&[1, 2], corner, 8);
        for plane in [1, 2] {
            self.block(plane, corner, Some(mode), coded & 1 == 1)?;
            coded >>= 1;
        }

        Some(())
    }

    /// Reads a mode for all blocks of a macroblock. Slopes are filled as a whole.
    fn common_mode(&mut self, planes: &[usize], corner: [usize; 2], size: i32) -> Mode {
        let mode = Mode::new(self.bits.take(3) as u8);
        if mode != Mode::Slope {
            return mode;
        }

        for plane in planes {
            self.fill(*plane, corner, size, mode);
        }
        Mode::Keep
    }

    /// Decodes a block of eight. Without a mode, it is read.
    fn block(
        &mut self,
        plane: usize,
        corner: [usize; 2],
        mode: Option<Mode>,
        is_coded: bool,
    ) -> Option<()> {
        let split = if is_coded { self.bits.number() } else { 0 };
        if split == 0 {
            let mode = mode.unwrap_or_else(|| self.next_mode(corner, 8));
            self.fill(plane, corner, 8, mode);
            return if is_coded {
                self.coefficients(plane, corner, 8)
            } else {
                Some(())
            };
        }

        let mut coded = *QUARTERS.get(split - 1)?;
        for corner in quarters(corner, 4) {
            let mode = mode.unwrap_or_else(|| self.next_mode(corner, 4));
            self.fill(plane, corner, 4, mode);
            if coded & 1 == 1 {
                self.coefficients(plane, corner, 4)?;
            }
            coded >>= 1;
        }

        Some(())
    }

    /// Reads the mode of a block, which is often that of a neighbour.
    fn next_mode(&mut self, [x, y]: [usize; 2], size: usize) -> Mode {
        const MEAN: u8 = 3;

        let index = (y & 12) | (x / 4 % 4);
        let left = if index % 4 == 0 {
            NO_MODE
        } else {
            self.modes[index + 3]
        };
        let expected = match self.modes[index].min(left) {
            NO_MODE => MEAN,
            mode => mode,
        };
        let mode = if self.bits.flag() {
            expected
        } else {
            let other = self.bits.take(3) as u8;
            other + u8::from(other >= expected)
        };

        let covered: &[usize] = if size == 8 { &[4, 5, 8, 9] } else { &[4] };
        for offset in covered {
            self.modes[index + offset] = mode;
        }
        Mode::new(mode)
    }

    fn fill(&mut self, plane: usize, corner: [usize; 2], size: i32, mode: Mode) {
        let block = Block {
            corner: corner.map(|part| part as i32),
            size,
        };
        block.fill(&mut self.target.planes[plane], mode, || self.bits.signed());
    }

    /// Decodes a macroblock that follows from earlier pictures.
    fn moved_macroblock(&mut self, corner: [usize; 2]) -> Option<()> {
        const OWN: u16 = 6;
        const OWN_WITH_MODES: u16 = 7;

        let column = corner[0] / MACROBLOCK + 2;
        self.motions[0] = [0, 1].map(|axis| {
            let mut near =
                [-1, 0, 1].map(|side| self.motions[column.wrapping_add_signed(side)][axis]);
            near.sort_unstable();
            near[1]
        });
        self.motions[column] = [0; 2];

        let part = Part {
            corner,
            size: [MACROBLOCK; 2],
        };
        let action = self.bits.symbol(&MOTIONS[0]);
        if matches!(action, OWN | OWN_WITH_MODES) {
            return self.macroblock(corner, action == OWN_WITH_MODES);
        }
        self.motion(part, action, column)?;

        let mut coded = *MOVED_BLOCKS.get(self.bits.number())?;
        for corner in quarters(corner, 8) {
            self.change(0, corner, coded & 1 == 1)?;
            coded >>= 1;
        }
        for plane in [1, 2] {
            self.change(plane, corner.map(|part| part / 2), coded & 1 == 1)?;
            coded >>= 1;
        }

        Some(())
    }

    /// Adds coefficients to a block that was taken from an earlier picture.
    fn change(&mut self, plane: usize, corner: [usize; 2], is_coded: bool) -> Option<()> {
        if !is_coded {
            return Some(());
        }

        let split = self.bits.number();
        if split == 0 {
            return self.coefficients(plane, corner, 8);
        }

        let mut coded = *MOVED_QUARTERS.get(split)?;
        for corner in quarters(corner, 4) {
            if coded & 1 == 1 {
                self.coefficients(plane, corner, 4)?;
            }
            coded >>= 1;
        }

        Some(())
    }

    /// Copies a part from an earlier picture, or divides it further.
    fn motion(&mut self, part: Part, action: u16, column: usize) -> Option<()> {
        const TOP_AND_BOTTOM: u16 = 8;

        if action > 5 {
            let axis = usize::from(action == TOP_AND_BOTTOM);
            let mut half = part;
            half.size[axis] /= 2;
            let [width, height] = half
                .size
                .map(|size| MACROBLOCK.ilog2().saturating_sub(size.ilog2()) as usize);

            for _ in 0..2 {
                let action = self.bits.symbol(MOTIONS.get(height * 4 + width)?);
                self.motion(half, action, column)?;
                half.corner[axis] += half.size[axis];
            }
            return Some(());
        }

        let mut motion = self.motions[0];
        if action > 0 {
            for component in &mut motion {
                *component += self.bits.signed();
            }
        }
        self.motions[column] = motion;

        let source = (self.current + 6 - usize::from(action.max(1))) % 6;
        for (index, (plane, source)) in self
            .target
            .planes
            .iter_mut()
            .zip(&self.past[source].planes)
            .enumerate()
        {
            let halvings = u32::from(index > 0);
            let part = Part {
                corner: part.corner.map(|value| value >> halvings),
                size: part.size.map(|value| value >> halvings),
            };
            copy(plane, source, part, motion.map(|value| value >> halvings))?;
        }

        Some(())
    }

    /// Reads the coefficients of a block, and adds what they stand for.
    fn coefficients(&mut self, plane: usize, corner: [usize; 2], size: usize) -> Option<()> {
        /// Half of what the last shift removes.
        const ROUNDING: i32 = 32;

        let is_large = usize::from(size == 8);
        let order = ORDERS[is_large];
        let mut matrix = [0; 64];
        let mut place = 0;

        loop {
            let (is_last, zeros, level) = self.coefficient();
            place += zeros;
            let at = usize::from(*order.get(place)?);
            matrix[at] = self.scales[is_large][place].wrapping_mul(level);

            if is_last {
                break;
            }
            place += 1;
        }

        matrix[0] += ROUNDING;
        let matrix = &mut matrix[..size * size];
        transform(matrix, size);
        for y in 0..size {
            for x in 0..y {
                matrix.swap(y * size + x, x * size + y);
            }
        }
        transform(matrix, size);

        for (y, changes) in (corner[1]..).zip(matrix.chunks_exact(size)) {
            let row = self.target.planes[plane].row_mut([corner[0], y], size)?;
            for (sample, change) in row.iter_mut().zip(changes) {
                *sample = (i32::from(*sample) + (change >> 6)).clamp(0, 0xff) as u8;
            }
        }
        Some(())
    }

    /// Reads whether a coefficient is the last one, the number of zeros before it, and itself.
    fn coefficient(&mut self) -> (bool, usize, i32) {
        const LAST: usize = 64;
        const ZEROS: usize = 128;

        let table = self.table;
        let additions = &ADDITIONS[table];
        let read = |bits: &mut Bits<'_>| {
            let symbol = usize::from(bits.symbol(&COEFFICIENTS[table]));
            (symbol >> 11 == 1, symbol >> 5 & 0x3f, symbol & 0x1f)
        };

        let (mut is_last, mut zeros, mut level) = read(&mut self.bits);
        if level == 0 {
            let is_other = self.bits.flag();
            if is_other && self.bits.flag() {
                let is_last = self.bits.flag();
                let zeros = self.bits.take(6) as usize;
                let level = (self.bits.take(12) << 20).cast_signed() >> 20;
                return (is_last, zeros, level);
            }

            (is_last, zeros, level) = read(&mut self.bits);
            let row = if is_last { LAST } else { 0 };
            if is_other {
                zeros += usize::from(additions[ZEROS + row + level]);
            } else {
                level += usize::from(additions[row + zeros]);
            }
        }

        let level = level as i32;
        (
            is_last,
            zeros,
            if self.bits.flag() { -level } else { level },
        )
    }
}

/// Returns the corners of the four parts of a square.
fn quarters([x, y]: [usize; 2], size: usize) -> [[usize; 2]; 4] {
    [[x, y], [x + size, y], [x, y + size], [x + size, y + size]]
}

/// Copies a part that has moved by a number of half pixels.
fn copy(target: &mut Plane, source: &Plane, part: Part, motion: [i32; 2]) -> Option<()> {
    let [width, height] = part.size;
    let [is_half_x, is_half_y] = motion.map(|value| value & 1 == 1);
    let mut from = [0; 2];
    for axis in 0..2 {
        from[axis] = part.corner[axis].checked_add_signed(motion[axis] as isize >> 1)?;
    }

    for line in 0..height {
        let row = |down: usize| {
            source.row(
                [from[0], from[1] + line + down],
                width + usize::from(is_half_x),
            )
        };
        let top = row(0)?;
        let target = target.row_mut([part.corner[0], part.corner[1] + line], width)?;

        if !is_half_x && !is_half_y {
            target.copy_from_slice(top);
            continue;
        }

        let bottom = if is_half_y { row(1)? } else { top };
        for (x, sample) in target.iter_mut().enumerate() {
            let mean = |row: &[u8]| (row[x] >> 1) + (row[x + 1] >> 1);
            *sample = match (is_half_x, is_half_y) {
                (true, true) => (mean(top) >> 1) + (mean(bottom) >> 1),
                (true, false) => mean(top),
                _ => (top[x] >> 1) + (bottom[x] >> 1),
            };
        }
    }

    Some(())
}

/// Turns each row of coefficients into values.
fn transform(matrix: &mut [i32], size: usize) {
    for row in matrix.chunks_exact_mut(size) {
        if let [a, b, c, d] = *row {
            row.copy_from_slice(&small_wave([a, b, c, d]));
        } else if let [a, b, c, d, e, f, g, h] = *row {
            row.copy_from_slice(&large_wave([a, b, c, d, e, f, g, h]));
        }
    }
}

const fn small_wave([a, b, c, d]: [i32; 4]) -> [i32; 4] {
    let [sum, difference] = [a.wrapping_add(c), a.wrapping_sub(c)];
    let near = b.wrapping_add(d >> 1);
    let far = (b >> 1).wrapping_sub(d);

    [
        sum.wrapping_add(near),
        difference.wrapping_add(far),
        difference.wrapping_sub(far),
        sum.wrapping_sub(near),
    ]
}

fn large_wave([a, b, c, d, e, f, g, h]: [i32; 8]) -> [i32; 8] {
    let total = |parts: [i32; 4]| parts.into_iter().fold(0, i32::wrapping_add);
    let even = small_wave([a, c, e, g]);

    let p = total([h, b, -d, -(d >> 1)]);
    let q = total([h, -b, f, f >> 1]);
    let r = total([f, -d, -h, -(h >> 1)]);
    let s = total([f, d, b, b >> 1]);
    let odd = [
        s.wrapping_sub(r >> 2),
        (p >> 2).wrapping_sub(q),
        p.wrapping_add(q >> 2),
        r.wrapping_add(s >> 2),
    ];

    std::array::from_fn(|at| {
        if at < 4 {
            even[at].wrapping_add(odd[at])
        } else {
            even[7 - at].wrapping_sub(odd[7 - at])
        }
    })
}
