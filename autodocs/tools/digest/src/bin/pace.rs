//! Measures how long each scene takes: a frame of the game with its history, taking in what it shows, and a moment after it
//! as triangles for the graphics card.
//!
//! More arguments name the scenes to measure, if not all. The word `software` also draws the moment without a graphics card.
//! With `paced` the frames come as often as in the window, so the processor rests in between and may slow down.

#[path = "../battles.rs"]
mod battles;
#[path = "../starts.rs"]
mod starts;

use std::{
    env,
    error::Error,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use perihelion_debugger::{Request, Session};
use perihelion_game::{Dice, Game, GameData, Input};
use perihelion_script::{Phrasing, Scene};
use perihelion_view::{GameView, Renderer};

use battles::{battles, fight};
use starts::{PASSES, input, load, starts};

const HALF: i32 = 2048;
/// Time from one frame of the DS to the next.
const FRAME: Duration = Duration::from_nanos(16_715_114);
/// Words that are not names of scenes.
const OPTIONS: [&str; 2] = ["software", "paced"];

/// What to measure beside the usual, and how.
#[derive(Clone, Copy)]
struct Options {
    is_software: bool,
    is_paced: bool,
}

fn main() -> Result<(), Box<dyn Error>> {
    let (data, card) = load()?;
    let data = Arc::new(data);

    println!(
        "milliseconds  frame: mean     most    step: mean     most    mesh: mean     most    corners"
    );
    let words: Vec<_> = env::args().skip(3).collect();
    let [is_software, is_paced] = OPTIONS.map(|option| words.iter().any(|word| word == option));
    let options = Options {
        is_software,
        is_paced,
    };
    let names: Vec<_> = words
        .iter()
        .filter(|word| !OPTIONS.contains(&word.as_str()))
        .collect();
    // The battle among those starts ends in a script that never does.
    let scenes = starts(&data, &card).into_iter();
    let scenes = scenes.filter(|game| game.scene() != Scene::Game);
    let scenes = scenes.map(|game| (game, input as fn(usize) -> Input));
    let title = Game::at_title(&data, card, Dice { state: 1 });
    let battles = battles(&data, title).into_iter();
    for (game, input) in scenes.chain(battles.map(|game| (game, fight as fn(usize) -> Input))) {
        let scene = game.scene().to_string();
        if !names.is_empty() && !names.contains(&&scene) {
            continue;
        }
        play(&data, game, input, options)?;
    }
    Ok(())
}

/// Plays a scene, and prints its times.
fn play(
    data: &Arc<GameData>,
    game: Game,
    input: fn(usize) -> Input,
    options: Options,
) -> Result<(), Box<dyn Error>> {
    let scene = game.scene();
    let phrasing = Phrasing::new(&data.script, data.variables.clone(), data.speakers.clone())?;
    let mut session = Session::new(Arc::clone(data), phrasing, game);
    session.handle(Request::Play);
    let mut view = GameView::new(data)?;
    let mut times = [const { Vec::new() }; 4];
    let mut corners = 0;

    let mut due = Instant::now();
    for passes in 0..PASSES {
        if session.shown().scene() != scene {
            break;
        }
        if options.is_paced {
            thread::sleep(due.saturating_duration_since(Instant::now()));
            due += FRAME;
        }

        let mut measure = |column: usize, act: &mut dyn FnMut()| {
            let start = Instant::now();
            act();
            times[column].push(start.elapsed().as_secs_f64() * 1000.0);
        };

        let mut layers: &[usize] = &[];
        measure(0, &mut || {
            layers = session.frame(input(passes));
            session.take_sounds();
        });
        let mut outcome = Ok(false);
        measure(1, &mut || {
            for &layer in layers.iter().rev() {
                outcome = view.step(data, session.shown(), layer, Renderer::Hardware);
            }
        });
        outcome?;
        measure(2, &mut || {
            let moments = view.moments([HALF; 2], [None; 2]);
            let meshes = moments.iter().flatten().flat_map(|moment| &moment.mesh);
            corners += meshes.map(|mesh| mesh.corners.len()).sum::<usize>();
        });
        if options.is_software {
            measure(3, &mut || {
                view.between([HALF; 2], [None; 2]);
            });
        }
    }

    let count = times[0].len().max(1);
    let columns = times.iter().filter(|times| !times.is_empty()).map(|times| {
        let most = times.iter().copied().fold(0.0, f64::max);
        let mean = times.iter().sum::<f64>() / count as f64;
        format!("{mean:>12.2} {most:>8.1}")
    });
    let columns: String = columns.collect();
    println!("{scene:<10} {columns} {:>10}", corners / count);
    Ok(())
}
