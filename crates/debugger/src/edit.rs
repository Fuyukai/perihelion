use std::ops::RangeInclusive;

use perihelion_game::{CREDIT_LIMIT, Game, credits, set_credits};
use perihelion_script::{Table, VariableKind};
use serde::{Deserialize, Serialize};

/// A number in the game that can be changed by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    /// A script variable.
    Variable {
        /** Its number. */
        id: u16,
    },
    /// A cell of a table.
    Cell {
        /** Position of the table in [`Table::ALL`]. */
        table: usize,
        /** Its row. */
        row: u16,
        /** Its column. */
        column: u16,
    },
    /// Who has a post on the flagship, as a row of the table of characters.
    Post {
        /** Number of the post. */
        post: usize,
    },
    /// The player's money.
    Credits,
}

impl Target {
    /// Returns the number that a game has there, if it can be changed.
    pub fn read(self, game: &Game) -> Option<i32> {
        match self {
            Self::Variable { id } => {
                let variable = game.script.variables.get(usize::from(id))?;
                let is_fixed =
                    matches!(variable.kind, VariableKind::Constant | VariableKind::Random);
                (!is_fixed).then(|| variable.value.into())
            }
            Self::Cell { table, row, column } => {
                let table = game.world.table(*Table::ALL.get(table)?);
                let cells = table.row(row.into())?;
                cells.get(usize::from(column)).copied().map(i32::from)
            }
            Self::Post { post } => game.world.crew.get(post).copied(),
            Self::Credits => Some(credits(&game.script)),
        }
    }

    /// Returns the numbers that fit there.
    pub fn range(self, game: &Game) -> RangeInclusive<i32> {
        match self {
            Self::Variable { id } => {
                let variable = game.script.variables.get(usize::from(id));
                match variable.map(|variable| variable.kind) {
                    Some(VariableKind::Flag) => 0..=1,
                    Some(VariableKind::Raw) => i16::MIN.into()..=i16::MAX.into(),
                    _ => 0..=i16::MAX.into(),
                }
            }
            Self::Cell { .. } => 0..=u16::MAX.into(),
            Self::Post { .. } => {
                let people = game.world.table(Table::Character).rows();
                0..=i32::try_from(people).unwrap_or(i32::MAX) - 1
            }
            Self::Credits => 0..=CREDIT_LIMIT,
        }
    }

    /// Puts a number there, which has to be in the range.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the range is that of the type"
    )]
    fn write(self, game: &mut Game, value: i32) {
        match self {
            Self::Variable { id } => {
                if let Some(variable) = game.script.variables.get_mut(usize::from(id)) {
                    variable.value = value as i16;
                }
            }
            Self::Cell { table, row, column } => {
                if let Some(table) = Table::ALL.get(table) {
                    let table = game.world.table_mut(*table);
                    table.set(row.into(), column.into(), value as u16);
                }
            }
            Self::Post { post } => {
                if let Some(holder) = game.world.crew.get_mut(post) {
                    *holder = value;
                }
            }
            Self::Credits => set_credits(&mut game.script, value),
        }
    }
}

/// A change to the game that was made by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edit {
    /// What was changed.
    pub target: Target,
    /// What it was before.
    pub was: i32,
    /// What it is now.
    pub value: i32,
}

impl Edit {
    /// Makes the change.
    pub fn apply(&self, game: &mut Game) {
        self.target.write(game, self.value);
    }
}

/// Works out the changes that put a number somewhere. Nobody can have two posts at once.
pub fn edits(game: &Game, target: Target, value: i32) -> Vec<Edit> {
    let range = target.range(game);
    let value = value.clamp(*range.start(), *range.end());
    let edit = |target: Target, value: i32| {
        let was = target.read(game).filter(|was| *was != value)?;
        Some(Edit { target, was, value })
    };

    let mut edits: Vec<_> = edit(target, value).into_iter().collect();
    if matches!(target, Target::Post { .. }) && value > 0 && !edits.is_empty() {
        let holders = game.world.crew.iter().enumerate();
        let others = holders.filter(|(_, person)| **person == value);
        edits.extend(others.filter_map(|(post, _)| edit(Target::Post { post }, 0)));
    }

    edits
}
