//! The game without its debugger, as files for any web server.

use std::{fs, io, path::Path};

use crate::browser::{MIXER, PLAY, PROGRAM, SCRIPT, SPEAKER, UNPACKER};

/// The page itself. It asks the player for the ROM, and keeps everything in the browser.
const PAGE: &str = include_str!("site.html");

/// Writes the files to a directory, which is created if it does not exist.
pub fn write(directory: &Path) -> io::Result<()> {
    let files = [
        ("index.html", PAGE.as_bytes()),
        ("play.js", PLAY.as_bytes()),
        ("player.js", SCRIPT.as_bytes()),
        ("player.wasm.zst", PROGRAM),
        ("fzstd.js", UNPACKER.as_bytes()),
        ("mixer.js", MIXER.as_bytes()),
        ("speaker.js", SPEAKER.as_bytes()),
    ];

    fs::create_dir_all(directory)?;
    for (name, contents) in files {
        fs::write(directory.join(name), contents)?;
    }
    Ok(())
}
