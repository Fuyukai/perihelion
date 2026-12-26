//! Writes the reader's own words into the source.

use crate::{
    DecompError, Sources,
    reader::SCRIPTS,
    rename::is_variable,
    tokens::{number, without_comment},
    variables::{VARIABLES, find_variable, read_variables},
};

/// Says what a variable is for. An empty text removes the description.
pub fn describe(sources: &mut Sources, name: &str, about: &str) -> Result<(), DecompError> {
    let definitions = read_variables(sources)?;
    let id = find_variable(&definitions, name)?;

    let text = &sources[VARIABLES];
    let line = text
        .lines()
        .position(|line| is_variable(without_comment(line), id));
    let line = line.ok_or_else(|| DecompError::Incomplete(format!("{name} has no line")))?;

    // A comment at the end of the line is a part of the description, too.
    let mut lines: Vec<&str> = text.lines().collect();
    lines[line] = without_comment(lines[line]);
    let text = with_comment(&lines, line, about);
    sources.insert(VARIABLES.to_owned(), text);
    Ok(())
}

/// Says what a script is for, below its title. An empty text removes the description.
pub fn describe_script(sources: &mut Sources, script: u16, about: &str) -> Result<(), DecompError> {
    let (path, source) = find_script(sources, script)?;
    let lines: Vec<&str> = source.lines().collect();
    let start = lines.iter().position(|line| line.starts_with("script "));
    let start = start.ok_or_else(|| DecompError::Incomplete(format!("{path} has no start")))?;

    // The title is the first line, and has to stay.
    let title = lines[..start]
        .first()
        .map_or(0, |line| usize::from(line.starts_with("//")));
    let (title, rest) = lines.split_at(title);
    let title: String = title.iter().map(|line| format!("{line}\n")).collect();

    let path = path.to_owned();
    let changed = title.clone() + &with_comment(rest, start - title.lines().count(), about);
    sources.insert(path, changed);
    Ok(())
}

/// Writes a comment above a line of a script, in place of the one that is there. An empty text
/// removes it.
///
/// Lines start at one. If something is expected there, nothing changes unless the line says it.
pub fn write_comment(
    sources: &mut Sources,
    script: u16,
    line: usize,
    text: &str,
    expected: Option<&str>,
) -> Result<(), DecompError> {
    let (path, source) = find_script(sources, script)?;
    let mistake = |message: &str| DecompError::Source {
        path: path.to_owned(),
        line,
        message: message.to_owned(),
    };

    let lines: Vec<&str> = source.lines().collect();
    let at = line.wrapping_sub(1);
    let content = lines.get(at).copied().map(without_comment);
    let content = content.ok_or_else(|| mistake("there is no such line"))?;
    if content.is_empty() || content.starts_with("script ") {
        return Err(mistake("a comment needs a line of the script below it"));
    }
    if expected.is_some_and(|expected| without_comment(expected) != content) {
        return Err(mistake("the line has changed"));
    }

    let path = path.to_owned();
    let changed = with_comment(&lines, at, text);
    sources.insert(path, changed);
    Ok(())
}

/// Returns the path and the text of a script.
pub fn find_script(sources: &Sources, script: u16) -> Result<(&str, &str), DecompError> {
    let found = sources
        .iter()
        .find(|(path, text)| path.starts_with(SCRIPTS) && script_id(text) == Some(script));
    let (path, text) = found
        .ok_or_else(|| DecompError::Incomplete(format!("there is no script {script:#05x}")))?;
    Ok((path, text))
}

/// Returns the number of the script in a file.
pub fn script_id(source: &str) -> Option<u16> {
    let first = source.lines().map(without_comment);
    let first = first.into_iter().find(|line| !line.is_empty())?;
    number(first.strip_prefix("script ")?.split_whitespace().next()?)
}

/// Replaces the comment right above a line.
fn with_comment(lines: &[&str], at: usize, text: &str) -> String {
    let is_comment = |line: &&&str| line.trim_start().starts_with("//");
    let above = lines[..at].iter().rev().take_while(is_comment).count();
    let line = lines[at];
    let indentation = &line[..line.len() - line.trim_start().len()];

    let comment = text.trim().lines().map(|text| {
        let text = format!("{indentation}// {}", text.trim());
        text.trim_end().to_owned()
    });
    let before = lines[..at - above].iter().map(|line| (*line).to_owned());
    let after = lines[at..].iter().map(|line| (*line).to_owned());
    let lines: Vec<String> = before.chain(comment).chain(after).collect();
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources() -> Sources {
        let variables = "// About the file.\n\n0 number SF_A = 0\n// Old.\n// Older.\n1 number SF_B = 3 // Oldest.\n";
        let script = "// Name\nscript 0x010 \"a\"\n\n+0:\nif 1 == 2 {\n    // Old\n    +1:\n}\n";
        Sources::from([
            (VARIABLES.to_owned(), variables.to_owned()),
            ("scripts/a.txt".to_owned(), script.to_owned()),
        ])
    }

    #[test]
    fn descriptions_are_replaced() {
        let mut sources = sources();
        describe(&mut sources, "SF_B", "One.\nTwo.").unwrap();
        describe(&mut sources, "SF_A", "First.").unwrap();
        let expected = "// About the file.\n\n// First.\n0 number SF_A = 0\n// One.\n// Two.\n1 number SF_B = 3\n";
        assert_eq!(sources[VARIABLES], expected);

        describe(&mut sources, "SF_B", "").unwrap();
        assert!(sources[VARIABLES].ends_with("= 0\n1 number SF_B = 3\n"));
        assert!(describe(&mut sources, "SF_C", "").is_err());
    }

    #[test]
    fn descriptions_of_scripts_leave_the_title() {
        let mut sources = sources();
        describe_script(&mut sources, 0x10, "One.\nTwo.").unwrap();
        describe_script(&mut sources, 0x10, "Three.\nFour.").unwrap();
        let start = "// Name\n// Three.\n// Four.\nscript 0x010 \"a\"\n\n+0:\n";
        assert!(sources["scripts/a.txt"].starts_with(start));

        describe_script(&mut sources, 0x10, "").unwrap();
        assert!(sources["scripts/a.txt"].starts_with("// Name\nscript "));
    }

    #[test]
    fn comments_are_replaced() {
        let mut sources = sources();
        write_comment(&mut sources, 0x10, 7, "New", Some("+1:")).unwrap();
        write_comment(&mut sources, 0x10, 4, "Start", None).unwrap();
        let expected =
            "// Name\nscript 0x010 \"a\"\n\n// Start\n+0:\nif 1 == 2 {\n    // New\n    +1:\n}\n";
        assert_eq!(sources["scripts/a.txt"], expected);

        write_comment(&mut sources, 0x10, 8, "", None).unwrap();
        assert!(sources["scripts/a.txt"].contains("{\n    +1:"));
        assert!(write_comment(&mut sources, 0x10, 5, "", Some("+1:")).is_err());
        assert!(write_comment(&mut sources, 0x10, 2, "No", None).is_err());
        assert!(write_comment(&mut sources, 0x11, 4, "No", None).is_err());
    }
}
