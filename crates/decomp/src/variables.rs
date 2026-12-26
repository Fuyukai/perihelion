use std::collections::{BTreeMap, HashMap};

use perihelion_script::{Annotation, Annotations, FALSE, TRUE, VariableKind};

use crate::{
    DecompError, Sources, Variable,
    file::{narrow, widen},
    jumps::all_labels,
    tokens::{comment, number, quoted, tokens, without_comment},
};

/// The file with the variables.
pub const VARIABLES: &str = "variables.txt";

/// The line below a variable that is only true or false. It names the values 0 and 1.
pub const BOOLEAN: &str = "boolean";

const HEADER: &str = "\
// Number, kind, name, and value at the start of the game. The developers' name comes after \"was\" if
// it is another one. Comments right above a variable say what it is for, and the lines below it name
// its values:
//
//   // How far the job is.
//   9999 number   JOB = 0 was SF_JOB
//        1 = Accepted
//
// The line \"boolean\" says that 0 and 1 are false and true.

";

const KINDS: [(&str, VariableKind); 5] = [
    ("number", VariableKind::Number),
    ("flag", VariableKind::Flag),
    ("raw", VariableKind::Raw),
    ("constant", VariableKind::Constant),
    ("random", VariableKind::Random),
];

/// A variable with everything that the source says about it.
#[derive(Debug, Clone)]
pub struct Definition {
    /// The name that the source uses for it.
    pub name: String,
    /// What it is for.
    pub about: String,
    /// Names for its values.
    pub values: BTreeMap<u16, String>,
    pub variable: Variable,
}

impl Definition {
    /// Describes a variable that nothing is known about.
    pub fn new(variable: Variable) -> Self {
        Self {
            name: narrow(&variable.label),
            about: String::new(),
            values: BTreeMap::new(),
            variable,
        }
    }

    /// Returns the developers' name for it.
    pub fn original(&self) -> String {
        narrow(&self.variable.label)
    }
}

/// Writes the file with the variables.
pub fn write_variables(definitions: &[Definition], sources: &mut Sources) {
    let mut text = HEADER.to_owned();
    for (id, definition) in definitions.iter().enumerate() {
        let variable = &definition.variable;
        let kind = KINDS.iter().find(|(_, kind)| *kind == variable.kind);
        let kind = kind.map_or("", |(word, _)| *word);
        // One label mixes both kinds of letters.
        let label = if widen(&definition.name) == variable.label {
            String::new()
        } else {
            format!(" was \"{}\"", variable.label)
        };
        text.push_str(&format!(
            "{id:<4} {kind:<8} {} = {}{label}\n",
            definition.name, variable.value
        ));
    }
    sources.insert(VARIABLES.to_owned(), text);
}

/// Reads the file with the variables.
pub fn read_variables(sources: &Sources) -> Result<Vec<Definition>, DecompError> {
    let text = sources.get(VARIABLES);
    let text = text.ok_or_else(|| DecompError::Incomplete(format!("{VARIABLES} is missing")))?;
    let mistake = |line: usize, message: String| DecompError::Source {
        path: VARIABLES.to_owned(),
        line,
        message,
    };

    let mut definitions: Vec<Definition> = Vec::new();
    let mut lines = Vec::new();
    let mut about: Vec<&str> = Vec::new();
    for (line, number) in text.lines().zip(1..) {
        let content = without_comment(line);
        let remark = comment(line);
        if content.is_empty() {
            match remark {
                Some(remark) => about.push(remark),
                None => about.clear(),
            }
            continue;
        }

        let named = match value_line(content) {
            _ if content == BOOLEAN => vec![(0, FALSE), (1, TRUE)],
            Some((_, name)) if !is_name(name) => return Err(mistake(number, bad_name(name))),
            Some(named) => vec![named],
            None => Vec::new(),
        };
        if !named.is_empty() {
            let last = definitions.last_mut();
            let last = last.ok_or_else(|| mistake(number, "no variable is above".to_owned()))?;
            for (value, name) in named {
                if last.values.insert(value, name.to_owned()).is_some() {
                    return Err(mistake(number, format!("value {value} has a name already")));
                }
            }
            about.clear();
            continue;
        }

        let id = definitions.len();
        let definition = parse(content, id).map_err(|message| mistake(number, message))?;
        about.extend(remark);
        definitions.push(Definition {
            about: std::mem::take(&mut about).join(" ").trim().to_owned(),
            ..definition
        });
        lines.push(number);
    }

    check(&definitions).map_err(|(id, message)| mistake(lines[id], message))?;
    Ok(definitions)
}

/// Finds a variable by its name, or by that of the developers.
pub fn find_variable(definitions: &[Definition], name: &str) -> Result<usize, DecompError> {
    let id = definitions.iter().position(|known| known.name == name);
    let id = id.or_else(|| {
        definitions
            .iter()
            .position(|known| known.original() == name)
    });
    id.ok_or_else(|| DecompError::Incomplete(format!("there is no variable {name}")))
}

/// Collects what the source says about variables beyond what the game does.
pub fn annotations(sources: &Sources) -> Result<Annotations, DecompError> {
    let known = (0..)
        .zip(read_variables(sources)?)
        .filter(|(_, definition)| {
            definition.name != definition.original()
                || !definition.about.is_empty()
                || !definition.values.is_empty()
        });
    let variables = known.map(|(id, definition)| {
        let annotation = Annotation {
            name: definition.name,
            about: definition.about,
            values: definition.values,
        };
        (id, annotation)
    });
    Ok(Annotations {
        variables: variables.collect(),
        labels: all_labels(sources),
        ..Annotations::default()
    })
}

/// Reads a line that names a value.
pub fn value_line(content: &str) -> Option<(u16, &str)> {
    match tokens(content).as_slice() {
        [value, "=", name] => Some((number(value)?, name)),
        _ => None,
    }
}

/// Reads the line of a variable.
fn parse(content: &str, id: usize) -> Result<Definition, String> {
    let usual = "a variable has a number, a kind, a name, and a value, as in 0 number A = 0";
    let parts = quoted(content);
    let words = tokens(parts[0]);
    let [first, kind, name, "=", value, was @ ..] = words.as_slice() else {
        return Err(usual.to_owned());
    };
    if number(first).map(usize::from) != Some(id) {
        return Err(format!("this should be variable {id}"));
    }

    let label = match (was, &parts[1..]) {
        ([], []) => widen(name),
        (["was", original], []) => widen(original),
        (["was"], [label, ""]) => (*label).to_owned(),
        _ => return Err(usual.to_owned()),
    };
    let known = KINDS.iter().find(|(word, _)| word == kind);
    Ok(Definition {
        name: (*name).to_owned(),
        about: String::new(),
        values: BTreeMap::new(),
        variable: Variable {
            label,
            kind: known.ok_or_else(|| format!("there is no kind {kind}"))?.1,
            value: number(value).ok_or_else(|| format!("{value} should be a number"))?,
        },
    })
}

/// Looks for names that could be mistaken for something else.
fn check(definitions: &[Definition]) -> Result<(), (usize, String)> {
    let mut owners: HashMap<String, usize> = HashMap::new();
    for (id, definition) in definitions.iter().enumerate() {
        for name in [definition.original(), definition.name.clone()] {
            let owner = owners.insert(name.clone(), id);
            if owner.is_some_and(|owner| owner != id) {
                return Err((id, format!("another variable is called {name}")));
            }
        }
    }

    for (id, definition) in definitions.iter().enumerate() {
        if !is_name(&definition.name) {
            return Err((id, bad_name(&definition.name)));
        }

        let mut values: Vec<_> = definition.values.values().collect();
        values.sort_unstable();
        if let Some(name) = values.iter().find(|name| owners.contains_key(**name)) {
            return Err((id, format!("{name} is the name of a variable")));
        }
        if let Some(pair) = values.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err((id, format!("two values are called {}", pair[0])));
        }
    }
    Ok(())
}

/// Checks a name that is not in the source yet.
pub fn check_name(name: &str) -> Result<(), DecompError> {
    if is_name(name) {
        return Ok(());
    }
    Err(DecompError::Incomplete(format!(
        "\"{name}\" cannot be a name: use a capital letter first, then letters, digits, and _"
    )))
}

fn bad_name(name: &str) -> String {
    format!("{name} should start with a capital letter, without spaces")
}

/// Tells whether something can be a name. Words of the notation start with small letters.
fn is_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase()) && tokens(name) == [name]
}
