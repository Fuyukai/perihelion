use std::collections::{BTreeMap, HashMap};

use perihelion_script::{BinaryOp, Comparison, Condition, Join, Operand, Relation, TRUE, Table};

use crate::{
    tokens::{number, tokens},
    variables::Definition,
};

/// How commands are written: their arguments on the left, and the source on the right.
///
/// `$` stands for a variable or a value, and `#` for a plain number. The first one that fits is
/// used.
const COMMANDS: &[(&str, &str)] = &[
    ("c,3,#0", "hide portrait #0"),
    ("c,4", "hide portraits"),
    ("c,5", "clear speaker"),
    ("c,6", "narrator"),
    ("y,$0,$1", "choose $1 from $0:"),
    ("b,0,#0", "cutscene 1 = #0"),
    ("b,1,#0", "cutscene 1 = #0, without waiting"),
    ("b,2,#0", "cutscene 0 = #0"),
    ("b,3,#0", "cutscene 0 = #0, without waiting"),
    ("s,0,#0", "play sound #0"),
    ("s,2,#0", "stop sound #0"),
    ("s,3,#0", "stop sound #0 over 20 frames"),
    ("v,0,#0", "play recording #0"),
    ("v,1,0", "stop recording"),
    ("v,2,0", "stop recording, mode 2"),
    ("m,0,#0", "play music #0"),
    ("m,2,0", "stop music"),
    ("m,3,0", "stop music over 20 frames"),
    ("e,0,$0", "pause $0"),
    ("e,1,$0", "pause $0, always"),
    ("e,2,$0", "cutscene fade = $0"),
    ("e,3,$0", "music fade = $0"),
    ("e,8,-1,$1", "shake screen, strength $1"),
    ("e,8,$0,$1", "shake screen, strength $1, unused $0"),
    ("e,29,$0,$1", "Party[$1] = Party[$0]"),
    ("e,32,-1", "hide window"),
    ("e,32,-2", "show window"),
    ("e,32,$0", "show window if $0 == 1"),
    ("e,37,$0,$1,$2,$3", "no-op $0, $1, $2, $3"),
    // The kinds of effects are constants: E_CSC_FLG, E_AT_FLG, and so on.
    ("e,38,837,668,-1,-1", "end battle event"),
    (
        "e,38,837,$1,$2,$3",
        "start battle event $1 at Party[$2], variant $3",
    ),
    (
        "e,38,838,$1,$2,$3",
        "show shot from Party[$1], weapon slot $2, unused $3",
    ),
    ("e,38,839,$1,$2,-1", "show miss of weapon $2 at Party[$1]"),
    ("e,38,839,$1,$2,-2", "show hit of weapon $2 on Party[$1]"),
    (
        "e,38,840,$1,$2,$3",
        "show damage $2 to Party[$1] by weapon $3",
    ),
    ("e,38,841,$1,-1,-1", "show Party[$1] as wreck"),
    ("e,38,842,$1,-1,-1", "show fighters leaving Party[$1]"),
    ("e,38,843,$1,-1,-1", "show fighters returning to Party[$1]"),
    (
        "e,38,844,$1,$2,-1",
        "show anti-air fire from Party[$1], weapon slot $2",
    ),
    (
        "e,38,688,$1,$2,-1",
        "show damage $2 to Party[$1] by fighters",
    ),
    ("e,38,1352,$1,$2,-1", "show repair $2 of Party[$1]"),
    ("e,38,1656,$1,-1,-1", "show Party[$1] intact again"),
    ("e,38,$0,$1,$2,$3", "battle effect $0, $1, $2, $3"),
    ("e,39,$0", "prepare enemies $0"),
    ("e,46,-1,$1", "load area $1"),
    ("e,46,$0,$1", "load area $1 if $0 == 0"),
    // The scripts choose the posts with IPD_W_JOB, a constant of 0, except for one place.
    ("e,51,1280,$1,$2,-1", "$1 = Post[$2]"),
    ("e,51,-2,$1,$2,-1", "$1 = OwnShip[$2]"),
    ("e,51,-2,$1,$2,$3", "$1 = OwnShip[$2], unused $3"),
    ("e,52,1280,$1,$2,-1", "Post[$2] = $1"),
    ("e,52,-1,$1,$2,-1", "Post[$2] = $1, selector 0"),
    ("e,52,-2,$1,$2,-1", "OwnShip[$2] = $1"),
    ("e,52,-2,$1,$2,$3", "OwnShip[$2] = $1, unused $3"),
    ("e,52,-3,$1,$2,$3", "OwnShip[$3]: order $1, place $2"),
    ("e,55,-1,$1,$2,-1", "$1 = is place $2 ahead"),
    ("e,55,-2,-1,-1,-1", "unlock crew and blueprints"),
    ("e,55,-3,-1,-1,-1", "reset map display"),
    ("e,59,$0,$1,$2", "cutscene 0 = files $0, $1, $2"),
    ("e,60,-1", "cutscene 0 = flagship bridge"),
    ("e,61,-1,$1", "play recording $1 as music"),
    ("e,61,-2,$1", "end recording $1 as music"),
    ("e,62,$0", "play music numbered $0"),
];

/// Earlier spellings, which are still understood. Writing a script again replaces them.
const EARLIER: &[(&str, &str)] = &[
    ("e,2,$0", "parameter 0 = $0"),
    ("e,3,$0", "parameter 1 = $0"),
    ("e,8,$0,$1", "shake $0, $1"),
    ("e,51,$0,$1,$2,-1", "$1 = native $0[$2]"),
    ("e,51,$0,$1,$2,$3", "$1 = native $0[$2, $3]"),
    ("e,52,$0,$1,$2,$3", "write native $0: $1, $2, $3"),
    ("e,55,$0,$1,$2,$3", "update unlocks $0, $1, $2, $3"),
    ("e,59,$0,$1,$2", "pictures $0, $1, $2"),
    ("e,60,-1", "ship picture"),
    ("e,61,$0,$1", "recorded music $0, $1"),
];

/// How codes inside of text are written, between braces.
const INLINE: &[(&str, &str)] = &[
    ("f,00000,2,#0", "colour #0"),
    ("e,9,$0", "$0"),
    ("e,10,-1", "ship name"),
    ("e,58,$0", "name of $0"),
];

/// The operators that commands can have.
pub const OPERATORS: [BinaryOp; 6] = [
    BinaryOp::Add,
    BinaryOp::Subtract,
    BinaryOp::Multiply,
    BinaryOp::Divide,
    BinaryOp::Remainder,
    BinaryOp::Percent,
];
const RELATIONS: [Relation; 6] = [
    Relation::Equal,
    Relation::NotEqual,
    Relation::AtLeast,
    Relation::AtMost,
    Relation::Greater,
    Relation::Less,
];

/// Translates commands and conditions between the script file and the source.
pub struct Notation {
    commands: Vec<Form>,
    earlier: Vec<Form>,
    inline: Vec<Form>,
    names: Vec<String>,
    /// Names for values, by the variables that they belong to.
    values: Vec<BTreeMap<u16, String>>,
    /// Variables by name. The developers' names count too.
    ids: HashMap<String, u16>,
}

/// One way to write a kind of command.
struct Form {
    code: Vec<String>,
    text: String,
    /// The text in words, as lines are compared with it.
    words: Vec<String>,
    /// The open place with a value that can have a name, and the one with the variable that it is
    /// a value of.
    valued: Option<[&'static str; 2]>,
}

impl Form {
    fn new(code: &str, text: &str) -> Self {
        Self {
            code: code.split(',').map(str::to_owned).collect(),
            text: text.to_owned(),
            words: tokens(text).into_iter().map(str::to_owned).collect(),
            valued: None,
        }
    }

    fn valued(self, value: &'static str, variable: &'static str) -> Self {
        Self {
            valued: Some([value, variable]),
            ..self
        }
    }

    /// Returns what stands for the variable that a place holds a value of.
    fn owner<'found, Name: AsRef<str>>(
        &self,
        place: &str,
        found: &[(Name, &'found str)],
    ) -> Option<&'found str> {
        let [_, variable] = self.valued.filter(|[value, _]| *value == place)?;
        let owner = found.iter().find(|(name, _)| name.as_ref() == variable);
        owner.map(|(_, word)| *word)
    }
}

impl Notation {
    /// Uses the names of variables and values.
    pub fn new(definitions: &[Definition]) -> Self {
        let forms = |list: &[(&str, &str)]| -> Vec<_> {
            list.iter()
                .map(|(code, text)| Form::new(code, text))
                .collect()
        };

        let mut commands = Vec::new();
        for op in OPERATORS {
            let symbol = if op == BinaryOp::Percent {
                "@"
            } else {
                op.symbol()
            };
            if op != BinaryOp::Percent {
                let short = format!("$0 {symbol}= $1");
                commands.push(Form::new(&format!("w,$0,=,$0,{symbol},$1"), &short));
            }
            let long = format!("$0 = $1 {} $2", op.symbol());
            commands.push(Form::new(&format!("w,$0,=,$1,{symbol},$2"), &long));
        }
        commands.push(Form::new("w,$0,=,$1", "$0 = $1").valued("$1", "$0"));
        for event in 0..64 {
            let Some((table, is_write)) = Table::from_event(event) else {
                continue;
            };
            let text = if is_write {
                format!("{table:?}[$1][$2] = $0")
            } else {
                format!("$0 = {table:?}[$1][$2]")
            };
            let form = Form::new(&format!("e,{event},$0,$1,$2"), &text);
            commands.push(if is_write {
                form.valued("$0", "$2")
            } else {
                form
            });
        }
        commands.extend(forms(COMMANDS));

        // A variable's own name wins over the developers' name for another one.
        let originals = definitions.iter().map(Definition::original).zip(0..);
        let own = definitions.iter().map(|definition| definition.name.clone());
        Self {
            commands,
            inline: forms(INLINE),
            earlier: forms(EARLIER),
            names: own.clone().collect(),
            values: definitions
                .iter()
                .map(|definition| definition.values.clone())
                .collect(),
            ids: originals.chain(own.zip(0..)).collect(),
        }
    }

    /// Writes a code that stands inside of text, if it can.
    pub fn inline(&self, code: &str) -> Option<String> {
        self.fill(&self.inline, code)
    }

    /// Writes a command.
    pub fn command(&self, code: &[u8]) -> String {
        let text = str::from_utf8(code).ok();
        let command = text.and_then(|code| self.fill(&self.commands, code));
        command
            .or_else(|| self.event(text?))
            .unwrap_or_else(|| format!("code \"{}\"", code.escape_ascii()))
    }

    fn fill(&self, forms: &[Form], code: &str) -> Option<String> {
        let arguments: Vec<_> = code.split(',').collect();
        forms
            .iter()
            .find_map(|form| self.fill_form(form, &arguments))
    }

    fn fill_form(&self, form: &Form, arguments: &[&str]) -> Option<String> {
        if form.code.len() != arguments.len() {
            return None;
        }

        let mut found: Vec<(&str, &str)> = Vec::new();
        for (part, argument) in form.code.iter().zip(arguments) {
            if !part.starts_with(['$', '#']) {
                if part != argument {
                    return None;
                }
                continue;
            }
            if found
                .iter()
                .any(|(name, before)| name == part && before != argument)
            {
                return None;
            }
            found.push((part, argument));
        }

        let mut text = form.text.clone();
        for (part, argument) in &found {
            let value = if part.starts_with('$') {
                let owner = form.owner(part, &found).and_then(plain);
                self.argument(argument, owner.map(Operand::from))?
            } else {
                plain(argument)?.to_string()
            };
            text = text.replace(part, &value);
        }
        Some(text)
    }

    /// Writes an event whose purpose is unknown.
    fn event(&self, code: &str) -> Option<String> {
        let mut arguments = code.strip_prefix("e,")?.split(',');
        let event = plain(arguments.next()?)?;
        let values: Option<Vec<_>> = arguments
            .map(|argument| self.argument(argument, None))
            .collect();
        Some(format!("event {event}: {}", values?.join(", ")))
    }

    /// Writes a variable or a value as it stands in a command.
    pub fn argument(&self, argument: &str, owner: Option<Operand>) -> Option<String> {
        self.name(Operand::from(plain(argument)?), owner)
    }

    /// Writes a variable or a value, which can have a name if it is one of another variable.
    fn name(&self, operand: Operand, owner: Option<Operand>) -> Option<String> {
        let value = match operand {
            Operand::Variable(id) => return self.names.get(usize::from(id)).cloned(),
            Operand::Literal(value) => u16::try_from(value).ok()?,
        };

        let names = match owner {
            Some(Operand::Variable(owner)) => self.values.get(usize::from(owner)),
            _ => None,
        };
        let name = names.and_then(|names| names.get(&value)).cloned();
        Some(name.unwrap_or_else(|| value.to_string()))
    }

    /// Reads a code that stands inside of text.
    pub fn read_inline(&self, text: &str) -> Result<String, String> {
        self.read_form(&self.inline, &tokens(text))
            .unwrap_or_else(|| Err(format!("nothing in text is written as {{{text}}}")))
    }

    /// Reads a command.
    pub fn read_command(&self, text: &str) -> Result<Vec<u8>, String> {
        if let Some(code) = text.strip_prefix("code ") {
            return unescape(code).ok_or_else(|| "this code has a mistake".to_owned());
        }

        let words = tokens(text);
        if let ["event", event, ":", values @ ..] = words.as_slice() {
            let values: Vec<_> = values.iter().filter(|word| **word != ",").collect();
            let mut code = format!("e,{event}");
            for value in values {
                code.push_str(&format!(",{}", self.operand(value, None)?.encoded()));
            }
            return Ok(code.into_bytes());
        }

        self.read_form(&self.commands, &words)
            .or_else(|| self.read_form(&self.earlier, &words))
            .unwrap_or_else(|| Err(format!("there is no command “{text}”")))
            .map(String::into_bytes)
    }

    fn read_form(&self, forms: &[Form], words: &[&str]) -> Option<Result<String, String>> {
        let found = forms
            .iter()
            .find_map(|form| Some((form, matches(&form.words, words)?)));
        let (form, found) = found?;

        let arguments = form.code.iter().map(|part| {
            let Some((_, word)) = found.iter().find(|(name, _)| name == part) else {
                return Ok(part.clone());
            };
            if part.starts_with('$') {
                let owner = form.owner(part, &found);
                return Ok(self.operand(word, owner)?.encoded().to_string());
            }
            let value = plain(word).ok_or_else(|| format!("{word} should be a number"))?;
            Ok(value.to_string())
        });
        let arguments: Result<Vec<_>, String> = arguments.collect();
        Some(arguments.map(|arguments| arguments.join(",")))
    }

    /// Reads a variable or a value, which can have a name if it is one of another variable.
    pub fn operand(&self, word: &str, owner: Option<&str>) -> Result<Operand, String> {
        if let Some(value) = number(word) {
            return Ok(Operand::Literal(value.into()));
        }
        if let Some(id) = self.ids.get(word) {
            return Ok(Operand::Variable(*id));
        }

        let Some((owner, id)) = owner.and_then(|owner| Some((owner, *self.ids.get(owner)?))) else {
            return Err(format!("there is no variable {word}"));
        };
        let mut values = self.values[usize::from(id)].iter();
        let value = values.find(|(_, name)| *name == word);
        value
            .map(|(value, _)| Operand::Literal((*value).into()))
            .ok_or_else(|| format!("there is no variable {word}, and {owner} has no such value"))
    }

    /// Writes a condition.
    pub fn condition(&self, condition: &Condition) -> String {
        condition.describe(|operand, other| {
            let name = self.name(operand, Some(other));
            name.unwrap_or_else(|| "?".to_owned())
        })
    }

    /// Writes several conditions, of which one has to hold.
    pub fn conditions(&self, conditions: &[&Condition]) -> String {
        let is_single = conditions.len() == 1;
        let texts = conditions.iter().map(|condition| {
            let text = self.condition(condition);
            if is_single || condition.comparisons.len() == 1 {
                text
            } else {
                format!("({text})")
            }
        });
        texts.collect::<Vec<_>>().join(" or ")
    }

    /// Reads several conditions, of which one has to hold.
    pub fn read_conditions(&self, text: &str) -> Result<Vec<Condition>, String> {
        let words = tokens(text);
        let parts = words.split(|word| *word == "or");
        parts.map(|words| self.read_condition(words)).collect()
    }

    fn read_condition(&self, words: &[&str]) -> Result<Condition, String> {
        let plain: Vec<_> = words
            .iter()
            .copied()
            .filter(|word| !matches!(*word, "(" | ")"))
            .collect();

        let mut comparisons = Vec::new();
        for part in plain.split_inclusive(|word| is_join(word)) {
            let (words, join) = match part {
                [words @ .., "||"] => (words, Join::Or),
                [words @ .., "&&"] => (words, Join::And),
                words => (words, Join::Last),
            };
            comparisons.push(self.read_comparison(words, join)?);
        }
        if !matches!(comparisons.last(), Some(last) if last.join == Join::Last) {
            return Err("this test is incomplete".to_owned());
        }
        if comparisons.len() > 3 {
            return Err("a test has at most three comparisons".to_owned());
        }

        // The game goes from left to right, so brackets cannot stand just anywhere.
        let condition = Condition { comparisons };
        let meant = self.condition(&condition);
        let expected = shape(&tokens(&meant));
        let found = shape(words);
        let inner = found.strip_prefix(&["("]);
        let inner = inner.and_then(|words| words.strip_suffix(&[")"]));
        if found == expected || inner == Some(expected.as_slice()) {
            return Ok(condition);
        }
        Err(format!("the game can only test this as {meant}"))
    }

    /// Reads one comparison. A boolean can stand alone, or after an exclamation mark.
    fn read_comparison(&self, words: &[&str], join: Join) -> Result<Comparison, String> {
        let (left, relation, right) = match *words {
            [name] | ["!", name] => {
                let value = i32::from(words.len() == 1);
                (
                    self.boolean(name)?,
                    Relation::Equal,
                    Operand::Literal(value),
                )
            }
            [left, relation, right] => {
                let known = RELATIONS
                    .into_iter()
                    .find(|known| known.symbol() == relation);
                (
                    self.operand(left, Some(right))?,
                    known.ok_or_else(|| format!("{relation} does not compare anything"))?,
                    self.operand(right, Some(left))?,
                )
            }
            [_, _, _, other, ..] => return Err(format!("{other} does not join two tests")),
            _ => return Err("this test is incomplete".to_owned()),
        };
        Ok(Comparison {
            left,
            relation,
            right,
            join,
        })
    }

    /// Reads the name of a variable that is only true or false.
    fn boolean(&self, name: &str) -> Result<Operand, String> {
        let id = self.ids.get(name);
        let id = *id.ok_or_else(|| format!("there is no variable {name}"))?;
        let is_boolean = self.values[usize::from(id)]
            .get(&1)
            .is_some_and(|name| name == TRUE);
        if !is_boolean {
            return Err(format!(
                "{name} is not a boolean, so compare it with a value"
            ));
        }
        Ok(Operand::Variable(id))
    }
}

/// Returns the brackets and the joins of a condition, with one sign for each comparison.
fn shape<'word>(words: &[&'word str]) -> Vec<&'word str> {
    let is_kept = |word: &str| matches!(word, "(" | ")") || is_join(word);
    let parts = words.iter();
    let mut shape: Vec<_> = parts
        .map(|word| if is_kept(word) { word } else { "_" })
        .collect();
    shape.dedup_by(|next, last| *next == "_" && *last == "_");
    shape
}

fn is_join(word: &str) -> bool {
    matches!(word, "||" | "&&")
}

/// Reads a number that is written in the shortest way.
pub fn plain(text: &str) -> Option<i32> {
    let value: i32 = text.parse().ok()?;
    (value.to_string() == text).then_some(value)
}

/// Finds what stands in the open places of a form.
fn matches<'line>(form: &[String], words: &[&'line str]) -> Option<Vec<(String, &'line str)>> {
    if form.len() != words.len() {
        return None;
    }

    let mut found = Vec::new();
    for (part, word) in form.iter().zip(words) {
        if part.starts_with(['$', '#']) {
            if !word.starts_with(|first: char| first.is_ascii_alphanumeric() || first == '-') {
                return None;
            }
            found.push((part.clone(), *word));
        } else if part != word {
            return None;
        }
    }
    Some(found)
}

/// Reads bytes between quotation marks.
fn unescape(text: &str) -> Option<Vec<u8>> {
    let mut rest = text.trim().strip_prefix('"')?.strip_suffix('"')?;
    let mut bytes = Vec::new();
    while let Some(first) = rest.chars().next() {
        if let Some(digits) = rest.strip_prefix("\\x") {
            bytes.push(u8::from_str_radix(digits.get(..2)?, 16).ok()?);
            rest = &digits[2..];
            continue;
        }
        bytes.push(
            u8::try_from(first)
                .ok()
                .filter(|byte| byte.is_ascii() && *byte != b'\\')?,
        );
        rest = &rest[1..];
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use perihelion_script::VariableKind;

    use super::*;
    use crate::Variable;

    fn notation() -> Notation {
        let mut definitions = ["A", "B", "C"].map(|name| {
            Definition::new(Variable {
                label: name.to_owned(),
                kind: VariableKind::Number,
                value: 0,
            })
        });
        definitions[0].name = "JOB".to_owned();
        definitions[0].values.insert(2, "Done".to_owned());
        Notation::new(&definitions)
    }

    #[test]
    fn names_of_values_belong_to_their_variable() {
        let notation = notation();
        assert_eq!(notation.command(b"w,0,=,-3"), "JOB = Done");
        assert_eq!(notation.command(b"w,1,=,-3"), "B = 2");
        assert_eq!(notation.command(b"e,18,-3,1,0"), "Ship[B][JOB] = Done");
        assert_eq!(notation.command(b"w,0,=,0,+,-3"), "JOB += 2");

        assert_eq!(notation.read_command("JOB = Done").unwrap(), b"w,0,=,-3");
        assert_eq!(notation.read_command("A = 2").unwrap(), b"w,0,=,-3");
        assert!(notation.read_command("B = Done").is_err());
        assert!(notation.read_conditions("JOB != Done").is_ok());
        assert!(notation.read_conditions("B != Done").is_err());
    }

    #[test]
    fn booleans_stand_alone_in_tests() {
        let mut definitions = ["A", "B"].map(|name| {
            Definition::new(Variable {
                label: name.to_owned(),
                kind: VariableKind::Number,
                value: 0,
            })
        });
        definitions[0].values = [(0, "false"), (1, "true")]
            .map(|(value, name)| (value, name.to_owned()))
            .into();
        let notation = Notation::new(&definitions);

        for (long, short) in [
            ("A == 1", "A"),
            ("A == 0", "!A"),
            ("A != 1", "A != true"),
            ("A == 2", "A == 2"),
            ("A == B", "A == B"),
            ("B == 1", "B == 1"),
            ("A == 1 && (B == 1 || A == 0)", "A && (B == 1 || !A)"),
            ("(A == 0 && B == 1) or A == 1", "(!A && B == 1) or A"),
        ] {
            let conditions = notation.read_conditions(long).unwrap();
            assert_eq!(notation.read_conditions(short).unwrap(), conditions);
            let conditions: Vec<_> = conditions.iter().collect();
            assert_eq!(notation.conditions(&conditions), short);
        }
        for mistake in [
            "B",
            "!B",
            "!(A && B == 1)",
            "!A == 1",
            "A B",
            "A &&",
            "B == true",
        ] {
            assert!(notation.read_conditions(mistake).is_err(), "{mistake}");
        }

        assert_eq!(notation.command(b"w,0,=,-2"), "A = true");
        assert_eq!(notation.command(b"e,18,-1,1,0"), "Ship[B][A] = false");
        assert_eq!(notation.read_command("A = false").unwrap(), b"w,0,=,-1");
    }

    #[test]
    fn brackets_follow_the_order_of_the_game() {
        let notation = notation();
        let read = |text| notation.read_conditions(text);

        assert_eq!(
            read("(A == 1 && (B == 1 || C == 1)) or A < 2")
                .unwrap()
                .len(),
            2
        );
        assert!(read("(A == 1 && B == 1) || C == 1").is_err());
        assert!(read("A == 1 && B == 1 || C == 1").is_err());
        assert!(read("A == 1 &&").is_err());
    }

    #[test]
    fn earlier_spellings_are_understood() {
        let notation = notation();
        for (earlier, now) in [
            ("event 37: B, C, 0, 1", "no-op B, C, 0, 1"),
            ("ship picture", "cutscene 0 = flagship bridge"),
            ("B = native 1[C, 0]", "B = OwnShip[C]"),
            ("write native 1: 30, 9, C", "OwnShip[9] = 30, unused C"),
            ("write native 2: 1, 5, 0", "OwnShip[0]: order 1, place 5"),
            ("load area 3 if 0 == 0", "load area 3"),
            ("load area 3 if B == 0", "load area 3 if B == 0"),
            ("update unlocks 0, B, 14, 0", "B = is place 14 ahead"),
        ] {
            let code = notation.read_command(earlier).unwrap();
            assert_eq!(notation.command(&code), now);
            assert_eq!(notation.read_command(now).unwrap(), code);
        }
    }

    #[test]
    fn battle_effects_say_what_they_show() {
        let notation = notation();
        for (code, text) in [
            ("e,38,837,668,-1,-1", "end battle event"),
            (
                "e,38,837,1,0,2",
                "start battle event B at Party[JOB], variant C",
            ),
            ("e,38,839,1,2,-1", "show miss of weapon C at Party[B]"),
            ("e,38,839,1,2,-2", "show hit of weapon C on Party[B]"),
            ("e,38,840,1,2,0", "show damage C to Party[B] by weapon JOB"),
            ("e,38,688,1,2,-1", "show damage C to Party[B] by fighters"),
            ("e,38,2,1,0,-1", "battle effect C, B, JOB, 0"),
            ("e,38,-2,-2,-2,-2", "battle effect 1, 1, 1, 1"),
        ] {
            assert_eq!(notation.command(code.as_bytes()), text);
            assert_eq!(notation.read_command(text).unwrap(), code.as_bytes());
        }
    }

    #[test]
    fn odd_codes_survive() {
        let notation = notation();
        for code in [
            &b"f,00000,2,\x81\x68"[..],
            b"e,0,-011",
            b"e,37,2,-1",
            b"w,0,=,1,+,0",
            b"q",
        ] {
            let text = notation.command(code);
            assert_eq!(notation.read_command(&text).unwrap(), code, "{text}");
        }
    }
}
