use perihelion_script::{Phrasing, VariableKind};

use crate::{DecompError, Label, Sources, Variable, tokens};

/// The file with the variables.
const VARIABLES: &str = "variables.txt";
/// The files with labels, in the order of the script file.
const LABELS: [&str; 4] = ["cutscenes.txt", "characters.txt", "sounds.txt", "music.txt"];

const KINDS: [(&str, VariableKind); 5] = [
    ("number", VariableKind::Number),
    ("flag", VariableKind::Flag),
    ("raw", VariableKind::Raw),
    ("constant", VariableKind::Constant),
    ("random", VariableKind::Random),
];

/// Writes the file with the variables.
pub fn write_variables(variables: &[Variable], sources: &mut Sources) {
    let mut text =
        "// Number, kind, name, and value at the start of the game. The developers' name follows\n\
        // in quotes if it is another one.\n\n"
            .to_owned();
    for (id, variable) in variables.iter().enumerate() {
        let kind = KINDS.iter().find(|(_, kind)| *kind == variable.kind);
        let kind = kind.map_or("", |(word, _)| *word);
        let label = if variable.label == Variable::usual_label(&variable.name) {
            String::new()
        } else {
            format!(" \"{}\"", variable.label)
        };
        text.push_str(&format!(
            "{id:<4} {kind:<8} {} = {}{label}\n",
            variable.name, variable.value
        ));
    }
    sources.insert(VARIABLES.to_owned(), text);
}

/// Reads the file with the variables.
pub fn read_variables(sources: &Sources) -> Result<Vec<Variable>, DecompError> {
    read(sources, VARIABLES, |id, line| {
        let parts = tokens::quoted(line);
        let (line, label) = match parts.as_slice() {
            [line] => (*line, None),
            [line, label, ""] => (*line, Some((*label).to_owned())),
            _ => return None,
        };
        let words = tokens::tokens(line);
        let [number, kind, name, "=", value] = words.as_slice() else {
            return None;
        };
        if tokens::number(number)? != id {
            return None;
        }

        let kind = KINDS.iter().find(|(word, _)| word == kind)?.1;
        Some(Variable {
            name: (*name).to_owned(),
            label: label.unwrap_or_else(|| Variable::usual_label(name)),
            kind,
            value: tokens::number(value)?,
        })
    })
}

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
