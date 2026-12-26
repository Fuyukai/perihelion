//! Finds the comments that the reader of the scripts wrote.

use std::collections::{BTreeMap, HashSet};

use perihelion_script::{Comment, Phrasing, Script};

use crate::{
    DecompError, ScriptFile, Sources,
    notation::Notation,
    reader::{Reader, SCRIPTS},
    tokens::{comment, without_comment},
    variables::read_variables,
    writer::write_scripts,
};

/// Collects the comments in the source of the scripts, by the numbers of the script groups. Those that
/// the decompiler writes are left out.
pub fn comments(
    sources: &Sources,
    script: &Script,
    phrasing: &Phrasing,
) -> Result<BTreeMap<u16, Vec<Comment>>, DecompError> {
    let definitions = read_variables(sources)?;
    let notation = Notation::new(&definitions);
    let file = ScriptFile::parse(script.data())?;
    let usual = write_scripts(&file, script, phrasing, &definitions)?;
    let usual: HashSet<&str> = usual
        .values()
        .flat_map(|text| text.lines())
        .filter_map(comment)
        .collect();

    let mut found = BTreeMap::new();
    for (path, text) in sources.iter().filter(|(path, _)| path.starts_with(SCRIPTS)) {
        let mut reader = Reader::new(&notation, text);
        let (id, _) = reader.script().map_err(|message| DecompError::Source {
            path: path.clone(),
            line: reader.number(),
            message,
        })?;

        let comments = own_comments(&reader, text, &usual);
        if !comments.is_empty() {
            found.insert(id, comments);
        }
    }
    Ok(found)
}

/// Collects the comments in a file that has been read, except for the usual ones.
fn own_comments(reader: &Reader, text: &str, usual: &HashSet<&str>) -> Vec<Comment> {
    let first = reader.lines.first().map_or(0, |(number, _)| *number);
    let mut found = Vec::new();

    for (line, number) in text.lines().zip(1..) {
        let Some(text) = comment(line).filter(|text| !text.is_empty()) else {
            continue;
        };
        // Inside of a script, the decompiler only writes comments at the ends of lines.
        let is_alone = without_comment(line).is_empty();
        if usual.contains(text) && !(is_alone && number > first) {
            continue;
        }

        let (segment, position) = place(reader, number, is_alone);
        let [segment, position] = [segment, position].map(|value| {
            // Whatever is too large means the end.
            u32::try_from(value).unwrap_or(u32::MAX)
        });
        found.push(Comment {
            segment,
            position,
            text: text.to_owned(),
        });
    }
    found
}

/// Returns the segment that a comment is about, and how much of its text comes before.
fn place(reader: &Reader, number: usize, is_alone: bool) -> (usize, usize) {
    let lines = &reader.lines;
    let place_of = |at: usize| {
        let (number, _) = lines.get(at)?;
        let place = reader
            .places
            .binary_search_by_key(number, |place| place.line);
        place.ok().map(|place| &reader.places[place])
    };

    // A comment on its own is about the next line, and one that opens a block about what is inside.
    let mut at = lines.partition_point(|(line, _)| *line < number);
    let is_block = |content: &str| content == "loop {" || content.starts_with("script ");
    if !is_alone
        && place_of(at).is_none()
        && lines.get(at).is_some_and(|line| line.1.ends_with('{'))
    {
        at += 1;
    }
    while lines.get(at).is_some_and(|(_, content)| is_block(content)) {
        at += 1;
    }
    if let Some(place) = place_of(at) {
        return (place.segment, place.position);
    }

    let before = reader.places.iter().rfind(|place| place.line < number);
    before.map_or((0, 0), |place| (place.segment, usize::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_stand_beside_what_they_are_about() {
        let text = "// Usual
// About the script
script 0 \"a\"
+0:
// About the pause
pause 1
pause 2 // Usual
pause 3 // About three
// About the test
if 1 == 2 {
    // About +1
    +1:
    // Usual
    return
    // After the end
} else { // About +2
    +2:
    return
} // Closed
";
        let notation = Notation::new(&[]);
        let mut reader = Reader::new(&notation, text);
        let (_, group) = reader.script().unwrap();
        let length = u32::try_from(group.segments[0].text.len()).unwrap();
        let pause = length / 3;

        let found = own_comments(&reader, text, &HashSet::from(["Usual"]));
        let found: Vec<_> = found
            .iter()
            .map(|comment| (comment.segment, comment.position, comment.text.as_str()))
            .collect();
        let expected = [
            (0, 0, "About the script"),
            (0, 0, "About the pause"),
            (0, pause * 2, "About three"),
            (0, length, "About the test"),
            (1, 0, "About +1"),
            (1, 0, "Usual"),
            (1, u32::MAX, "After the end"),
            (2, 0, "About +2"),
            (2, u32::MAX, "Closed"),
        ];
        assert_eq!(found, expected);
    }
}
