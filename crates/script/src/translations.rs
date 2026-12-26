use std::collections::HashMap;

use crate::Table;

type Names = HashMap<i32, String>;

/// English names for what scripts refer to by a number.
///
/// They are kept in the directory `names` of this crate, in one file for each kind of thing.
#[derive(Debug, Clone)]
pub struct Translations {
    groups: Names,
    cutscenes: Names,
    sounds: Names,
    music: Names,
    commanders: Names,
    rows: HashMap<Table, Names>,
}

impl Translations {
    /// Reads the names that come with the program.
    pub fn read() -> serde_json::Result<Self> {
        let rows = [
            (Table::Ship, include_str!("../names/ships.json")),
            (Table::Cv, include_str!("../names/fighters.json")),
            (Table::Weapon, include_str!("../names/weapons.json")),
            (Table::Module, include_str!("../names/modules.json")),
            (Table::MapS, include_str!("../names/places.json")),
        ];

        Ok(Self {
            groups: serde_json::from_str(include_str!("../names/groups.json"))?,
            cutscenes: serde_json::from_str(include_str!("../names/cutscenes.json"))?,
            sounds: serde_json::from_str(include_str!("../names/sounds.json"))?,
            music: serde_json::from_str(include_str!("../names/music.json"))?,
            commanders: serde_json::from_str(include_str!("../names/commanders.json"))?,
            rows: rows
                .into_iter()
                .map(|(table, names)| Ok((table, serde_json::from_str(names)?)))
                .collect::<serde_json::Result<_>>()?,
        })
    }

    /// Returns the name of a script group.
    pub fn group(&self, id: u16) -> Option<&str> {
        find(&self.groups, id.into())
    }

    /// Returns the name of a cutscene.
    pub fn cutscene(&self, id: i32) -> Option<&str> {
        find(&self.cutscenes, id)
    }

    /// Returns the name of a sound effect played by dialogue.
    pub fn sound(&self, id: i32) -> Option<&str> {
        find(&self.sounds, id)
    }

    /// Returns the name of a piece of music.
    pub fn music(&self, id: i32) -> Option<&str> {
        find(&self.music, id)
    }

    /// Returns the name of the commander of an enemy fleet.
    pub fn commander(&self, id: i32) -> Option<&str> {
        find(&self.commanders, id)
    }

    /// Returns the name of what a row of a table describes, such as a ship.
    pub fn row(&self, table: Table, row: i32) -> Option<&str> {
        find(self.rows.get(&table)?, row)
    }
}

fn find(names: &Names, id: i32) -> Option<&str> {
    names.get(&id).map(String::as_str)
}
