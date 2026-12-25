use perihelion_script::{Phrasing, Table};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Column at which the name starts in the list of groups.
const NAME_COLUMN: usize = 33;

/// The tables with named rows, and what the list of names calls them.
const NAMED: [(&str, Table); 5] = [
    ("ship", Table::Ship),
    ("cv", Table::Cv),
    ("weapon", Table::Weapon),
    ("module", Table::Module),
    ("map_s", Table::MapS),
];

/// Files with better names than those in the ROM.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Names {
    /// Lines with the numbers and names of script groups.
    pub groups: String,
    /// Names of cutscenes, in JSON.
    pub cutscenes: String,
    /// Names of ships, weapons, and the like, in JSON.
    pub records: String,
}

impl Names {
    /// Replaces the developers' labels, and adds the names that the ROM only has as pictures.
    pub fn apply(&self, phrasing: &mut Phrasing) -> serde_json::Result<()> {
        let labels = &mut phrasing.labels;
        for (id, name) in self.groups.lines().filter_map(parse_group) {
            labels.rename_group(id, name.to_owned());
        }

        let cutscenes: Value = serde_json::from_str(&self.cutscenes)?;
        let names = cutscenes["overrides"].as_object().into_iter().flatten();
        for (id, name) in names {
            if let (Ok(id), Some(name)) = (id.parse(), name.as_str()) {
                labels.rename_cutscene(id, name.to_owned());
            }
        }

        let rows: Value = serde_json::from_str(&self.records)?;
        for (key, table) in NAMED {
            let names = rows[key].as_array().into_iter().flatten();
            let names = names.map(|name| name.as_str().unwrap_or_default().to_owned());
            phrasing.rows.insert(table, names.collect());
        }

        Ok(())
    }
}

fn parse_group(line: &str) -> Option<(u16, &str)> {
    let id = line.split_whitespace().next()?.strip_prefix("0x")?;
    let name = line.get(NAME_COLUMN..)?.trim();

    if name.is_empty() {
        return None;
    }

    Some((u16::from_str_radix(id, 16).ok()?, name))
}
