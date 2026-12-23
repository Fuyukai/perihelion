//! Runs the game, with its debugger on a local web page.

mod names;

use std::{error::Error, net::SocketAddr, path::PathBuf, sync::Arc};

use clap::Parser;
use perihelion_debugger::{Session, serve};
use perihelion_game::GameData;
use perihelion_rom::Rom;
use perihelion_script::Phrasing;

#[derive(Debug, Parser)]
#[command(about)]
struct Arguments {
    /// Path to the ROM image.
    #[arg(long, env = "PERIHELION_ROM")]
    rom: PathBuf,
    /// Directory with translated names, in `script-group-names-en.txt` and `scene_names.json`.
    #[arg(long, env = "PERIHELION_NAMES")]
    names: Option<PathBuf>,
    /// Address at which the debugger can be opened.
    #[arg(long, default_value = "127.0.0.1:7270")]
    address: SocketAddr,
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse();
    let data = GameData::load(Rom::open(&arguments.rom)?)?;

    let mut labels = data.script.labels().clone();
    if let Some(directory) = &arguments.names {
        names::translate(&mut labels, directory)?;
    }

    let phrasing = Phrasing {
        variables: data.variables.clone(),
        speakers: data.speakers.clone(),
        labels,
    };
    let mut session = Session::new(Arc::new(data), phrasing);

    println!("The debugger is at http://{}/", arguments.address);
    serve(&mut session, arguments.address)?;

    Ok(())
}
