//! Serves the whole game to a web browser, which runs it by itself.

use std::{io, net::SocketAddr, sync::Arc};

use perihelion_debugger::page;
use perihelion_game::Card;
use perihelion_rom::Rom;
use perihelion_window::{Keeper, STATE_COUNT, Settings, Start};
use tiny_http::{Method, Request};

use crate::{
    files::Files,
    server::{HTML, JSON, Reply, TEXT, error, listen, read, reply},
};

/// What the debugger's page needs to show the game beside it.
const PLAYER: &str = include_str!("browser.html");
/// The page with nothing but the game.
const ALONE: &str = include_str!("alone.html");
/// What gives the game its files from this server, on both pages.
const HOST: &str = include_str!("host.js");
/// What starts the game on a page.
pub const PLAY: &str = include_str!("play.js");
/// The game, as `build.rs` prepared it.
pub const SCRIPT: &str = include_str!(concat!(env!("OUT_DIR"), "/player.js"));
/// What plays the sound of the game: a worker, and a worklet that gives it to the device.
pub const MIXER: &str = include_str!("mixer.js");
pub const SPEAKER: &str = include_str!("speaker.js");
/// The WebAssembly of the game, compressed with `zstd`, and what unpacks it on the page.
pub const PROGRAM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/player.wasm.zst"));
pub const UNPACKER: &str = include_str!("fzstd.js");

const JAVASCRIPT: &str = "text/javascript; charset=utf-8";
const BYTES: &str = "application/octet-stream";

/// Start of the paths of screenshots, before the name of the scene.
const SCREENSHOTS: &str = "/screenshot/";

/// Start of the paths of save states, before the number of the place.
const STATES: &str = "/state/";

/// Serves the page with the game, and keeps what it sends back, until the process ends.
pub fn serve(address: SocketAddr, rom: &Rom, mut files: Files, mut start: Start) -> io::Result<()> {
    let page = if start.is_alone {
        ALONE.to_owned()
    } else {
        page().replacen("<!-- player -->", PLAYER, 1)
    };

    listen(address, move |request| {
        match (request.method(), request.url()) {
            (Method::Get, "/") => reply(HTML, page.as_str()),
            (Method::Get, "/host.js") => reply(JAVASCRIPT, HOST),
            (Method::Get, "/play.js") => reply(JAVASCRIPT, PLAY),
            (Method::Get, "/player.js") => reply(JAVASCRIPT, SCRIPT),
            (Method::Get, "/mixer.js") => reply(JAVASCRIPT, MIXER),
            (Method::Get, "/speaker.js") => reply(JAVASCRIPT, SPEAKER),
            (Method::Get, "/player.wasm.zst") => reply(BYTES, PROGRAM),
            (Method::Get, "/fzstd.js") => reply(JAVASCRIPT, UNPACKER),
            (Method::Get, "/rom") => reply(BYTES, rom.image()),
            (Method::Get, "/save") => reply(BYTES, files.storage.card().bytes()),
            (Method::Get, "/save/more") => reply(BYTES, files.storage.card().more_bytes()),
            (Method::Get, "/states") => match states(&files) {
                Ok(file) => reply(BYTES, file),
                Err(problem) => error(500, &problem.to_string()),
            },
            (Method::Get, "/start") => match serde_json::to_string(&start) {
                Ok(start) => reply(JSON, start),
                Err(problem) => error(500, &problem.to_string()),
            },
            // Browsers ask before they send something with this method for a page of another site.
            (Method::Put, "/save") => kept(keep_card(request, &mut files)),
            (Method::Put, "/settings") => match read(request) {
                Ok(settings) => kept(keep_settings(&settings, &mut files, &mut start)),
                Err(reply) => reply,
            },
            (Method::Put, path) if path.starts_with(STATES) => {
                let place = place(path);
                kept(place.and_then(|place| keep_state(place, request, &files)))
            }
            (Method::Put, path) if path.starts_with(SCREENSHOTS) => {
                let scene = path[SCREENSHOTS.len()..].to_owned();
                match add_photo(&scene, request, &files) {
                    Ok(place) => reply(TEXT, place),
                    Err(problem) => error(500, &problem),
                }
            }
            _ => error(404, "not found"),
        }
    })
}

fn kept(result: Result<(), String>) -> Reply {
    match result {
        Ok(()) => reply(JSON, "null"),
        Err(problem) => error(500, &problem),
    }
}

/// Reads the number of a place for save states from a path.
fn place(path: &str) -> Result<usize, String> {
    path[STATES.len()..]
        .parse()
        .ok()
        .filter(|place| *place < STATE_COUNT)
        .ok_or_else(|| "there is no such place".to_owned())
}

/// Returns all save states in one piece, since some browsers and this server cannot handle many requests at once.
///
/// Each one comes after its length, which is zero if it does not exist.
fn states(files: &Files) -> io::Result<Vec<u8>> {
    let mut contents = Vec::new();
    for state in files.storage.states()? {
        let length = u32::try_from(state.len()).map_err(io::Error::other)?;
        contents.extend(length.to_le_bytes());
        contents.extend(state);
    }

    Ok(contents)
}

fn keep_state(place: usize, request: &mut Request, files: &Files) -> Result<(), String> {
    let mut file = Vec::new();
    let read = request.as_reader().read_to_end(&mut file);
    read.map_err(|problem| problem.to_string())?;

    let stored = files.storage.store_state(place, &file);
    stored.map_err(|problem| problem.to_string())
}

fn keep_card(request: &mut Request, files: &mut Files) -> Result<(), String> {
    let mut contents = Vec::new();
    let read = request.as_reader().read_to_end(&mut contents);
    read.map_err(|problem| problem.to_string())?;
    // The slots beside the card come after it.
    let (card, more) = contents
        .split_at_checked(Card::SIZE)
        .ok_or("this is smaller than a card")?;

    files.keep_card(&Arc::new(Card::from_bytes(card).with_more(more)))
}

/// Adds a screenshot to the others, and returns where it is.
fn add_photo(scene: &str, request: &mut Request, files: &Files) -> Result<String, String> {
    // It becomes a part of the name of a file.
    if !scene.bytes().all(|letter| letter.is_ascii_alphanumeric()) {
        return Err("this is not the name of a scene".to_owned());
    }

    let mut file = Vec::new();
    let read = request.as_reader().read_to_end(&mut file);
    read.map_err(|problem| problem.to_string())?;

    let added = files.album.add(scene, &file);
    added
        .map(|path| path.display().to_string())
        .map_err(|problem| problem.to_string())
}

fn keep_settings(settings: &str, files: &mut Files, start: &mut Start) -> Result<(), String> {
    let settings: Settings =
        serde_json::from_str(settings).map_err(|problem| problem.to_string())?;

    files.keep_settings(&settings)?;
    start.settings = settings;
    Ok(())
}
