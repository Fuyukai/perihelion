use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::{Command, Operand, Script, Table, VariableKind};

/// The developers' names for script variables, as shipped in the ROM.
#[derive(Debug, Clone, Default)]
pub struct VariableNames {
    names: HashMap<u16, String>,
}

impl VariableNames {
    /// Parses the C header that accompanies the script file.
    pub fn parse(header: &[u8]) -> Self {
        let names = String::from_utf8_lossy(header)
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                if words.next()? != "#define" {
                    return None;
                }

                let name = words.next()?.to_owned();
                Some((words.next()?.parse().ok()?, name))
            })
            .collect();

        Self { names }
    }

    /// Returns the name of a variable.
    pub fn get(&self, id: u16) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }

    /// Finds the variable with a given name.
    pub fn find(&self, name: &str) -> Option<u16> {
        self.names
            .iter()
            .find(|(_, candidate)| *candidate == name)
            .map(|(id, _)| *id)
    }
}

/// What the reader of the scripts knows about them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annotations {
    /// The variables that something is known about, by their numbers.
    pub variables: BTreeMap<u16, Annotation>,
    /// Comments on script groups, by the numbers of those, in the order of the source.
    pub comments: BTreeMap<u16, Vec<Comment>>,
    /// Labels of segments, by the numbers of their groups and their positions in those.
    pub labels: BTreeMap<u16, BTreeMap<u32, String>>,
}

/// A comment on a place in a script group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    /// Position in the group of the segment that it is about.
    pub segment: u32,
    /// Bytes of the segment's commands and text that come before it. It can be more than there are.
    pub position: u32,
    /// What it says.
    pub text: String,
}

/// What the reader of the scripts knows about a variable.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annotation {
    /// The reader's name for it, which can be that of the developers.
    pub name: String,
    /// What it is for.
    pub about: String,
    /// Names for its values.
    pub values: BTreeMap<u16, String>,
}

impl Annotations {
    /// Returns the reader's label for a segment, by its position in the group.
    pub fn label(&self, group: u16, segment: usize) -> Option<&str> {
        let labels = self.labels.get(&group)?;
        labels
            .get(&u32::try_from(segment).ok()?)
            .map(String::as_str)
    }

    /// Returns the reader's name for a value of a variable.
    pub fn value(&self, variable: u16, value: i32) -> Option<&str> {
        let values = &self.variables.get(&variable)?.values;
        values.get(&u16::try_from(value).ok()?).map(String::as_str)
    }
}

const NAME_TABLE: u32 = 0x0206_5744;
const NAME_COUNT: u32 = 157;

/// The names shown on nameplates in dialogue.
#[derive(Debug, Clone, Default)]
pub struct SpeakerNames {
    names: Vec<String>,
}

impl SpeakerNames {
    /// Reads the names from the game's program.
    ///
    /// `read` returns the program's bytes from an address onwards.
    pub fn read<'program>(read: impl Fn(u32) -> Option<&'program [u8]>) -> Option<Self> {
        let names = (0..NAME_COUNT)
            .map(|id| {
                let pointer = read(NAME_TABLE + id * 4)?.first_chunk()?;
                let name = read(u32::from_le_bytes(*pointer))?;
                Some(
                    name.iter()
                        .take_while(|code| **code != 0)
                        .map(|code| name_character(*code))
                        .collect(),
                )
            })
            .collect::<Option<_>>()?;

        Some(Self { names })
    }

    /// Returns the name of a person, from their row in the table of characters.
    pub fn of_character(&self, row: i32) -> Option<&str> {
        let name = self.names.get(usize::try_from(row).ok()?)?;
        (row > 0).then_some(name.as_str())
    }

    /// Returns the name on a nameplate.
    pub fn get(&self, nameplate: u16) -> Option<&str> {
        self.names
            .get(usize::from(original_nameplate(nameplate)))
            .map(String::as_str)
    }
}

/// Reads a name that is written with the game's own character numbers.
pub fn read_name(codes: &[u8]) -> String {
    let name: String = codes.iter().map(|code| name_character(*code)).collect();
    name.trim_end().to_owned()
}

/// The developers' names for the columns of the tables.
///
/// Scripts keep the number of each column in a constant variable, whose name says what it holds.
#[derive(Debug, Clone, Default)]
pub struct ColumnNames {
    names: HashMap<Table, BTreeMap<i32, (u16, String)>>,
}

impl ColumnNames {
    /// Finds which constant variables stand for columns of which table.
    ///
    /// Constants that no command uses belong with those whose name starts in the same way.
    pub fn new(script: &Script, variables: &VariableNames) -> Self {
        /// Columns that only the program uses.
        const PROGRAM: (&str, Table) = ("IMS", Table::Model);

        let constant = |id: u16| {
            let variable = script.variables().get(usize::from(id))?;
            let name = variables.get(id)?;
            let column = i32::from(variable.value);
            (variable.kind == VariableKind::Constant).then_some((id, column, name))
        };

        let (columns, table) = PROGRAM;
        let mut uses: HashMap<&str, HashMap<Table, usize>> =
            HashMap::from([(columns, HashMap::from([(table, 1)]))]);
        let commands = script
            .segments()
            .iter()
            .flat_map(|segment| &segment.commands);
        for command in commands {
            let (Command::ReadTable { table, column, .. }
            | Command::WriteTable { table, column, .. }) = command
            else {
                continue;
            };
            let Operand::Variable(id) = column else {
                continue;
            };
            if let Some((_, _, name)) = constant(*id) {
                *uses
                    .entry(family(name))
                    .or_default()
                    .entry(*table)
                    .or_default() += 1;
            }
        }

        let mut names: HashMap<Table, BTreeMap<i32, (u16, String)>> = HashMap::new();
        let count = u16::try_from(script.variables().len()).unwrap_or(u16::MAX);
        for (id, column, name) in (0..count).filter_map(constant) {
            let tables = uses.get(family(name));
            let table = tables.and_then(|tables| tables.iter().max_by_key(|(_, count)| *count));
            if let Some((table, _)) = table {
                let columns = names.entry(*table).or_default();
                columns
                    .entry(column)
                    .or_insert_with(|| (id, name.to_owned()));
            }
        }

        Self { names }
    }

    /// Returns the name of a column, if it has one.
    pub fn get(&self, table: Table, column: i32) -> Option<&str> {
        let (_, name) = self.names.get(&table)?.get(&column)?;
        Some(name)
    }

    /// Returns the constant variable that stands for a column, if there is one.
    pub fn variable(&self, table: Table, column: i32) -> Option<u16> {
        let (id, _) = self.names.get(&table)?.get(&column)?;
        Some(*id)
    }
}

/// Returns the start of a variable's name, which its relatives share.
fn family(name: &str) -> &str {
    name.split_once('_').map_or(name, |(family, _)| family)
}

/// Tells which table a variable or column with a certain name holds a row of.
pub fn table_behind(name: &str) -> Option<Table> {
    /// Parts of the ship whose columns hold an amount, and not a module.
    const AMOUNTS: [&str; 3] = ["_HANGAR", "_CARGO", "_CREW"];
    const PARTS: [(&str, Table); 12] = [
        ("_NAME_SHI", Table::Ship),
        ("_NAME_WEP", Table::Weapon),
        ("_NAME_CV", Table::Cv),
        ("_NAME_CHA", Table::Character),
        ("_NAME_MD", Table::Module),
        ("_CSET_", Table::Character),
        ("_MSET_", Table::Module),
        ("PS_SMAP_N", Table::MapS),
        ("PS_SMAP_L", Table::MapS),
        ("PS_SMAP_D_LAST", Table::MapS),
        ("MS_LINK", Table::MapS),
        ("ML_LIST", Table::MapS),
    ];

    if name.contains("_MSET_") && AMOUNTS.iter().any(|amount| name.ends_with(amount)) {
        return None;
    }

    PARTS
        .iter()
        .find(|(part, _)| name.contains(part))
        .map(|(_, table)| *table)
}

/// Finds the first nameplate with the same picture.
///
/// Characters with several outfits have a nameplate for each, but the name
/// table only holds their first one.
const fn original_nameplate(nameplate: u16) -> u16 {
    match nameplate {
        153..=156 => 1,
        148 | 160 => 2,
        166 => 3,
        159 => 5,
        150 => 12,
        161 => 13,
        163 => 15,
        157 | 158 => 25,
        131 => 29,
        151 | 152 => 31,
        164 | 165 | 167 => 34,
        149 => 46,
        162 => 51,
        168 => 89,
        _ => nameplate,
    }
}

const fn name_character(code: u8) -> char {
    match code {
        0..=9 => (b'0' + code) as char,
        10..=35 => (b'A' + code - 10) as char,
        36..=61 => (b'a' + code - 36) as char,
        0x40 => '-',
        0x41 => '.',
        0x42 => '=',
        0x79 => ' ',
        _ => char::REPLACEMENT_CHARACTER,
    }
}
