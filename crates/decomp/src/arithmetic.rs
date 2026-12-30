//! Writes arithmetic that builds on itself as one line, and reads it again.

use perihelion_script::BinaryOp;

use crate::{
    notation::{Notation, OPERATORS, plain},
    tokens::tokens,
};

/// Something that is computed.
#[derive(Debug)]
enum Value<'line> {
    /// A variable or a number.
    Operand(&'line str),
    /// The same between brackets, which is stored on its own before anything is done with it.
    Stored(&'line str),
    /// A place in a table.
    Cell(&'line [&'line str]),
    /// The result of an operator.
    Result(Box<Self>, BinaryOp, Box<Self>),
}

impl Notation {
    /// Writes commands that compute one value step by step as a single line, if they do.
    ///
    /// Reading the line gives the same commands again.
    pub fn commands(&self, codes: &[Vec<u8>]) -> Option<String> {
        let (first, steps) = codes.split_first()?;
        if steps.is_empty() {
            return Some(self.command(first));
        }

        let code = str::from_utf8(steps.first()?).ok()?;
        let target = code.split(',').nth(1)?;
        let name = self.argument(target, None)?;
        let (mut text, mut last) = self.first_step(first, target, &name)?;
        for step in steps {
            let (left, op, right) = operation(step, target)?;
            let is_left = left == target;
            if is_left == (right == target) {
                return None;
            }

            let other = self.argument(if is_left { right } else { left }, None)?;
            if last.is_some_and(|last| needs_brackets(last, op, is_left)) {
                text = format!("({text})");
            }
            let symbol = op.symbol();
            text = if is_left {
                format!("{text} {symbol} {other}")
            } else {
                format!("{other} {symbol} {text}")
            };
            last = Some(op);
        }

        let text = format!("{name} = {text}");
        let again = self.read_commands(&text).ok()?;
        (again == codes).then_some(text)
    }

    /// Writes commands as a single line, if that is easier to read than one line for each.
    ///
    /// A plain number at the start stays in a line of its own, as it can have a name there.
    pub fn joined(&self, codes: &[Vec<u8>]) -> Option<String> {
        let first = str::from_utf8(codes.first()?).ok()?;
        let parts: Vec<_> = first.split(',').collect();
        let is_number = matches!(parts[..], ["w", _, "=", value] if value.starts_with('-'));
        if is_number && codes.len() > 1 {
            return None;
        }
        self.commands(codes)
    }

    /// Writes what the first step computes, with its operator if it has one.
    fn first_step(
        &self,
        code: &[u8],
        target: &str,
        name: &str,
    ) -> Option<(String, Option<BinaryOp>)> {
        if let Some((left, op, right)) = operation(code, target) {
            let [left, right] = [left, right].map(|side| self.argument(side, None));
            return Some((format!("{} {} {}", left?, op.symbol(), right?), Some(op)));
        }

        let parts: Vec<_> = str::from_utf8(code).ok()?.split(',').collect();
        if let ["w", stored, "=", value] = parts[..] {
            let value = self.argument(value, None)?;
            return (stored == target).then(|| (format!("({value})"), None));
        }

        let text = self.command(code);
        let cell = text.strip_prefix(name)?.strip_prefix(" = ")?;
        let is_cell =
            matches!(cell_length(&tokens(cell)), Some(length) if length == tokens(cell).len());
        is_cell.then(|| (cell.to_owned(), None))
    }

    /// Reads a line, which can hold several commands that compute one value.
    pub fn read_commands(&self, text: &str) -> Result<Vec<Vec<u8>>, String> {
        let single = self.read_command(text);
        let words = tokens(text);
        let [target, "=", value @ ..] = words.as_slice() else {
            return Ok(vec![single?]);
        };
        let is_computed = value
            .iter()
            .any(|word| *word == "(" || operator(word).is_some());
        if single.is_ok() || !is_computed {
            return Ok(vec![single?]);
        }

        let mut rest = value;
        let value = read_sum(&mut rest)?;
        if let Some(word) = rest.first() {
            return Err(format!("{word} does not belong here"));
        }
        let mut codes = Vec::new();
        self.add_steps(target, &value, &mut codes)?;
        Ok(codes)
    }

    /// Adds the commands that compute a value.
    fn add_steps(
        &self,
        target: &str,
        value: &Value,
        codes: &mut Vec<Vec<u8>>,
    ) -> Result<(), String> {
        let id = self.operand(target, None)?;
        let encoded = |word: &str| Ok::<_, String>(self.operand(word, None)?.encoded().to_string());
        let stored = id.encoded().to_string();

        let (left, op, right) = match value {
            Value::Operand(word) | Value::Stored(word) => {
                codes.push(format!("w,{stored},=,{}", encoded(word)?).into_bytes());
                return Ok(());
            }
            Value::Cell(words) => {
                codes.push(self.read_command(&format!("{target} = {}", words.concat()))?);
                return Ok(());
            }
            Value::Result(left, op, right) => (left, op, right),
        };

        // What is computed first ends up in the variable itself, so the other side has to be simple.
        let other = |word: &str| {
            let other = encoded(word)?;
            if other == stored {
                return Err(format!(
                    "{target} has another value by the time it is used here"
                ));
            }
            Ok(other)
        };
        let [left, right] = match (&**left, &**right) {
            (Value::Operand(left), Value::Operand(right)) => [encoded(left)?, encoded(right)?],
            (value, Value::Operand(right)) => {
                self.add_steps(target, value, codes)?;
                [stored.clone(), other(right)?]
            }
            (Value::Operand(left), value) => {
                self.add_steps(target, value, codes)?;
                [other(left)?, stored.clone()]
            }
            _ => return Err("the game needs another variable to compute this".to_owned()),
        };
        let symbol = if *op == BinaryOp::Percent {
            "@"
        } else {
            op.symbol()
        };
        codes.push(format!("w,{stored},=,{left},{symbol},{right}").into_bytes());
        Ok(())
    }
}

/// Splits a command that stores the result of an operator in a variable.
fn operation<'code>(code: &'code [u8], target: &str) -> Option<(&'code str, BinaryOp, &'code str)> {
    let parts: Vec<_> = str::from_utf8(code).ok()?.split(',').collect();
    let ["w", stored, "=", left, symbol, right] = parts[..] else {
        return None;
    };
    let is_variable = plain(target).is_some_and(|id| id >= 0);
    if stored != target || !is_variable {
        return None;
    }
    let symbol = if symbol == "@" { "percent" } else { symbol };
    Some((left, operator(symbol)?, right))
}

fn operator(word: &str) -> Option<BinaryOp> {
    OPERATORS.into_iter().find(|op| op.symbol() == word)
}

/// Tells how tightly an operator binds.
const fn rank(op: BinaryOp) -> u8 {
    match op {
        BinaryOp::Percent => 0,
        BinaryOp::Add | BinaryOp::Subtract => 1,
        BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder => 2,
    }
}

/// Tells whether the result of one operator needs brackets as a side of the next one.
///
/// Every step is rounded, and has a result of at least 0. Brackets also show where that matters.
fn needs_brackets(inner: BinaryOp, outer: BinaryOp, is_left: bool) -> bool {
    use BinaryOp::{Add, Multiply, Percent, Subtract};

    if outer == Percent || inner == Percent {
        return true;
    }
    if rank(inner) != rank(outer) {
        return rank(inner) < rank(outer);
    }
    !is_left
        || !matches!(
            (inner, outer),
            (Add, _) | (Multiply, _) | (Subtract, Subtract)
        )
}

/// Reads operators that bind loosely, and what they join.
fn read_sum<'line>(rest: &mut &'line [&'line str]) -> Result<Value<'line>, String> {
    read_operators(rest, 0)
}

fn read_operators<'line>(
    rest: &mut &'line [&'line str],
    lowest: u8,
) -> Result<Value<'line>, String> {
    let mut left = read_value(rest)?;
    while let Some(op) = rest.first().and_then(|word| operator(word)) {
        if rank(op) < lowest {
            break;
        }
        *rest = &rest[1..];
        let right = read_operators(rest, rank(op) + 1)?;
        left = Value::Result(Box::new(left), op, Box::new(right));
    }
    Ok(left)
}

fn read_value<'line>(rest: &mut &'line [&'line str]) -> Result<Value<'line>, String> {
    let words = *rest;
    let (first, after) = words
        .split_first()
        .ok_or("this computation is incomplete")?;
    if *first == "(" {
        *rest = after;
        let value = read_sum(rest)?;
        *rest = rest
            .strip_prefix(&[")"])
            .ok_or("a closing bracket is missing")?;
        return Ok(match value {
            Value::Operand(word) => Value::Stored(word),
            value => value,
        });
    }

    if let Some(length) = cell_length(words) {
        let (cell, after) = words.split_at(length);
        *rest = after;
        return Ok(Value::Cell(cell));
    }
    if !first.starts_with(|first: char| first.is_ascii_alphanumeric()) {
        return Err(format!("{first} is neither a variable nor a number"));
    }
    *rest = after;
    Ok(Value::Operand(first))
}

/// Counts the words of a place in a table, as in Ship[1][HOLD], if the words start with one.
fn cell_length(words: &[&str]) -> Option<usize> {
    let mut length = 1;
    while let Some(["[", _, "]"]) = words.get(length..length + 3) {
        length += 3;
    }
    (length > 1).then_some(length)
}

#[cfg(test)]
mod tests {
    use perihelion_script::VariableKind;

    use super::*;
    use crate::{Variable, variables::Definition};

    fn notation() -> Notation {
        let definitions = ["A", "B", "C"].map(|name| {
            Definition::new(Variable {
                label: name.to_owned(),
                kind: VariableKind::Number,
                value: 0,
            })
        });
        Notation::new(&definitions)
    }

    fn codes(codes: &str) -> Vec<Vec<u8>> {
        codes.split(' ').map(|code| code.into()).collect()
    }

    #[test]
    fn steps_become_one_line() {
        let notation = notation();
        for (steps, text) in [
            ("w,0,=,1,+,-2 w,0,=,0,/,-6", "A = (B + 1) / 5"),
            ("w,0,=,0,+,-2 w,0,=,0,*,1", "A = (A + 1) * B"),
            ("w,0,=,1,*,2 w,0,=,0,+,-4", "A = B * C + 3"),
            ("w,0,=,1,/,-11 w,0,=,0,*,-11", "A = (B / 10) * 10"),
            ("w,0,=,1,-,2 w,0,=,0,+,-2", "A = (B - C) + 1"),
            ("w,0,=,1,+,2 w,0,=,1,-,0", "A = B - (B + C)"),
            ("w,0,=,1,/,2 w,0,=,1,@,0", "A = B percent (B / C)"),
            ("w,0,=,1 w,0,=,0,+,-2", "A = (B) + 1"),
            ("e,17,0,1,2 w,0,=,0,%,-4", "A = Ship[B][C] % 3"),
            ("e,17,0,0,2 w,0,=,1,-,0", "A = B - Ship[A][C]"),
        ] {
            let steps = codes(steps);
            let written = notation.commands(&steps);
            assert_eq!(written.as_deref(), Some(text));
            assert_eq!(notation.read_commands(text).unwrap(), steps, "{text}");
        }
    }

    #[test]
    fn other_commands_stay_apart() {
        let notation = notation();
        for steps in [
            "w,0,=,1,+,-2 w,1,=,1,+,-2",
            "w,0,=,1,+,-2 w,0,=,0,*,0",
            "w,0,=,1,+,-2 w,0,=,1,*,2",
            "w,0,=,1,+,-2 w,0,=,0",
            "w,0,=,-2 w,0,=,0,-,1",
        ] {
            assert_eq!(notation.joined(&codes(steps)), None, "{steps}");
        }
    }

    #[test]
    fn computations_have_to_fit_into_one_variable() {
        let notation = notation();
        for mistake in [
            "A = (B + 1) * (C + 1)",
            "A = (B + 1) * A",
            "A = (B + 1",
            "A = B + 1)",
            "A = B + 1 +",
            "A = (B + D) * 2",
        ] {
            assert!(notation.read_commands(mistake).is_err(), "{mistake}");
        }
    }
}
