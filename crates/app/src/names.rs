use std::{error::Error, fs, path::Path};

use perihelion_script::Labels;
use serde_json::Value;

/// Column at which the name starts in the list of groups.
const NAME_COLUMN: usize = 33;

/// Replaces the developers' labels with the translations found in a directory.
pub fn translate(labels: &mut Labels, directory: &Path) -> Result<(), Box<dyn Error>> {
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
