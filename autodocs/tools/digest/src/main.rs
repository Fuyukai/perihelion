//! Plays every scene that runs, and prints a digest of its pictures and sounds, and one of its state.
//!
//! Two versions of the program that behave alike print the same digests. That of the state also
//! changes when something is added to the state. They do not depend on the machine, so WebAssembly has to give
//! the same ones.

mod starts;

use std::{
    error::Error,
    hash::{DefaultHasher, Hash, Hasher},
    thread,
    time::{Duration, Instant},
};

use perihelion_game::{Game, GameData};
use perihelion_view::{GameView, Renderer};

use starts::{PASSES, input, load, starts};

/// Passes between two looks at the whole state, which take long.
const STATE_INTERVAL: usize = 20;

/// A hasher to which lengths look the same on every machine.
#[derive(Default)]
struct Digest(DefaultHasher);

impl Hasher for Digest {
    fn finish(&self) -> u64 {
        self.0.finish()
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.write(bytes);
    }

    fn write_usize(&mut self, number: usize) {
        self.0.write_u64(number as u64);
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let (data, card) = load()?;

    let starts = starts(&data, &card);
    // WebAssembly has no threads.
    if cfg!(target_family = "wasm") {
        for game in starts {
            println!("{}", play(&data, game));
        }
        return Ok(());
    }

    let lines: Vec<_> = thread::scope(|scope| {
        let runs: Vec<_> = starts
            .into_iter()
            .map(|game| scope.spawn(|| play(&data, game)))
            .collect();
        runs.into_iter().map(|run| run.join()).collect()
    });
    for line in lines {
        println!("{}", line.map_err(|_| "a scene could not be played")?);
    }

    Ok(())
}

/// Plays a scene until it ends or has had enough passes, with touches all over the screen.
fn play(data: &GameData, mut game: Game) -> String {
    let scene = game.scene();
    let mut view = GameView::new(data).expect("the pictures are in the ROM");
    let mut digest = Digest::default();
    let mut state = Digest::default();
    let mut drawing = Duration::ZERO;
    let mut passes = 0;

    while passes < PASSES && game.scene() == scene {
        let layer = (passes + 1) % 2;
        game.pass(data, input(passes), layer == 0);
        format!("{:?}", game.world.sounds.take()).hash(&mut digest);

        let start = Instant::now();
        let stepped = view.step(data, &game, layer, Renderer::Software);
        let screen = view.frame(layer).filter(|_| matches!(stepped, Ok(true)));
        drawing += start.elapsed();
        match stepped {
            Ok(_) => {
                let colours = screen.into_iter().flat_map(|screen| screen.drawn());
                colours.for_each(|colour| colour.hash(&mut digest));
            }
            Err(problem) => problem.to_string().hash(&mut digest),
        }
        if passes % STATE_INTERVAL == 0 {
            format!("{:?}{:?}", game.script, game.world).hash(&mut state);
        }
        passes += 1;
    }

    let time = drawing.as_secs_f64() * 1000.0 / passes.max(1) as f64;
    let [digest, state] = [digest, state].map(|hasher| hasher.finish());
    format!("{scene} {passes} {digest:016x} | {state:016x}, {time:.2} ms")
}
