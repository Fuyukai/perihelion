use std::sync::Arc;

use perihelion_rom::{Rom, RomError};
use perihelion_script::{Script, ScriptError, SpeakerNames, VariableNames};
use thiserror::Error;

use crate::{DataTable, EffectTable, dialogue::Font};

/// Files that hold the initial tables, in the order the scripts number them.
const TABLE_FILES: [&str; 17] = [
    "party_tbl",
    "ship_tbl",
    "cv_tbl",
    "wep_tbl",
    "chr_tbl",
    "mod_tbl",
    "model_tbl",
    "modelwep_tbl",
    "bat_event_tbl",
    "map_s_tbl",
    "map_l_tbl",
    "skill_tbl",
    "encount_tbl",
    "exp_tbl",
    "rank_tbl",
    "map_s_eff_tbl",
    "ss_tbl",
];

/// An error raised while loading the game's data.
#[derive(Debug, Error)]
pub enum LoadError {
    /// A file could not be found.
    #[error(transparent)]
    Rom(#[from] RomError),
    /// The script file could not be read.
    #[error(transparent)]
    Script(#[from] ScriptError),
    /// A table is shorter than its header says.
    #[error("the table {0} is truncated")]
    Table(&'static str),
    /// The program does not contain the names of the speakers.
    #[error("the ROM has no table of speaker names")]
    Speakers,
    /// The program does not contain the dialogue font's measurements.
    #[error("the ROM has no dialogue font")]
    Font,
    /// A file that describes effects is truncated.
    #[error("the description of the effects is truncated")]
    Effects,
}

/// Everything about the game that does not change while it runs.
#[derive(Debug)]
pub struct GameData {
    /// The game's script.
    pub script: Script,
    /// Names of the script variables.
    pub variables: VariableNames,
    /// Names on nameplates.
    pub speakers: SpeakerNames,
    /// Measurements of the dialogue characters.
    pub font: Font,
    /// The effects that cutscenes can start.
    pub effects: EffectTable,
    /// The effects that show movement during a voyage.
    pub(crate) travel_effects: EffectTable,
    /// The people who fight in a melee.
    pub(crate) melee_effects: EffectTable,
    pub(crate) tables: Vec<Arc<DataTable>>,
    rom: Arc<Rom>,
}

impl GameData {
    /// Where the script file is in the ROM.
    pub const SCRIPT: &str = "/data/Event/SpaceShip.scx";

    /// Loads the game's data from a ROM.
    pub fn load(rom: Arc<Rom>) -> Result<Self, LoadError> {
        let script = rom.file(Self::SCRIPT)?.to_vec();
        Self::with_script(rom, script)
    }

    /// Loads the game's data from a ROM, with another script file.
    pub fn with_script(rom: Arc<Rom>, script: Vec<u8>) -> Result<Self, LoadError> {
        let script = Script::parse(script)?;
        let variables = VariableNames::parse(rom.file("/data/Event/SpaceShip.h")?);
        let speakers =
            SpeakerNames::read(|address| rom.program(address)).ok_or(LoadError::Speakers)?;
        let font = Font::read(|address| rom.program(address)).ok_or(LoadError::Font)?;
        let effects = EffectTable::load(&rom, "EFF001", 5)?.ok_or(LoadError::Effects)?;
        let travel_effects = EffectTable::load(&rom, "EFF000", 0)?.ok_or(LoadError::Effects)?;
        let melee_effects = EffectTable::load(&rom, "EFF002", 10)?.ok_or(LoadError::Effects)?;
        let tables = TABLE_FILES
            .iter()
            .map(|name| {
                let file = rom.file(&table_path(name))?;
                let table = DataTable::parse(file).ok_or(LoadError::Table(name))?;
                Ok(Arc::new(table))
            })
            .collect::<Result<_, LoadError>>()?;

        Ok(Self {
            script,
            variables,
            speakers,
            font,
            effects,
            travel_effects,
            melee_effects,
            tables,
            rom,
        })
    }

    /// Returns a number that differs between ROMs whose scripts or tables do.
    ///
    /// Fixes in the scripts do not count, since they keep the numbers of the segments.
    pub fn fingerprint(&self) -> u64 {
        /// The constants of the hash function FNV-1a.
        const START: u64 = 0xcbf2_9ce4_8422_2325;
        const FACTOR: u64 = 0x100_0000_01b3;

        let tables = TABLE_FILES.iter().map(|name| table_path(name));
        std::iter::once(Self::SCRIPT.to_owned())
            .chain(tables)
            .filter_map(|path| self.rom.file(&path).ok())
            .flatten()
            .fold(START, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(FACTOR)
            })
    }

    /// Returns the contents of a file in the ROM.
    pub fn file(&self, path: &str) -> Result<&[u8], RomError> {
        self.rom.file(path)
    }

    /// Iterates over the names of the files in a directory, without their ending, in order.
    pub fn names(&self, directory: &str, ending: &str) -> impl Iterator<Item = String> {
        self.rom.paths().filter_map(move |path| {
            let name = path.strip_prefix(directory)?.strip_prefix('/')?;
            Some(name.strip_suffix(ending)?.to_uppercase())
        })
    }

    /// Loads a numbered set of enemy ships.
    pub(crate) fn enemies(&self, id: i32) -> Option<DataTable> {
        let path = format!("/data/enemytbl/enemy_{id:03}.bin");
        DataTable::parse(self.rom.file(&path).ok()?)
    }

    /// Loads the record of a new ship of a given type.
    pub(crate) fn ship(&self, id: i32) -> Option<&[u8]> {
        self.rom
            .file(&format!("/data/defship/SHIP{id:03}.sdp"))
            .ok()
    }
}

fn table_path(name: &str) -> String {
    format!("/data/tbl/{name}.bin")
}
