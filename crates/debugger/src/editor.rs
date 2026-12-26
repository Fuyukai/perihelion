use perihelion_script::{Table, table_behind};
use serde::Serialize;

use crate::{Session, Target, state::Teller, view::Describer};

/// What the page needs to know to change a number.
#[derive(Debug, Serialize)]
pub struct Editor {
    /// What the number is.
    name: String,
    /// The number after the current step, as the page shows it.
    value: i32,
    /// The lowest and the highest number that fit.
    range: [i32; 2],
    /// Numbers with a name.
    names: Vec<(i32, String)>,
    /// Whether the current step sets it as well, after any change by hand.
    is_overwritten: bool,
    /// Number of steps that a change forgets.
    replaces: usize,
}

impl Session {
    /// Tells what there is to know about a number that can be changed.
    pub fn editor(&self, target: Target) -> Option<Editor> {
        let describer = Describer::new(self);
        let value = target.read(&describer.after)?;
        let range = target.range(&describer.after);
        let record = &self.history.records()[self.position];
        let is_written = matches!(target, Target::Variable { id } if record.writes.contains(&id));

        Some(Editor {
            name: Teller::new(&describer).target_name(target),
            value,
            range: [*range.start(), *range.end()],
            names: self.value_names(target),
            is_overwritten: is_written || target.read(&describer.before) != Some(value),
            replaces: self.history.now() - self.position,
        })
    }

    /// Returns the numbers that stand for something there.
    fn value_names(&self, target: Target) -> Vec<(i32, String)> {
        let variable = match target {
            Target::Variable { id } => Some(id),
            Target::Cell { table, column, .. } => Table::ALL
                .get(table)
                .and_then(|table| self.phrasing.columns.variable(*table, column.into())),
            Target::Post { .. } => return self.row_names(Table::Character),
            Target::Credits => None,
        };
        let Some(id) = variable else {
            return Vec::new();
        };

        if let Some(annotation) = self.phrasing.annotations.variables.get(&id)
            && !annotation.values.is_empty()
        {
            let values = annotation.values.iter();
            return values
                .map(|(value, name)| (i32::from(*value), name.clone()))
                .collect();
        }

        let table = self.phrasing.variables.get(id).and_then(table_behind);
        table.map_or_else(Vec::new, |table| self.row_names(table))
    }

    /// Returns the rows of a table that have a name.
    fn row_names(&self, table: Table) -> Vec<(i32, String)> {
        let rows = self.shown.world.table(table).rows();
        let rows = 0..i32::try_from(rows).unwrap_or(i32::MAX);

        rows.filter_map(|row| Some((row, self.phrasing.row(table, row)?.to_owned())))
            .collect()
    }
}
