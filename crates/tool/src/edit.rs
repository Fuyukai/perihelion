//! A page to read the source of the scripts, and to name and comment things in it.
//!
//! The page only reads files. It changes them with the other commands of this program, which it
//! shows, so that everything it does can be done without it.

use std::{
    env,
    error::Error,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Write},
    net::SocketAddr,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use clap::Args;
use perihelion_decomp::read_sources;
use perihelion_rom::Rom;
use perihelion_script::{HIGHLIGHTING, HIGHLIGHTING_PLACE};
use serde::{Deserialize, Serialize};
use tiny_http::{Header, Method, Request, Response, Server};

const PAGE: &str = include_str!("edit.html");
const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json";

type Reply = Response<io::Cursor<Vec<u8>>>;

/// Where the source is, and where the page can be opened.
#[derive(Debug, Args)]
pub struct Edit {
    /// Directory with the files.
    directory: PathBuf,
    /// Address at which the page can be opened.
    #[arg(long, default_value = "127.0.0.1:7271")]
    address: SocketAddr,
}

/// How the page's commands are run.
struct Runner {
    program: PathBuf,
    rom: PathBuf,
}

/// A change that the page asks for, which is one of the commands.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Change {
    Rename {
        name: String,
        new: Option<String>,
        value: Option<u16>,
    },
    Boolean {
        name: String,
        is_boolean: bool,
    },
    Describe {
        name: String,
        about: String,
    },
    Comment {
        script: String,
        line: usize,
        text: String,
        expect: String,
    },
    Label {
        script: String,
        segment: u16,
        label: Option<String>,
    },
    LabelExits,
    Tidy,
    Compile,
}

/// What came of a command.
#[derive(Debug, Serialize)]
struct Outcome {
    /// The command as it would be typed in the directory.
    command: String,
    is_done: bool,
    output: String,
}

impl Change {
    /// Returns the words of the command after the name of the program. In a batch, it has no directory.
    fn words(self, directory: Option<&str>) -> Vec<String> {
        let (options, action, rest) = match self {
            Self::Rename { name, new, value } => {
                let options = value.map(|value| format!("--value={value}"));
                let rest = [name].into_iter().chain(new).collect();
                (options, "rename", rest)
            }
            Self::Boolean { name, is_boolean } => {
                let options = (!is_boolean).then(|| "--remove".to_owned());
                (options, "boolean", vec![name])
            }
            Self::Describe { name, about } => (None, "describe", vec![name, about]),
            Self::Comment {
                script,
                line,
                text,
                expect,
            } => {
                let options = Some(format!("--expect={expect}"));
                (options, "comment", vec![script, line.to_string(), text])
            }
            Self::Label {
                script,
                segment,
                label,
            } => {
                let rest = [script, segment.to_string()].into_iter().chain(label);
                (None, "label", rest.collect())
            }
            Self::LabelExits => (None, "label-exits", Vec::new()),
            Self::Tidy => (None, "tidy", Vec::new()),
            Self::Compile => (None, "compile", Vec::new()),
        };

        // Nothing after the two dashes is taken for an option.
        let start = [action.to_owned()].into_iter().chain(options);
        let end = ["--"].into_iter().chain(directory).map(str::to_owned);
        start.chain(end).chain(rest).collect()
    }
}

impl Edit {
    /// Serves the page until the process ends.
    pub fn serve(self, rom: &Path) -> Result<(), Box<dyn Error>> {
        read_sources(&self.directory)?;
        Rom::open(rom).map_err(|problem| format!("{}: {problem}", rom.display()))?;

        // Commands run in another directory, and the program can be built again meanwhile.
        let runner = Runner {
            program: env::current_exe()?,
            rom: rom.canonicalize()?,
        };
        let server = Server::http(self.address).map_err(io::Error::other)?;
        println!("The editor is at http://{}/", self.address);

        for mut request in server.incoming_requests() {
            let reply = self
                .answer(&mut request, &runner)
                .unwrap_or_else(|problem| reply(JSON, problem.to_string()).with_status_code(400));
            // The page may have gone away, which does not matter.
            let _ = request.respond(reply);
        }
        Ok(())
    }

    fn answer(&self, request: &mut Request, runner: &Runner) -> Result<Reply, Box<dyn Error>> {
        // Another site could give its own name to this address, but not change what the browser asks for.
        let host = header(request, "Host").unwrap_or_default();
        let known = [
            self.address.to_string(),
            format!("localhost:{}", self.address.port()),
        ];
        if !known.contains(&host) {
            return Err(format!("open http://{}/", self.address).into());
        }

        match (request.method(), request.url()) {
            (Method::Get, "/") => {
                let page = PAGE.replacen(HIGHLIGHTING_PLACE, HIGHLIGHTING, 1);
                Ok(reply(HTML, page))
            }
            (Method::Get, "/sources") => {
                let sources = read_sources(&self.directory)?;
                Ok(reply(JSON, serde_json::to_vec(&sources)?))
            }
            (Method::Get, "/stamp") => {
                let mut hasher = DefaultHasher::new();
                read_sources(&self.directory)?.hash(&mut hasher);
                Ok(reply(JSON, format!("\"{:x}\"", hasher.finish())))
            }
            // Browsers ask before they send this type for a page of another site.
            (Method::Post, "/run") if header(request, "Content-Type").as_deref() == Some(JSON) => {
                let mut body = String::new();
                request.as_reader().read_to_string(&mut body)?;
                let outcome = self.run(serde_json::from_str(&body)?, runner)?;
                Ok(reply(JSON, serde_json::to_vec(&outcome)?))
            }
            _ => Ok(reply(HTML, "There is no such page.").with_status_code(404)),
        }
    }

    /// Runs a command of this program, which is a batch if there are several changes.
    fn run(&self, changes: Vec<Change>, runner: &Runner) -> Result<Outcome, Box<dyn Error>> {
        let mut changes = changes;
        let (words, lines) = if changes.len() == 1 {
            (changes.remove(0).words(Some(".")), String::new())
        } else {
            let lines = changes
                .into_iter()
                .map(|change| shown(&change.words(None)) + "\n");
            (["batch", "."].map(str::to_owned).to_vec(), lines.collect())
        };

        let mut child = Command::new(&runner.program)
            .current_dir(&self.directory)
            .arg("--rom")
            .arg(&runner.rom)
            .args(&words)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        // A program that has failed already does not read this, and says why.
        if let Some(mut input) = child.stdin.take() {
            let _ = input.write_all(lines.as_bytes());
        }

        let output = child.wait_with_output()?;
        let text = [output.stdout, output.stderr].concat();
        let input = if lines.is_empty() {
            String::new()
        } else {
            format!(" <<'END'\n{lines}END")
        };
        Ok(Outcome {
            command: format!("perihelion-tool {}{input}", shown(&words)),
            is_done: output.status.success(),
            output: String::from_utf8_lossy(&text).trim().to_owned(),
        })
    }
}

fn header(request: &Request, name: &'static str) -> Option<String> {
    let mut headers = request.headers().iter();
    let header = headers.find(|header| header.field.equiv(name))?;
    Some(header.value.as_str().to_owned())
}

fn reply(kind: &str, body: impl Into<Vec<u8>>) -> Reply {
    let response = Response::from_data(body);
    match Header::from_bytes("Content-Type", kind) {
        Ok(header) => response.with_header(header),
        Err(()) => response,
    }
}

/// Writes the words of a command as a shell takes them.
fn shown(words: &[String]) -> String {
    let words: Vec<_> = words.iter().map(|word| quote(word)).collect();
    words.join(" ")
}

/// Writes a word as a shell takes it.
fn quote(word: &str) -> String {
    let is_plain =
        |character: char| character.is_ascii_alphanumeric() || "-_./=".contains(character);
    if !word.is_empty() && word.chars().all(is_plain) {
        return word.to_owned();
    }
    format!("'{}'", word.replace('\'', "'\\''"))
}
