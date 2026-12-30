use serde::{Deserialize, Serialize};

/// Longest command argument the game accepts, in bytes.
const MAX_ARGUMENT: usize = 7;

/// A value used by a command: a script variable, or a literal number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Operand {
    /// The current value of a script variable.
    Variable(u16),
    /// A fixed value.
    Literal(i32),
}

impl From<i32> for Operand {
    fn from(encoded: i32) -> Self {
        match u16::try_from(encoded) {
            Ok(id) => Self::Variable(id),
            Err(_) => Self::Literal(encoded.wrapping_add(1).wrapping_neg()),
        }
    }
}

impl Operand {
    /// Returns the number that stands for the operand in commands and conditions.
    pub const fn encoded(self) -> i32 {
        match self {
            Self::Variable(id) => id as i32,
            Self::Literal(value) => value.wrapping_neg().wrapping_sub(1),
        }
    }
}

/// An arithmetic operator in an assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BinaryOp {
    /// Addition.
    Add,
    /// Subtraction.
    Subtract,
    /// Multiplication.
    Multiply,
    /// Division, treating a zero divisor as one.
    Divide,
    /// Remainder, treating a zero divisor as one.
    Remainder,
    /// The right-hand percentage of the left-hand value.
    Percent,
}

impl BinaryOp {
    const fn from_symbol(symbol: u8) -> Option<Self> {
        match symbol {
            b'+' => Some(Self::Add),
            b'-' => Some(Self::Subtract),
            b'*' => Some(Self::Multiply),
            b'/' => Some(Self::Divide),
            b'%' => Some(Self::Remainder),
            b'@' => Some(Self::Percent),
            _ => None,
        }
    }
}

/// One of the game's numeric data tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are those used by the game")]
pub enum Table {
    Party,
    Ship,
    Cv,
    Weapon,
    Character,
    Module,
    Model,
    ModelWeapon,
    BattleEvent,
    MapS,
    MapL,
    Skill,
    Encounter,
    Exp,
    Rank,
    MapSEffect,
    Ss,
}

impl Table {
    /// Every table, in the order of their numbers.
    pub const ALL: [Self; 17] = [
        Self::Party,
        Self::Ship,
        Self::Cv,
        Self::Weapon,
        Self::Character,
        Self::Module,
        Self::Model,
        Self::ModelWeapon,
        Self::BattleEvent,
        Self::MapS,
        Self::MapL,
        Self::Skill,
        Self::Encounter,
        Self::Exp,
        Self::Rank,
        Self::MapSEffect,
        Self::Ss,
    ];

    /// Finds the table used by an event command, and whether it is written.
    pub const fn from_event(event: i32) -> Option<(Self, bool)> {
        let table = match event {
            11 | 12 => Self::BattleEvent,
            13 | 14 => Self::ModelWeapon,
            15 | 16 => Self::Model,
            17 | 18 => Self::Ship,
            19 | 20 => Self::Character,
            21 | 22 => Self::Weapon,
            23 | 24 => Self::Module,
            25 | 26 => Self::Cv,
            27 | 28 => Self::Party,
            40 | 41 => Self::MapS,
            42 | 43 => Self::MapL,
            44 | 45 => Self::Skill,
            47 | 48 => Self::Encounter,
            49 | 50 => Self::Exp,
            53 | 54 => Self::Rank,
            56 | 57 => Self::Ss,
            _ => return None,
        };

        let write = matches!(
            event,
            12 | 14 | 16 | 18 | 20 | 22 | 24 | 26 | 28 | 41 | 43 | 45 | 48 | 50 | 54 | 57
        );
        Some((table, write))
    }
}

/// A value owned by native code that scripts can reach by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NativeField {
    /// The person at a post on the flagship, as a row of the table of characters.
    Post(i32),
    /// The ship type stored in a player ship record.
    ShipType(i32),
    /// The number of a ship in the fleet. The flagship has 1, and ships outside of the fleet 0.
    ShipOrder(i32),
    /// The place of a ship in the formation, row by row, each from the back to the front.
    ShipPlace(i32),
}

/// A script command that runs outside of displayed text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Command {
    /// Copies a value into a variable.
    Assign {
        /** Destination. */
        target: Operand,
        /** Source. */
        value: Operand,
    },
    /// Stores the result of an arithmetic operation in a variable.
    Compute {
        /** Destination. */
        target: Operand,
        /** Left side. */
        left: Operand,
        /** Operator. */
        op: BinaryOp,
        /** Right side. */
        right: Operand,
    },
    /// Plays a numbered piece of music.
    PlayMusic(i32),
    /// Plays the music numbered by a value, unless it is zero.
    PlayMusicFrom(Operand),
    /// Stops the music over a number of frames.
    StopMusic {
        /** Fade length. */
        fade: i32,
    },
    /// Plays a numbered recording.
    PlayRecording(i32),
    /// Stops the recording.
    StopRecording,
    /// Sets one of the two parameters handed to the next scene.
    SetParameter {
        /** Parameter number. */
        index: usize,
        /** Source. */
        value: Operand,
    },
    /// Reads a table cell into a variable.
    ReadTable {
        /** Destination. */
        target: Operand,
        /** Table. */
        table: Table,
        /** Row. */
        row: Operand,
        /** Column. */
        column: Operand,
    },
    /// Writes a value to a table cell.
    WriteTable {
        /** Source. */
        value: Operand,
        /** Table. */
        table: Table,
        /** Row. */
        row: Operand,
        /** Column. */
        column: Operand,
    },
    /// Copies one row of the party table over another.
    CopyPartyRow {
        /** Row to copy. */
        from: Operand,
        /** Row to replace. */
        to: Operand,
    },
    /// Queues an effect for the battle scene.
    QueueBattleEffect([Operand; 4]),
    /// Loads an enemy table and prepares the enemy side of the party table.
    PrepareEnemies(Operand),
    /// Loads an area file, if the selector is zero.
    LoadArea {
        /** Selector. */
        selector: Operand,
        /** Area number. */
        area: Operand,
    },
    /// Reads a native value chosen by a selector into a variable.
    ReadNative {
        /** Selector. */
        selector: Operand,
        /** Destination. */
        target: Operand,
        /** Index. */
        index: Operand,
    },
    /// Writes to native values chosen by a selector.
    WriteNative {
        /** Selector. */
        selector: Operand,
        /** First argument. */
        first: Operand,
        /** Second argument. */
        second: Operand,
        /** Extra argument used by selector two. */
        record: Option<Operand>,
    },
    /// Recomputes the unlock flags of one category.
    UpdateUnlocks([Operand; 4]),
    /// A command that the game skips anywhere, with the values that it carries.
    NoOperation([Operand; 4]),
    /// A command that has no effect outside of displayed text.
    Ignored(String),
}

impl Command {
    /// Finds the commands in a segment, exactly as the game's scanner does.
    ///
    /// The scanner reads bytes and does not know about two-byte glyphs. A glyph
    /// that contains a bracket can therefore hide the command that follows it.
    pub fn scan(source: &[u8]) -> Vec<Self> {
        let mut commands = Vec::new();
        let mut rest = source;

        while let Some(start) = rest.iter().position(|byte| *byte == b'[') {
            let bracketed = &rest[start..];
            let Some(end) = bracketed.iter().position(|byte| *byte == b']') else {
                break;
            };

            let body = &bracketed[..=end];
            if body.windows(2).any(|pair| pair == b"[\\") {
                commands.extend(Self::parse(body));
            }

            rest = &bracketed[end + 1..];
        }

        commands
    }

    /// Returns the variable that the command assigns to.
    pub const fn target(&self) -> Option<Operand> {
        match self {
            Self::Assign { target, .. }
            | Self::Compute { target, .. }
            | Self::ReadTable { target, .. }
            | Self::ReadNative { target, .. } => Some(*target),
            Self::UpdateUnlocks([_, target, ..]) => Some(*target),
            _ => None,
        }
    }

    /// Tells whether the command changes the state of the game, and not only what is heard.
    pub const fn has_effect(&self) -> bool {
        !matches!(
            self,
            Self::PlayMusic(_)
                | Self::PlayMusicFrom(_)
                | Self::StopMusic { .. }
                | Self::PlayRecording(_)
                | Self::StopRecording
                | Self::Ignored(_)
                | Self::NoOperation(_)
        )
    }

    /// Returns the values that the command uses.
    pub fn sources(&self) -> Vec<Operand> {
        match *self {
            Self::Assign { value, .. }
            | Self::PlayMusicFrom(value)
            | Self::SetParameter { value, .. }
            | Self::PrepareEnemies(value) => vec![value],
            Self::Compute { left, right, .. } => vec![left, right],
            Self::ReadTable { row, column, .. } => vec![row, column],
            Self::WriteTable {
                value, row, column, ..
            } => vec![value, row, column],
            Self::CopyPartyRow { from, to } => vec![from, to],
            Self::QueueBattleEffect(values) => values.to_vec(),
            Self::LoadArea { selector, area } => vec![selector, area],
            Self::ReadNative {
                selector, index, ..
            } => vec![selector, index],
            Self::WriteNative {
                selector,
                first,
                second,
                record,
            } => [selector, first, second]
                .into_iter()
                .chain(record)
                .collect(),
            Self::UpdateUnlocks([category, _, value, unused]) => vec![category, value, unused],
            Self::PlayMusic(_)
            | Self::StopMusic { .. }
            | Self::PlayRecording(_)
            | Self::StopRecording
            | Self::NoOperation(_)
            | Self::Ignored(_) => Vec::new(),
        }
    }

    /// Parses one bracketed command.
    pub(crate) fn parse(body: &[u8]) -> Option<Self> {
        let kind = *body.get(2)?;
        let mut arguments = Arguments::new(body);

        let command = match kind {
            b'w' => return Self::parse_assignment(&mut arguments),
            b'm' => match arguments.number()? {
                0 | 1 => Self::PlayMusic(arguments.number()?),
                2 => Self::StopMusic { fade: 0 },
                3 => Self::StopMusic { fade: 20 },
                _ => return None,
            },
            b'v' => match arguments.number()? {
                0 => Self::PlayRecording(arguments.number()?),
                1 | 2 => Self::StopRecording,
                _ => return None,
            },
            b'e' => return Self::parse_event(body, &mut arguments),
            _ => Self::Ignored(String::from_utf8_lossy(body).into_owned()),
        };

        Some(command)
    }

    fn parse_assignment(arguments: &mut Arguments<'_>) -> Option<Self> {
        let target = arguments.operand()?;
        if arguments.next()?.first() != Some(&b'=') {
            return None;
        }

        let left = arguments.operand()?;
        let Some(symbol) = arguments.next() else {
            return Some(Self::Assign {
                target,
                value: left,
            });
        };

        let right = arguments.operand()?;
        let op = BinaryOp::from_symbol(*symbol.first()?)?;
        Some(Self::Compute {
            target,
            left,
            op,
            right,
        })
    }

    fn parse_event(body: &[u8], arguments: &mut Arguments<'_>) -> Option<Self> {
        let event = arguments.number()?;
        let first = arguments.operand()?;

        if let Some((table, write)) = Table::from_event(event) {
            let (row, column) = (arguments.operand()?, arguments.operand()?);
            return Some(if write {
                Self::WriteTable {
                    value: first,
                    table,
                    row,
                    column,
                }
            } else {
                Self::ReadTable {
                    target: first,
                    table,
                    row,
                    column,
                }
            });
        }

        let command = match event {
            2 | 3 => Self::SetParameter {
                index: usize::from(event == 3),
                value: first,
            },
            29 => Self::CopyPartyRow {
                from: first,
                to: arguments.operand()?,
            },
            37 => Self::NoOperation([
                first,
                arguments.operand()?,
                arguments.operand()?,
                arguments.operand()?,
            ]),
            38 => Self::QueueBattleEffect([
                first,
                arguments.operand()?,
                arguments.operand()?,
                arguments.operand()?,
            ]),
            39 => Self::PrepareEnemies(first),
            46 => Self::LoadArea {
                selector: first,
                area: arguments.operand()?,
            },
            51 => Self::ReadNative {
                selector: first,
                target: arguments.operand()?,
                index: arguments.operand()?,
            },
            52 => Self::WriteNative {
                selector: first,
                first: arguments.operand()?,
                second: arguments.operand()?,
                record: arguments.operand(),
            },
            55 => Self::UpdateUnlocks([
                first,
                arguments.operand()?,
                arguments.operand()?,
                arguments.operand()?,
            ]),
            62 => Self::PlayMusicFrom(first),
            _ => Self::Ignored(String::from_utf8_lossy(body).into_owned()),
        };

        Some(command)
    }
}

/// Reads the arguments of a bracketed command in order.
pub(crate) struct Arguments<'source> {
    /// Starts at the delimiter before the next argument, or at the command name.
    rest: &'source [u8],
}

impl<'source> Arguments<'source> {
    pub(crate) fn new(body: &'source [u8]) -> Self {
        Self {
            rest: body.get(2..).unwrap_or_default(),
        }
    }

    fn next(&mut self) -> Option<&'source [u8]> {
        let start = self
            .rest
            .iter()
            .take(MAX_ARGUMENT + 1)
            .position(|byte| *byte == b',')?
            + 1;
        let tail = &self.rest[start..];
        let window = &tail[..tail.len().min(MAX_ARGUMENT + 1)];
        let end = window
            .iter()
            .position(|byte| *byte == b',')
            .or_else(|| window.iter().position(|byte| *byte == b']'))?;

        self.rest = &tail[end..];
        Some(&tail[..end])
    }

    pub(crate) fn number(&mut self) -> Option<i32> {
        self.next().map(parse_number)
    }

    pub(crate) fn operand(&mut self) -> Option<Operand> {
        self.number().map(Operand::from)
    }
}

fn parse_number(source: &[u8]) -> i32 {
    let source = source.trim_ascii_start();
    let (negative, digits) = match source {
        [b'-', digits @ ..] => (true, digits),
        [b'+', digits @ ..] => (false, digits),
        digits => (false, digits),
    };

    let magnitude = digits
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .fold(0_i32, |total, byte| total * 10 + i32::from(byte - b'0'));

    if negative { -magnitude } else { magnitude }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_operands_are_literals() {
        assert_eq!(
            Command::scan(b"[\\w,617,=,-81][\\w,196,=,196,+,-2]"),
            [
                Command::Assign {
                    target: Operand::Variable(617),
                    value: Operand::Literal(80)
                },
                Command::Compute {
                    target: Operand::Variable(196),
                    left: Operand::Variable(196),
                    op: BinaryOp::Add,
                    right: Operand::Literal(1),
                },
            ]
        );
    }

    #[test]
    fn glyph_containing_bracket_hides_command() {
        let commands = Command::scan(b"\x80[\x80o[\\w,1,=,-1][\\w,2,=,-1]");
        let assigned: Vec<_> = commands
            .iter()
            .filter_map(|command| match command {
                Command::Assign { target, .. } => Some(*target),
                _ => None,
            })
            .collect();

        assert_eq!(assigned, [Operand::Variable(2)]);
    }
}
