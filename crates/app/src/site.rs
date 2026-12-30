//! The game without its debugger, as files for any web server.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::Path,
};

use crate::browser::{MIXER, PLAY, PROGRAM, SCRIPT, SPEAKER, UNPACKER};

/// The page itself. It asks the player for the ROM, and keeps everything in the browser.
const PAGE: &str = include_str!("site.html");
/// Stands for the version in the page.
const VERSION: &str = "<!-- version -->";

/// Writes the files to a directory, which is created if it does not exist.
///
/// They name each other together with their build, so that browsers never mix two of them.
pub fn write(directory: &Path) -> io::Result<()> {
    let scripts = [
        ("play.js", PLAY),
        ("player.js", SCRIPT),
        ("fzstd.js", UNPACKER),
        ("mixer.js", MIXER),
        ("speaker.js", SPEAKER),
    ];
    let program = "player.wasm.zst";

    let mut hasher = DefaultHasher::new();
    (PAGE, scripts, PROGRAM).hash(&mut hasher);
    let build = format!("{:08x}", hasher.finish() >> 32);
    let address = |text: &str| {
        let names = scripts.iter().map(|(name, _)| *name).chain([program]);
        names.fold(text.to_owned(), |text, name| {
            text.replace(&format!("'./{name}'"), &format!("'./{name}?{build}'"))
        })
    };

    fs::create_dir_all(directory)?;
    fs::write(directory.join(program), PROGRAM)?;
    for (name, script) in scripts {
        fs::write(directory.join(name), address(script))?;
    }

    let version = format!("Version {}, build {build}", env!("CARGO_PKG_VERSION"));
    let page = address(PAGE).replace(VERSION, &version);
    fs::write(directory.join("index.html"), page)
}
