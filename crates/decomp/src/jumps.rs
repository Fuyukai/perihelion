//! Reads where segments start and where the script goes on, and gives segments labels.

use std::collections::{BTreeMap, HashSet};

use perihelion_script::{RouteReader, RouteReaders};

use crate::{
    DecompError, Sources,
    annotate::{find_script, script_id},
    reader::SCRIPTS,
    rename::after_content,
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

    let path = path.to_owned();
    sources.insert(path, text);
    Ok(())
}

/// Labels all segments without a label that jumps lead to, and that only return or leave.
///
/// Where a route does not stand for a scene, it replaces the labels and notes that name one.
pub fn label_exits(sources: &mut Sources) {
    let readers = route_readers(sources);
    let scripts = sources
        .iter_mut()
        .filter(|(path, _)| path.starts_with(SCRIPTS));
    for (_, text) in scripts {
        let reader = script_id(text).map(|id| readers.of(id));
        let reader = reader.unwrap_or_default();
        let named = with_route_names(&without_scenes(text, reader), reader);
        *text = with_exits(&named, reader);
    }
}

/// Finds out who reads the routes of each script.
fn route_readers(sources: &Sources) -> RouteReaders {
    let scripts = sources.iter().filter(|(path, _)| path.starts_with(SCRIPTS));
    let calls = scripts.filter_map(|(_, text)| {
        let contents = text.lines().map(without_comment);
        let called = contents.filter_map(|content| number(content.strip_prefix("call ")?));
        Some((script_id(text)?, called.collect()))
    });
    let calls: BTreeMap<u16, Vec<u16>> = calls.collect();

    RouteReaders::new(|script| calls.get(&script).cloned().unwrap_or_default())
}

/// Takes the names of scenes away from the routes of a script that mean something else.
fn without_scenes(text: &str, reader: RouteReader) -> String {
    if reader == RouteReader::Router {
        return text.to_owned();
    }

    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut wrong = BTreeMap::new();
    let mut last_start = None;
    for (at, line) in lines.iter_mut().enumerate() {
        let content = without_comment(line).to_owned();
        if content.is_empty() {
            continue;
        }
        if let Ok(start) = Start::read(&content) {
            last_start = start.label.map(|label| (at, label.to_owned()));
            continue;
        }

        let start = last_start.take();
        let Some(route) = content.strip_prefix("leave for ").and_then(number) else {
            continue;
        };
        let scene = RouteReader::Router.name(route);
        if scene.is_some() && comment(line) == scene.as_deref() {
            let note = reader.name(route).map(|name| format!(" // {name}"));
            let end = line.len() - after_content(line).len();
            line.truncate(end);
            line.push_str(&note.unwrap_or_default());
        }

        let name = exit_label(route, RouteReader::Router);
        let is_wrong = |label: &str| {
            let rest = label.strip_prefix(&name);
            let count = rest.map(|rest| rest.strip_prefix('_').unwrap_or(rest));
            count.is_some_and(|count| count.chars().all(|digit| digit.is_ascii_digit()))
        };
        if name == exit_label(route, reader) {
            continue;
        }
        if let Some((at, label)) = start.filter(|(_, label)| is_wrong(label)) {
            wrong.insert(label, at);
        }
    }

    let mut numbers = BTreeMap::new();
    for (label, at) in wrong {
        let content = without_comment(&lines[at]).to_owned();
        if let Ok(start) = Start::read(&content) {
            lines[at] = with_content(&lines[at], &start.with_label(None));
            numbers.insert(label, start.id);
        }
    }

    let lines = lines.iter().map(|line| {
        let label = without_comment(line).strip_prefix("go to ");
        match label.and_then(|label| numbers.get(label)) {
            Some(number) => with_content(line, &format!("go to +{number}")) + "\n",
            None => format!("{line}\n"),
        }
    });
    lines.collect()
}

/// Notes what the routes of a script mean, where nothing stands beside them.
fn with_route_names(text: &str, reader: RouteReader) -> String {
    let lines = text.lines().map(|line| {
        let route = without_comment(line)
            .strip_prefix("leave for ")
            .and_then(number);
        let name = route.and_then(|route| reader.name(route));

        match name.filter(|_| comment(line).is_none()) {
            Some(name) => format!("{} // {name}\n", line.trim_end()),
            None => format!("{line}\n"),
        }
    });
    lines.collect()
}

/// Labels the segments of a script that only return or leave.
fn with_exits(text: &str, reader: RouteReader) -> String {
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
        let Some((name, own_notes)) = inside.next().and_then(|content| exit(content, reader))
        else {
            continue;
        };

        let numbered = (2..).map(|count| format!("{name}_{count}"));
        let mut names = std::iter::once(name.clone()).chain(numbered);
        let Some(label) = names.find(|name| !taken.contains(name)) else {
            continue;
        };
        lines[at] = with_content(&lines[at], &start.with_label(Some(&label)));
        taken.insert(label);
        notes.insert(start.id, own_notes);
    }

    for (line, content) in lines.iter_mut().zip(&contents) {
        let target = content.strip_prefix("go to +").and_then(number);
        let Some(notes) = target.and_then(|target| notes.get(&target)) else {
            continue;
        };
        let is_note = |comment: &str| notes.iter().any(|note| comment.starts_with(note));
        if comment(line).is_some_and(is_note) {
            line.truncate(line.len() - after_content(line).len());
        }
    }
    with_labels(&(lines.join("\n") + "\n"))
}

/// Returns a label for a segment that starts with this line, and how the decompiler can note where it leads,
/// if the line ends the script.
fn exit(content: &str, reader: RouteReader) -> Option<(String, Vec<String>)> {
    if content == "return" {
        return Some(("return_to_caller".to_owned(), vec!["return".to_owned()]));
    }

    let route = number(content.strip_prefix("leave for ")?)?;
    let notes = ["scene", "route"].map(|kind| format!("leave for {kind} {route}"));
    Some((exit_label(route, reader), notes.to_vec()))
}

/// Returns a label for a segment that leaves with a route.
fn exit_label(route: u16, reader: RouteReader) -> String {
    let name = reader.name(route).filter(|_| route != 0);
    let name = name.unwrap_or_else(|| route.to_string());
    let name = name.to_lowercase().replace(", ", "_").replace(' ', "_");
    format!("leave_for_{name}")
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
    use crate::{change_sources, compile, tidy};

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
        label_exits(&mut sources);
        assert_eq!(sources["scripts/a.txt"], expected);
        label_exits(&mut sources);
        assert_eq!(sources["scripts/a.txt"], expected);
    }

    #[test]
    fn exits_of_a_voyage_name_no_scenes() {
        let voyage = "script 0x171 \"a\"
+0:
call 0x005
+1:
leave for 1 // SPACEPORT, view 0
";
        let called = "script 0x005 \"b\"
+0:
if 1 == 2 {
    go to leave_for_spaceport_view_11 // my own words
} else if 1 == 3 {
    go to leave_for_spaceport_view_1_2
}
+1 leave_for_spaceport_view_11:
leave for 3 // SPACEPORT, view 11
+2 leave_for_spaceport_view_1_2 [2]:
leave for 2 // SPACEPORT, view 1
+3 mine:
leave for 2 // mine
";
        let expected = called
            .replace("leave_for_spaceport_view_11", "leave_for_text")
            .replace("leave_for_spaceport_view_1_2", "leave_for_encounter")
            .replace("SPACEPORT, view 11", "TEXT")
            .replace("SPACEPORT, view 1", "ENCOUNTER");

        let mut sources = Sources::from([
            ("scripts/a.txt".to_owned(), voyage.to_owned()),
            ("scripts/b.txt".to_owned(), called.to_owned()),
        ]);
        label_exits(&mut sources);
        assert!(sources["scripts/a.txt"].contains("leave for 1 // arrival\n"));
        assert_eq!(sources["scripts/b.txt"], expected);
        label_exits(&mut sources);
        assert_eq!(sources["scripts/b.txt"], expected);
    }

    #[test]
    fn routes_without_a_note_get_one() {
        let script = |group: u16, note: &str| {
            format!(
                "script {group:#05x} \"a\"\n+0:\ngo to leave_for_0\n+1 leave_for_0:\nleave for 0{note}\n+2:\nleave for 0 // mine\n"
            )
        };

        for (group, note) in [
            (5, " // stay in this scene"),
            (0x137, " // battle goes on"),
            (0x171, " // voyage goes on"),
        ] {
            let mut sources = sources(&script(group, ""));
            label_exits(&mut sources);
            assert_eq!(sources["scripts/a.txt"], script(group, note));
        }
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
            let result = change_sources(&mut sources, |sources| {
                write_label(sources, 0, segment, Some(label))
            });
            assert!(result.is_err());
        }
        assert_eq!(sources, before);

        let unknown = SCRIPT.replace("\ngo to +3", "\ngo to nowhere");
        sources.insert("scripts/a.txt".to_owned(), unknown);
        let problem = compile(&sources).unwrap_err().to_string();
        assert_eq!(problem, "scripts/a.txt:9: there is no label nowhere");
    }
}
