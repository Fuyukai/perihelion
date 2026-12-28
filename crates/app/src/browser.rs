//! Serves the whole game to a web browser, which runs it by itself.

use std::{io, net::SocketAddr, sync::Arc};

use perihelion_debugger::page;
use perihelion_game::Card;
use perihelion_rom::Rom;
use perihelion_window::{Keeper, Settings, Start};
use tiny_http::{Method, Request};

use crate::{
    files::Files,
    server::{HTML, JSON, Reply, TEXT, error, listen, read, reply},
};

/// What the debugger's page needs to show the game beside it.
const PLAYER: &str = include_str!("browser.html");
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

/// Serves the page with the game, and keeps what it sends back, until the process ends.
pub fn serve(address: SocketAddr, rom: &Rom, mut files: Files, mut start: Start) -> io::Result<()> {
    let page = page().replacen("<!-- player -->", PLAYER, 1);

    listen(address, move |request| {
        match (request.method(), request.url()) {
            (Method::Get, "/") => reply(HTML, page.as_str()),
            (Method::Get, "/play.js") => reply(JAVASCRIPT, PLAY),
            (Method::Get, "/player.js") => reply(JAVASCRIPT, SCRIPT),
            (Method::Get, "/mixer.js") => reply(JAVASCRIPT, MIXER),
            (Method::Get, "/speaker.js") => reply(JAVASCRIPT, SPEAKER),
            (Method::Get, "/player.wasm.zst") => reply(BYTES, PROGRAM),
            (Method::Get, "/fzstd.js") => reply(JAVASCRIPT, UNPACKER),
            (Method::Get, "/rom") => reply(BYTES, rom.image()),
            (Method::Get, "/save") => reply(BYTES, files.storage.card().bytes()),
            (Method::Get, "/save/more") => reply(BYTES, files.storage.card().more_bytes()),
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
