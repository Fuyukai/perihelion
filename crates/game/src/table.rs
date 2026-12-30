use serde::{Deserialize, Serialize};

/// One of the game's tables of numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataTable {
    columns: usize,
    cells: Vec<u16>,
}

impl DataTable {
    /// Parses a table file, or returns nothing if it is truncated.
    pub fn parse(file: &[u8]) -> Option<Self> {
        let mut words = file
            .as_chunks::<2>()
            .0
            .iter()
            .map(|bytes| u16::from_le_bytes(*bytes));
        let columns = usize::from(words.next()?);
        let rows = usize::from(words.next()?);
        let cells: Vec<_> = words.take(columns * rows).collect();

        (cells.len() == columns * rows).then_some(Self { columns, cells })
    }

    /// Returns the number of columns.
    pub const fn columns(&self) -> usize {
        self.columns
    }

    /// Returns the number of rows.
    pub fn rows(&self) -> usize {
        self.cells.len().checked_div(self.columns).unwrap_or(0)
    }

    /// Reads a cell, or zero outside of the table.
    pub fn get(&self, row: i32, column: i32) -> u16 {
        self.index(row, column)
            .and_then(|index| self.cells.get(index))
            .copied()
            .unwrap_or_default()
    }

    /// Writes a cell, if it is inside the table.
    pub fn set(&mut self, row: i32, column: i32, value: u16) {
        let cell = self
            .index(row, column)
            .and_then(|index| self.cells.get_mut(index));
        if let Some(cell) = cell {
            *cell = value;
        }
    }

    /// Returns the cells of a row.
    pub fn row(&self, row: usize) -> Option<&[u16]> {
        self.cells.chunks(self.columns.max(1)).nth(row)
    }

    /// Replaces the cells of a row, if both it and the new cells exist.
    pub fn set_row(&mut self, row: usize, cells: &[u16]) {
        let target = self.cells.chunks_mut(self.columns.max(1)).nth(row);
        for (target, cell) in target.into_iter().flatten().zip(cells) {
            *target = *cell;
        }
    }

    /// Turns the cells into their differences from another table, or such differences back into the cells.
    pub(crate) fn differ(&mut self, from: &Self) {
        for (cell, other) in self.cells.iter_mut().zip(&from.cells) {
            *cell ^= other;
        }
    }

    /// Finds a cell as the game does, which lets a column run on into later rows.
    fn index(&self, row: i32, column: i32) -> Option<usize> {
        let columns = i32::try_from(self.columns).ok()?;
        usize::try_from(row.checked_mul(columns)?.checked_add(column)?).ok()
    }
}
