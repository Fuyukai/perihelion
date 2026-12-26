use perihelion_script::Phrasing;

use crate::{DecompError, Label, Sources, tokens};

/// The files with labels, in the order of the script file.
const LABELS: [&str; 4] = ["cutscenes.txt", "characters.txt", "sounds.txt", "music.txt"];

/// Writes the files with the labels, and adds the names that we have for them.
pub fn write_labels(labels: &[Vec<Label>; 4], phrasing: &Phrasing, sources: &mut Sources) {
    let names = &phrasing.translations;
    for (part, (path, labels)) in LABELS.iter().zip(labels).enumerate() {
        let mut text =
            "// Number, the developers' name, and the numbers that belong to it.\n\n".to_owned();
        for (label, id) in labels.iter().zip(0..) {
            let name = match part {
                0 => names.cutscene(id).map(str::to_owned),
                1 => Some(phrasing.speaker(id)),
                2 => names.sound(id).map(str::to_owned),
                _ => names.music(id).map(str::to_owned),
            };
            let note = name.map(|name| format!(" // {name}")).unwrap_or_default();
            text.push_str(&format!(
                "{id:<3} \"{}\" \"{}\"{note}\n",
                label.name, label.value
            ));
        }
        sources.insert((*path).to_owned(), text);
    }
}

/// Reads the files with the labels.
pub fn read_labels(sources: &Sources) -> Result<[Vec<Label>; 4], DecompError> {
    let mut labels = [const { Vec::new() }; 4];
    for (labels, path) in labels.iter_mut().zip(LABELS) {
        *labels = read(sources, path, |id, line| {
            let parts = tokens::quoted(line);
            let [number, name, "", value, ""] = parts.as_slice() else {
                return None;
            };
            (tokens::number(number)? == id).then(|| Label {
                name: (*name).to_owned(),
                value: (*value).to_owned(),
            })
        })?;
    }
    Ok(labels)
}

/// Reads a file that has one numbered entry on each line.
fn read<Entry>(
    sources: &Sources,
    path: &str,
    parse: impl Fn(u16, &str) -> Option<Entry>,
) -> Result<Vec<Entry>, DecompError> {
    let text = sources.get(path);
    let text = text.ok_or_else(|| DecompError::Incomplete(format!("{path} is missing")))?;
    let lines = text.lines().map(tokens::without_comment).zip(1..);

    lines
        .filter(|(line, _)| !line.is_empty())
        .zip(0..)
        .map(|((line, number), id)| {
            parse(id, line).ok_or_else(|| DecompError::Source {
                path: path.to_owned(),
                line: number,
                message: format!("this is not entry {id}"),
            })
        })
        .collect()
}
