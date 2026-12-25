use serde::{Serialize, de::DeserializeOwned};

use crate::Session;

/// What a question of the page led to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// There is an answer in JSON.
    Json,
    /// There is an answer in plain text.
    Text,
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
    /// Tells the page what it asks for by a path. Some paths need a question in JSON.
    pub fn answer(&mut self, path: &str, question: Option<&str>) -> Answer {
        match (path, question) {
            ("/groups", None) => Answer::json(&self.groups().collect::<Vec<_>>()),
            ("/revision", None) => Answer::json(&self.revision()),
            ("/do", Some(question)) => Answer::to(question, |request| {
                self.handle(request);
                Answer::json(&self.view())
            }),
            ("/state", Some(question)) => {
                Answer::to(question, |question| Answer::json(&self.state(&question)))
            }
            (path, None) => path
                .strip_prefix("/group/")
                .and_then(|group| group.parse().ok())
                .map_or_else(Answer::unknown, |group| Answer {
                    outcome: Outcome::Text,
                    body: self.listing(group),
                }),
            _ => Answer::unknown(),
        }
    }
}
