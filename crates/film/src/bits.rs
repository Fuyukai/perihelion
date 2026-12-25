use crate::tables::Code;

/// Bits in a unit.
const UNIT: usize = 16;

/// Reads bits from units of 16 bits, the highest ones first.
#[derive(Debug, Clone)]
pub struct Bits<'data> {
    data: &'data [u8],
    position: usize,
}

impl<'data> Bits<'data> {
    /// Starts at the first unit.
    pub const fn new(data: &'data [u8]) -> Self {
        Self { data, position: 0 }
    }

    /// Returns the position after the last unit that was read from, in bytes.
    pub const fn end(&self) -> usize {
        self.position.div_ceil(UNIT) * UNIT / 8
    }

    /// Reads a number with up to 32 bits. Zeros follow the end.
    pub fn take(&mut self, count: u32) -> u32 {
        let value = self.peek(count);
        self.position += count as usize;
        value
    }

    /// Reads a single bit.
    pub fn flag(&mut self) -> bool {
        self.take(1) == 1
    }

    /// Reads a number whose length depends on its size.
    pub fn number(&mut self) -> usize {
        let zeros = self.peek(32).leading_zeros().min(16);
        self.take(zeros);
        (self.take(zeros + 1) as usize).saturating_sub(1)
    }

    /// Reads a number whose length depends on its size, and which can be negative.
    pub fn signed(&mut self) -> i32 {
        let number = self.number().cast_signed() as i32;
        if number & 1 == 1 {
            (number + 1) >> 1
        } else {
            -(number >> 1)
        }
    }

    /// Reads a symbol with a table that has an entry for each combination of bits.
    pub fn symbol<const COUNT: usize>(&mut self, codes: &[Code; COUNT]) -> u16 {
        let code = codes[self.peek(COUNT.ilog2()) as usize];
        self.position += usize::from(code.length);
        code.symbol
    }

    fn peek(&self, count: u32) -> u32 {
        let first = self.position / UNIT * 2;
        let units = (first..first + 6).step_by(2).fold(0, |sum, at| {
            let unit = self
                .data
                .get(at..at + 2)
                .map_or([0; 2], |unit| [unit[0], unit[1]]);
            sum << UNIT | u64::from(u16::from_le_bytes(unit))
        });
        let below = 3 * UNIT - self.position % UNIT - count as usize;

        (units >> below & ((1 << count) - 1)) as u32
    }
}
