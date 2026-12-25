use std::{error::Error, fs, path::Path};

use perihelion_script::{Phrasing, Table};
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

/// Replaces the developers' labels with the translations found in a directory, and adds the names
/// of ships, weapons, and the like.
pub fn translate(phrasing: &mut Phrasing, directory: &Path) -> Result<(), Box<dyn Error>> {
    let labels = &mut phrasing.labels;
    let groups = fs::read_to_string(directory.join("script-group-names-en.txt"))?;
    for (id, name) in groups.lines().filter_map(parse_group) {
        labels.rename_group(id, name.to_owned());
    }

    let cutscenes = fs::read(directory.join("scene_names.json"))?;
    let cutscenes: Value = serde_json::from_slice(&cutscenes)?;
    let names = cutscenes["overrides"].as_object().into_iter().flatten();
    for (id, name) in names {
        if let (Ok(id), Some(name)) = (id.parse(), name.as_str()) {
            labels.rename_cutscene(id, name.to_owned());
        }
    }

    let rows = fs::read(directory.join("record-names-en.json"))?;
    let rows: Value = serde_json::from_slice(&rows)?;
    for (key, table) in NAMED {
        let names = rows[key].as_array().into_iter().flatten();
        let names = names.map(|name| name.as_str().unwrap_or_default().to_owned());
        phrasing.rows.insert(table, names.collect());
    }

    Ok(())
}

fn parse_group(line: &str) -> Option<(u16, &str)> {
    let id = line.split_whitespace().next()?.strip_prefix("0x")?;
    let name = line.get(NAME_COLUMN..)?.trim();

    if name.is_empty() {
        return None;
    }

    Some((u16::from_str_radix(id, 16).ok()?, name))
}
