use serde::{Serialize, de::DeserializeOwned};

use crate::Session;

/// What a question of the page led to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// There is an answer in JSON.
    Json,
    /// The question makes no sense, and the answer says why.
    Refused,
    /// There is nothing with that name.
    Unknown,
}

/// The answer to a question of the page.
#[derive(Debug)]
pub struct Answer {
    /// What kind of answer it is.
    pub outcome: Outcome,
    /// The answer itself.
    pub body: String,
}

impl Answer {
    fn json(value: &impl Serialize) -> Self {
        match serde_json::to_string(value) {
            Ok(body) => Self {
                outcome: Outcome::Json,
                body,
            },
            Err(problem) => Self::refused(&problem),
        }
    }

    fn refused(problem: &serde_json::Error) -> Self {
        Self {
            outcome: Outcome::Refused,
            body: problem.to_string(),
        }
    }

    fn found(value: Option<impl Serialize>) -> Self {
        value.map_or_else(Self::unknown, |value| Self::json(&value))
    }

    fn unknown() -> Self {
        Self {
            outcome: Outcome::Unknown,
            body: "not found".to_owned(),
        }
    }

    /// Answers a question in JSON, if it can be understood.
    fn to<Question: DeserializeOwned>(
        question: &str,
        answer: impl FnOnce(Question) -> Self,
    ) -> Self {
        match serde_json::from_str(question) {
            Ok(question) => answer(question),
            Err(problem) => Self::refused(&problem),
        }
    }
}

impl Session {
    /// Shows a model or a picture from the ROM, by its kind and the name of its file.
    fn show(&self, path: &str) -> Answer {
        let words: Vec<_> = path.split('/').skip(1).collect();
        match words[..] {
            ["model", file] => Answer::found(self.exhibit(file)),
            ["motion", file, motion] => {
                let motion = motion.parse().ok();
                Answer::found(motion.and_then(|motion| self.performance(file, motion)))
            }
            ["texture", file] => Answer::found(self.sheet(file)),
            ["sprites", file] => Answer::found(self.sprites(file)),
            ["background", file] => Answer::found(self.background(file)),
            _ => Answer::unknown(),
        }
    }

    /// Tells the page what it asks for by a path. Some paths need a question in JSON.
    pub fn answer(&mut self, path: &str, question: Option<&str>) -> Answer {
        match (path, question) {
            ("/groups", None) => Answer::json(&self.groups().collect::<Vec<_>>()),
            ("/notes", None) => Answer::json(&self.notes()),
            ("/gallery", None) => Answer::json(&self.gallery()),
            ("/progress", None) => Answer::json(&self.progress()),
            ("/do", Some(question)) => Answer::to(question, |request| {
                self.handle(request);
                Answer::json(&self.view())
            }),
            ("/state", Some(question)) => {
                Answer::to(question, |question| Answer::json(&self.state(&question)))
            }
            ("/target", Some(question)) => {
                Answer::to(question, |target| Answer::found(self.editor(target)))
            }
            (path, None) => {
                let numbered = |start| path.strip_prefix(start)?.parse().ok();

                if let Some(group) = numbered("/group/") {
                    Answer::found(self.script(group))
                } else if let Some(variable) = numbered("/variable/") {
                    Answer::found(self.uses(variable))
                } else {
                    self.show(path)
                }
            }
            _ => Answer::unknown(),
        }
    }
}
