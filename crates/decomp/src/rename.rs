//! Changes names in the source, without a change to the script file.

use crate::{
    DecompError, Sources, compile,
    jumps::{is_jump, with_labels},
    notation::Notation,
    reader::{SCRIPTS, speaker},
    tokens::{number, tokens, without_comment},
    variables::{
        BOOLEAN, Definition, VARIABLES, check_name, find_variable, read_variables, value_line,
    },
};

/// Changes the source, and returns the script file that it gives.
///
/// Nothing changes if any part of the change fails, or if the script file would be another one.
pub fn change_sources<Problem: From<DecompError>>(
    sources: &mut Sources,
    change: impl FnOnce(&mut Sources) -> Result<(), Problem>,
) -> Result<Vec<u8>, Problem> {
    let before = compile(sources)?;
    let mut changed = sources.clone();
    change(&mut changed)?;

    let after = compile(&changed)?;
    if before != after {
        let same = before
            .iter()
            .zip(&after)
            .take_while(|(one, other)| one == other);
        return Err(DecompError::Inexact(same.count()).into());
    }

    *sources = changed;
    Ok(after)
}

/// Gives a variable another name everywhere.
pub fn rename(sources: &mut Sources, name: &str, new: &str) -> Result<(), DecompError> {
    check_name(new)?;
    let definitions = read_variables(sources)?;
    let id = find_variable(&definitions, name)?;
    let old = &definitions[id];

    let mut changed = sources.clone();
    let text = with_name(&sources[VARIABLES], id, old, new);
    changed.insert(VARIABLES.to_owned(), text);
    respell(&mut changed, &definitions, Some(id))?;

    // Comments are the reader's own words, so only the names of variables are changed in them.
    for text in changed.values_mut() {
        if !text.contains(&old.name) {
            continue;
        }
        *text = lines(text, |line| {
            let content = line.len() - after_content(line).len();
            let (content, rest) = line.split_at(content);
            format!("{content}{}", replace_word(rest, &old.name, new))
        });
    }

    *sources = changed;
    Ok(())
}

/// Gives a value of a variable another name everywhere, or none.
pub fn rename_value(
    sources: &mut Sources,
    name: &str,
    value: u16,
    new: Option<&str>,
) -> Result<(), DecompError> {
    new.map_or(Ok(()), check_name)?;
    let definitions = read_variables(sources)?;
    let id = find_variable(&definitions, name)?;

    let mut changed = sources.clone();
    let text = with_value(&sources[VARIABLES], id, value, new);
    changed.insert(VARIABLES.to_owned(), text);
    respell(&mut changed, &definitions, Some(id))?;

    *sources = changed;
    Ok(())
}

/// Says whether a variable is only true or false, which replaces the names of its values 0 and 1.
pub fn set_boolean(sources: &mut Sources, name: &str, is_boolean: bool) -> Result<(), DecompError> {
    let definitions = read_variables(sources)?;
    let id = find_variable(&definitions, name)?;

    let mut changed = sources.clone();
    let text = with_boolean(&sources[VARIABLES], id, is_boolean);
    changed.insert(VARIABLES.to_owned(), text);
    respell(&mut changed, &definitions, Some(id))?;

    *sources = changed;
    Ok(())
}

/// Writes every script with the names that the variables and the segments have now, and computations
/// that go over several lines as one.
pub fn tidy(sources: &mut Sources) -> Result<(), DecompError> {
    let definitions = read_variables(sources)?;
    let mut changed = sources.clone();
    respell(&mut changed, &definitions, None)?;

    let notation = Notation::new(&definitions);
    for (path, text) in &mut changed {
        if path.starts_with(SCRIPTS) {
            *text = joined(&with_labels(text), &notation);
        }
    }
    *sources = changed;
    Ok(())
}

/// Joins lines that compute one value step by step.
///
/// Lines stay apart if a comment stands between them, or if more than one has a comment.
fn joined(text: &str, notation: &Notation) -> String {
    let mut changed: Vec<String> = Vec::new();
    // The commands of the last line, if another one can join it.
    let mut open: Vec<Vec<u8>> = Vec::new();

    for line in text.lines() {
        let content = without_comment(line);
        let (command, end) = match content.strip_suffix(';') {
            Some(command) => (command.trim_end(), " ;"),
            None => (content, ""),
        };
        let is_stored = matches!(
            tokens(command)[..],
            [_, "=" | "+=" | "-=" | "*=" | "/=" | "%=", ..]
        );
        let is_shown = content.starts_with(['>', '*']);
        let codes = (is_stored && !is_shown).then(|| notation.read_commands(command).ok());
        let Some(codes) = codes.flatten() else {
            changed.push(line.to_owned());
            open.clear();
            continue;
        };

        let all = [open.as_slice(), &codes].concat();
        let last = changed.last().map_or("", String::as_str);
        let comments = [last, line].map(after_content);
        let together = (!open.is_empty() && comments.contains(&""))
            .then(|| notation.joined(&all))
            .flatten();
        if let Some(together) = together {
            let start = &line[..line.len() - line.trim_start().len()];
            let together = format!("{start}{together}{end}{}", comments.concat());
            changed.pop();
            changed.push(together);
            open = all;
        } else {
            changed.push(line.to_owned());
            open = codes;
        }
        if !end.is_empty() {
            open.clear();
        }
    }
    changed.join("\n") + "\n"
}

/// Reads all scripts with some names, and writes them with those in the file of the variables.
///
/// If a variable is given, only the lines that mention it are written again.
fn respell(
    sources: &mut Sources,
    old: &[Definition],
    variable: Option<usize>,
) -> Result<(), DecompError> {
    let new = read_variables(sources)?;
    let names = variable.map(|id| [old[id].name.clone(), old[id].original()]);
    let is_meant = |text: &str| {
        let names = names.as_ref();
        names.is_none_or(|names| names.iter().any(|name| text.contains(name.as_str())))
    };
    let speller = Speller {
        old: Notation::new(old),
        new: Notation::new(&new),
    };

    for (path, text) in sources.iter_mut() {
        if !path.starts_with(SCRIPTS) || !is_meant(text) {
            continue;
        }

        let mut changed = String::with_capacity(text.len());
        for (line, number) in text.lines().zip(1..) {
            if !is_meant(line) {
                changed.push_str(line);
                changed.push('\n');
                continue;
            }

            let line = speller.line(line).map_err(|message| DecompError::Source {
                path: path.clone(),
                line: number,
                message,
            })?;
            changed.push_str(&line);
            changed.push('\n');
        }
        *text = changed;
    }
    Ok(())
}

/// Reads lines with one notation, and writes them with another one.
struct Speller {
    old: Notation,
    new: Notation,
}

impl Speller {
    fn line(&self, line: &str) -> Result<String, String> {
        let content = without_comment(line);
        let changed = self.content(content)?;
        if tokens(&changed) == tokens(content) {
            return Ok(line.to_owned());
        }

        let start = &line[..line.len() - line.trim_start().len()];
        Ok(format!("{start}{changed}{}", after_content(line)))
    }

    fn content(&self, content: &str) -> Result<String, String> {
        const TESTS: [&str; 5] = ["if ", "unless ", "} else if ", "} else unless ", "check "];
        const FIXED: [&str; 9] = [
            "+",
            "}",
            "script ",
            "loop ",
            "call ",
            "leave ",
            "ignored route ",
            "ignored call ",
            "code ",
        ];

        if content.starts_with(['>', '*']) {
            return self.shown(content);
        }
        for word in TESTS {
            if let Some(test) = content.strip_prefix(word) {
                let (test, end) = test
                    .strip_suffix('{')
                    .map_or((test, ""), |test| (test, " {"));
                return Ok(format!("{word}{}{end}", self.conditions(test)?));
            }
        }
        if content.starts_with("ignored branch ")
            && let Some((branch, test)) = content.split_once(" if ")
        {
            return Ok(format!("{branch} if {}", self.conditions(test)?));
        }

        let (command, end) = match content.strip_suffix(';') {
            Some(command) => (command.trim_end(), " ;"),
            None => (content, ""),
        };
        let is_fixed = command.is_empty()
            || command == "return"
            || content.starts_with("ignored branch ")
            || FIXED.iter().any(|start| content.starts_with(start))
            || is_jump(content)
            || speaker(command).is_some();
        if is_fixed {
            return Ok(content.to_owned());
        }

        let codes = self.old.read_commands(command)?;
        let command = self.new.commands(&codes);
        let command = command.ok_or("this computation cannot be written")?;
        Ok(format!("{command}{end}"))
    }

    fn conditions(&self, test: &str) -> Result<String, String> {
        let conditions = self.old.read_conditions(test)?;
        let conditions: Vec<_> = conditions.iter().collect();
        Ok(self.new.conditions(&conditions))
    }

    /// Changes the codes in a line that the player sees.
    fn shown(&self, line: &str) -> Result<String, String> {
        let mut changed = String::new();
        let mut rest = line;
        while let Some((before, inner)) = rest.split_once('{') {
            let (code, after) = inner.split_once('}').ok_or("this text lacks a }")?;
            let code = self.old.read_inline(code)?;
            let code = self
                .new
                .inline(&code)
                .ok_or("this code cannot be written")?;
            changed.push_str(&format!("{before}{{{code}}}"));
            rest = after;
        }
        changed.push_str(rest);
        Ok(changed)
    }
}

/// Changes the name of a variable in the file of the variables.
fn with_name(text: &str, id: usize, old: &Definition, new: &str) -> String {
    let original = old.original();
    lines(text, |line| {
        let content = without_comment(line);
        if !is_variable(content, id) {
            return line.to_owned();
        }

        let start = content.split(" was ").next().unwrap_or(content);
        let start = replace_word(start, &old.name, new);
        // The label keeps its exact letters if those are unusual.
        let label = match content.split_once(" was ") {
            Some((_, label)) if label.starts_with('"') => format!(" was {label}"),
            _ if new == original => String::new(),
            _ => format!(" was {original}"),
        };
        format!("{start}{label}{}", after_content(line))
    })
}

/// Names a value of a variable in the file of the variables, or removes its name.
fn with_value(text: &str, id: usize, value: u16, new: Option<&str>) -> String {
    let named = new.map(|new| format!("     {value} = {new}"));
    let mut changed: Vec<String> = Vec::new();
    // Where the name goes, as long as the lines are those of the variable.
    let mut place = None;
    let mut is_inside = false;

    for line in text.lines() {
        let content = without_comment(line);
        if is_variable(content, id) {
            is_inside = true;
            place = Some(changed.len() + 1);
        } else if let Some((known, _)) = value_line(content).filter(|_| is_inside) {
            if known == value {
                changed.extend(
                    named
                        .as_ref()
                        .map(|named| format!("{named}{}", after_content(line))),
                );
                place = None;
                is_inside = false;
                continue;
            }
            if known < value {
                place = Some(changed.len() + 1);
            }
        } else if content == BOOLEAN && is_inside {
            place = Some(changed.len() + 1);
        } else if !content.is_empty() {
            is_inside = false;
        }
        changed.push(line.to_owned());
    }

    if let (Some(place), Some(named)) = (place, named) {
        changed.insert(place, named);
    }
    changed.join("\n") + "\n"
}

/// Marks a variable as a boolean in the file of the variables, or removes the mark.
fn with_boolean(text: &str, id: usize, is_boolean: bool) -> String {
    let mut changed = String::with_capacity(text.len());
    let mut is_inside = false;

    for line in text.lines() {
        let content = without_comment(line);
        let value = value_line(content).map(|(value, _)| value);
        let is_mark = content == BOOLEAN;
        if is_inside && (is_mark || is_boolean && matches!(value, Some(0 | 1))) {
            continue;
        }

        changed.push_str(line);
        changed.push('\n');
        if is_variable(content, id) {
            is_inside = true;
            if is_boolean {
                changed.push_str(&format!("     {BOOLEAN}\n"));
            }
        } else if !content.is_empty() && value.is_none() {
            is_inside = false;
        }
    }
    changed
}

/// Tells whether a line of the file of the variables defines one of them.
pub fn is_variable(content: &str, id: usize) -> bool {
    let words = tokens(content);
    let is_entry = words.len() >= 5 && words[3] == "=";
    is_entry && number(words[0]).map(usize::from) == Some(id)
}

/// Returns what follows the content of a line: its comment, with the space before it.
pub fn after_content(line: &str) -> &str {
    let start = line.len() - line.trim_start().len();
    &line[start + without_comment(line).len()..]
}

/// Changes a text line by line.
fn lines(text: &str, change: impl Fn(&str) -> String) -> String {
    text.lines().map(|line| change(line) + "\n").collect()
}

/// Replaces a name wherever it stands alone.
fn replace_word(text: &str, old: &str, new: &str) -> String {
    let is_letter =
        |next: Option<char>| next.is_some_and(|next| next.is_ascii_alphanumeric() || next == '_');

    let mut changed = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(old) {
        let (before, found) = rest.split_at(at);
        let after = &found[old.len()..];
        let previous = before
            .chars()
            .next_back()
            .or_else(|| changed.chars().next_back());
        let is_whole = !is_letter(previous) && !is_letter(after.chars().next());

        changed.push_str(before);
        changed.push_str(if is_whole { new } else { old });
        rest = after;
    }
    changed + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources() -> Sources {
        let labels = ["cutscenes.txt", "characters.txt", "sounds.txt", "music.txt"];
        let mut sources = Sources::from(labels.map(|path| (path.to_owned(), String::new())));
        let variables = "0 number SF_A = 0\n1 constant HOLD = 3 // Kept.\n     1 = InStock\n2 number SF_AB = 0\n";
        sources.insert(VARIABLES.to_owned(), variables.to_owned());
        let script = "script 0 \"a\"
+0:
SF_A = 1 ; // SF_A and SF_AB
> SF A is {SF_A}, not 2\\
Ship[2][HOLD] = 2
if SF_A == 1 && SF_AB == 1 { // comment
    +1:
    return
}
";
        sources.insert("scripts/a.txt".to_owned(), script.to_owned());
        sources
    }

    #[test]
    fn names_change_everywhere() {
        let mut sources = sources();
        rename(&mut sources, "SF_A", "JOB").unwrap();
        rename(&mut sources, "JOB", "Quest").unwrap();
        rename_value(&mut sources, "Quest", 1, Some("Accepted")).unwrap();
        rename_value(&mut sources, "HOLD", 2, Some("Owned")).unwrap();

        let variables = "0 number Quest = 0 was SF_A\n     1 = Accepted\n1 constant HOLD = 3 // Kept.\n     1 = InStock\n     2 = Owned\n2 number SF_AB = 0\n";
        assert_eq!(sources[VARIABLES], variables);
        let script = "script 0 \"a\"
+0:
Quest = Accepted ; // Quest and SF_AB
> SF A is {Quest}, not 2\\
Ship[2][HOLD] = Owned
if Quest == Accepted && SF_AB == 1 { // comment
    +1:
    return
}
";
        assert_eq!(sources["scripts/a.txt"], script);

        rename_value(&mut sources, "Quest", 1, None).unwrap();
        assert!(sources["scripts/a.txt"].contains("\nQuest = 1 ;"));

        rename(&mut sources, "Quest", "SF_A").unwrap();
        assert!(sources[VARIABLES].starts_with("0 number SF_A = 0\n"));
        assert!(rename(&mut sources, "SF_A", "HOLD").is_err());
        assert!(rename_value(&mut sources, "SF_A", 3, Some("SF_AB")).is_err());
    }

    #[test]
    fn booleans_replace_the_names_of_their_values() {
        let mut sources = sources();
        let before = sources.clone();
        rename_value(&mut sources, "SF_A", 1, Some("Yes")).unwrap();
        rename_value(&mut sources, "SF_A", 2, Some("Maybe")).unwrap();
        change_sources(&mut sources, |sources| set_boolean(sources, "SF_A", true)).unwrap();
        change_sources(&mut sources, |sources| set_boolean(sources, "HOLD", true)).unwrap();

        let variables = "0 number SF_A = 0\n     boolean\n     2 = Maybe\n1 constant HOLD = 3 // Kept.\n     boolean\n2 number SF_AB = 0\n";
        assert_eq!(sources[VARIABLES], variables);
        let script = &sources["scripts/a.txt"];
        assert!(script.contains("\nSF_A = true ; // SF_A and SF_AB\n"));
        assert!(script.contains("\nif SF_A && SF_AB == 1 { // comment\n"));

        assert!(rename_value(&mut sources, "SF_A", 1, Some("Yes")).is_err());
        rename_value(&mut sources, "SF_A", 2, None).unwrap();
        change_sources(&mut sources, |sources| set_boolean(sources, "SF_A", false)).unwrap();
        assert!(sources[VARIABLES].starts_with("0 number SF_A = 0\n1 constant"));
        assert_eq!(sources["scripts/a.txt"], before["scripts/a.txt"]);
    }

    #[test]
    fn computations_are_joined_around_comments() {
        let mut sources = sources();
        let script = "script 0 \"a\"
+0:
SF_A = SF_AB + 1 // One
SF_A /= 5
SF_A *= 2 ;
SF_A += 1
// Two
SF_A *= 2 // Three
SF_A += 1 // Four
return
";
        sources.insert("scripts/a.txt".to_owned(), script.to_owned());
        change_sources(&mut sources, tidy).unwrap();
        let expected = "script 0 \"a\"
+0:
SF_A = ((SF_AB + 1) / 5) * 2 ; // One
SF_A += 1
// Two
SF_A *= 2 // Three
SF_A += 1 // Four
return
";
        assert_eq!(sources["scripts/a.txt"], expected);

        rename(&mut sources, "SF_AB", "Count").unwrap();
        assert!(sources["scripts/a.txt"].contains("\nSF_A = ((Count + 1) / 5) * 2 ; // One\n"));
    }

    #[test]
    fn edits_by_hand_reach_the_scripts() {
        let mut sources = sources();
        let variables = &sources[VARIABLES];
        let variables = variables.replace("SF_A = 0", "Job = 0 was SF_A\n 1 = Taken");
        sources.insert(VARIABLES.to_owned(), variables);
        change_sources(&mut sources, tidy).unwrap();
        assert!(sources["scripts/a.txt"].contains("\nJob = Taken ; // SF_A and"));
    }
}
