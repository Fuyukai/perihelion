//! Reads where segments start and where the script goes on, and gives segments labels.

use std::collections::{BTreeMap, HashSet};

use perihelion_script::Destination;

use crate::{
    DecompError, Sources,
    annotate::{find_script, script_id},
    reader::SCRIPTS,
    rename::{after_content, finish},
    tokens::{comment, number, tokens, without_comment},
};

const START: &str = "a segment starts with its number, as in +0:";

/// The line that a segment starts with, as in `+5 label [21]:`.
pub struct Start<'line> {
    /// Position of the segment in its script.
    pub id: u16,
    /// The reader's name for it.
    pub label: Option<&'line str>,
    /// The places of its branches, if they are not the usual ones.
    pub slots: Option<&'line str>,
}

impl<'line> Start<'line> {
    /// Reads the content of a line.
    pub fn read(content: &'line str) -> Result<Self, String> {
        let words = tokens(content);
        let (id, label, slots) = match words.as_slice() {
            ["+", id, ":"] => (id, None, None),
            ["+", id, "[", slots, "]", ":"] => (id, None, Some(*slots)),
            ["+", id, label, ":"] => (id, Some(*label), None),
            ["+", id, label, "[", slots, "]", ":"] => (id, Some(*label), Some(*slots)),
            _ => return Err(START.to_owned()),
        };

        if let Some(label) = label {
            check_label(label)?;
        }
        Ok(Self {
            id: number(id).ok_or("this segment has no number")?,
            label,
            slots,
        })
    }

    /// Writes the line with another label, or with none.
    fn with_label(&self, label: Option<&str>) -> String {
        let label = label.map(|label| format!(" {label}")).unwrap_or_default();
        let slots = self.slots.map(|slots| format!(" [{slots}]"));
        format!("+{}{label}{}:", self.id, slots.unwrap_or_default())
    }
}

/// Checks a label. Names of variables and values start with capital letters, and labels do not.
fn check_label(label: &str) -> Result<(), String> {
    if label.starts_with(|first: char| first.is_ascii_lowercase()) && tokens(label) == [label] {
        return Ok(());
    }
    Err(format!(
        "\"{label}\" cannot be a label: use a small letter first, then letters, digits, and _"
    ))
}

/// Tells whether a line only says where the script goes on.
pub fn is_jump(content: &str) -> bool {
    matches!(content, "break" | "continue" | "stop") || content.starts_with("go to ")
}

/// Names a segment of a script, or takes its label away. Jumps to it say the label.
pub fn write_label(
    sources: &mut Sources,
    script: u16,
    segment: u16,
    label: Option<&str>,
) -> Result<(), DecompError> {
    label
        .map_or(Ok(()), check_label)
        .map_err(DecompError::Incomplete)?;

    let (path, text) = find_script(sources, script)?;
    let mut old = None;
    let mut is_found = false;
    let mut changed = String::with_capacity(text.len());
    for line in text.lines() {
        let start = Start::read(without_comment(line));
        let Some(start) = start.ok().filter(|start| start.id == segment) else {
            changed.push_str(line);
            changed.push('\n');
            continue;
        };

        old = start.label.map(|label| format!("go to {label}"));
        is_found = true;
        changed.push_str(&with_content(line, &start.with_label(label)));
        changed.push('\n');
    }
    if !is_found {
        let message = format!("script {script:#05x} has no segment +{segment}");
        return Err(DecompError::Incomplete(message));
    }

    // Jumps go by the number for a moment, as the old label means nothing now.
    let plain = format!("go to +{segment}");
    let numbered = changed.lines().map(|line| {
        let is_old = old.as_deref() == Some(without_comment(line));
        let line = if is_old {
            with_content(line, &plain)
        } else {
            line.to_owned()
        };
        line + "\n"
    });
    let text = with_labels(&numbered.collect::<String>());

    let mut changed = sources.clone();
    changed.insert(path.to_owned(), text);
    finish(sources, changed)
}

/// Labels all segments without a label that jumps lead to, and that only return or leave for a scene.
pub fn label_exits(sources: &mut Sources) -> Result<(), DecompError> {
    let mut changed = sources.clone();
    let scripts = changed
        .iter_mut()
        .filter(|(path, _)| path.starts_with(SCRIPTS));
    for (_, text) in scripts {
        *text = with_exits(text);
    }
    finish(sources, changed)
}

/// Labels the segments of a script that only return or leave for a scene.
fn with_exits(text: &str) -> String {
    let contents: Vec<&str> = text.lines().map(without_comment).collect();
    let jumps: HashSet<u16> = contents
        .iter()
        .filter_map(|content| number(content.strip_prefix("go to +")?))
        .collect();

    // What the decompiler notes beside a jump says the same as the label.
    let mut notes = BTreeMap::new();
    let mut taken: HashSet<String> = labels(text).into_values().collect();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    for (at, content) in contents.iter().enumerate() {
        let start = Start::read(content).ok();
        let Some(start) = start.filter(|start| start.label.is_none() && jumps.contains(&start.id))
        else {
            continue;
        };
        let mut inside = contents[at + 1..]
            .iter()
            .filter(|content| !content.is_empty());
        let Some((name, note)) = inside.next().and_then(|content| exit(content)) else {
            continue;
        };

        let numbered = (2..).map(|count| format!("{name}_{count}"));
        let mut names = std::iter::once(name.clone()).chain(numbered);
        let Some(label) = names.find(|name| !taken.contains(name)) else {
            continue;
        };
        lines[at] = with_content(&lines[at], &start.with_label(Some(&label)));
        taken.insert(label);
        notes.insert(start.id, note);
    }

    for (line, content) in lines.iter_mut().zip(&contents) {
        let target = content.strip_prefix("go to +").and_then(number);
        let note = target.and_then(|target| notes.get(&target));
        if note.is_some_and(|note| comment(line).is_some_and(|comment| comment.starts_with(note))) {
            line.truncate(line.len() - after_content(line).len());
        }
    }
    with_labels(&(lines.join("\n") + "\n"))
}

/// Returns a label for a segment that starts with this line, and how the decompiler notes where it leads,
/// if the line ends the script.
fn exit(content: &str) -> Option<(String, String)> {
    if content == "return" {
        return Some(("return_to_caller".to_owned(), "return".to_owned()));
    }

    let route = number(content.strip_prefix("leave for ")?)?;
    let name = Destination::from_route(route).map_or(route.to_string(), |to| to.to_string());
    let name = name.to_lowercase().replace(", ", "_").replace(' ', "_");
    let note = format!("leave for scene {route}");
    Some((format!("leave_for_{name}"), note))
}

/// Writes labels into the jumps of a script that go by number.
pub fn with_labels(text: &str) -> String {
    let labels = labels(text);
    let lines = text.lines().map(|line| {
        let target = without_comment(line).strip_prefix("go to +");
        let label = target
            .and_then(number)
            .and_then(|target| labels.get(&u32::from(target)));
        let line = match label {
            Some(label) => with_content(line, &format!("go to {label}")),
            None => line.to_owned(),
        };
        line + "\n"
    });
    lines.collect()
}

/// Collects the labels of all scripts, by the numbers of the scripts and the segments.
pub fn all_labels(sources: &Sources) -> BTreeMap<u16, BTreeMap<u32, String>> {
    let scripts = sources.iter().filter(|(path, _)| path.starts_with(SCRIPTS));
    scripts
        .filter_map(|(_, text)| Some((script_id(text)?, labels(text))))
        .filter(|(_, labels)| !labels.is_empty())
        .collect()
}

/// Collects the labels of a script, by the numbers of the segments.
fn labels(text: &str) -> BTreeMap<u32, String> {
    let starts = text
        .lines()
        .filter_map(|line| Start::read(without_comment(line)).ok());
    starts
        .filter_map(|start| Some((start.id.into(), start.label?.to_owned())))
        .collect()
}

/// Changes what a line says, and keeps its indentation and its comment.
fn with_content(line: &str, content: &str) -> String {
    let indentation = &line[..line.len() - line.trim_start().len()];
    format!("{indentation}{content}{}", after_content(line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile, tidy};

    const SCRIPT: &str = "script 0 \"a\"
+0:
if 1 == 2 {
    +1 [2]: // Start
    go to +3 // over there
}
+2:
> go to end\\
go to +3
+3:
return
";

    fn sources(script: &str) -> Sources {
        let files = [
            "cutscenes.txt",
            "characters.txt",
            "sounds.txt",
            "music.txt",
            "variables.txt",
        ];
        let mut sources = Sources::from(files.map(|path| (path.to_owned(), String::new())));
        sources.insert("scripts/a.txt".to_owned(), script.to_owned());
        sources
    }

    #[test]
    fn labels_reach_the_jumps() {
        let mut sources = sources(SCRIPT);
        write_label(&mut sources, 0, 3, Some("end")).unwrap();
        write_label(&mut sources, 0, 1, Some("first")).unwrap();
        let expected = SCRIPT
            .replace("    go to +3", "    go to end")
            .replace("\ngo to +3", "\ngo to end")
            .replace("+3:", "+3 end:")
            .replace("+1 [2]:", "+1 first [2]:");
        assert_eq!(sources["scripts/a.txt"], expected);
        assert_eq!(all_labels(&sources)[&0][&3], "end");

        write_label(&mut sources, 0, 3, Some("last")).unwrap();
        assert!(sources["scripts/a.txt"].contains("    go to last // over there"));
        write_label(&mut sources, 0, 3, None).unwrap();
        write_label(&mut sources, 0, 1, None).unwrap();
        assert_eq!(sources["scripts/a.txt"], SCRIPT);
    }

    #[test]
    fn exits_get_labels() {
        let script = "script 0 \"a\"
+0:
if 1 == 2 {
    go to +4 // leave for scene 3 (SPACEPORT, view 11)
} else if 1 == 3 {
    go to +2 // return
} else if 1 == 4 {
    go to +3 // my own words
}
+1:
return
+2:
return
+3 [2]:
// About it
return
ignored route 8
+4:
leave for 3 // SPACEPORT, view 11
+5:
go to +0
";
        let expected = script
            .replace(
                "go to +4 // leave for scene 3 (SPACEPORT, view 11)",
                "go to leave_for_spaceport_view_11",
            )
            .replace("go to +2 // return", "go to return_to_caller")
            .replace("go to +3 //", "go to return_to_caller_2 //")
            .replace("+2:", "+2 return_to_caller:")
            .replace("+3 [2]:", "+3 return_to_caller_2 [2]:")
            .replace("+4:", "+4 leave_for_spaceport_view_11:");

        let mut sources = sources(script);
        label_exits(&mut sources).unwrap();
        assert_eq!(sources["scripts/a.txt"], expected);
        label_exits(&mut sources).unwrap();
        assert_eq!(sources["scripts/a.txt"], expected);
    }

    #[test]
    fn labels_by_hand_reach_the_jumps() {
        let mut sources = sources(&SCRIPT.replace("+3:", "+3 end:"));
        tidy(&mut sources).unwrap();
        assert!(sources["scripts/a.txt"].contains("\ngo to end\n"));
    }

    #[test]
    fn wrong_labels_change_nothing() {
        let mut sources = sources(&SCRIPT.replace("+0:", "+0 start:"));
        let before = sources.clone();
        for (segment, label) in [(1, "start"), (1, "Start"), (1, "two words"), (7, "end")] {
            assert!(write_label(&mut sources, 0, segment, Some(label)).is_err());
        }
        assert_eq!(sources, before);

        let unknown = SCRIPT.replace("\ngo to +3", "\ngo to nowhere");
        sources.insert("scripts/a.txt".to_owned(), unknown);
        let problem = compile(&sources).unwrap_err().to_string();
        assert_eq!(problem, "scripts/a.txt:9: there is no label nowhere");
    }
}
