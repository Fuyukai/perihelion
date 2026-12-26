use thiserror::Error;

/// An error raised while translating between a script file and its source.
#[derive(Debug, Error)]
pub enum DecompError {
    /// The script file has something that the source has no place for.
    #[error("the script file has {0}, which the source cannot express")]
    Unsupported(&'static str),
    /// The source does not give the script file again that it was made of.
    #[error("the source of this script file gives another file, from offset {0:#x} on")]
    Inexact(usize),
    /// The script file ends before the data that it describes.
    #[error("the script file is truncated")]
    Truncated,
    /// A line of the source has a mistake.
    #[error("{path}:{line}: {message}")]
    Source {
        /** File. */
        path: String,
        /** Line, starting at one. */
        line: usize,
        /** What is wrong. */
        message: String,
    },
    /// The source as a whole has a mistake.
    #[error("{0}")]
    Incomplete(String),
}
