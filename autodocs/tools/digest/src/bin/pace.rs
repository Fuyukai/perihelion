//! Measures how long each scene takes: a pass of the game, taking in what it shows, and a moment after it as triangles
//! for the graphics card.
//!
//! More arguments name the scenes to measure, if not all. The word `software` also draws the moment without a graphics card.

#[path = "../starts.rs"]
mod starts;

use std::{env, error::Error, time::Instant};

use perihelion_game::{Game, GameData};
use perihelion_view::GameView;

use starts::{PASSES, input, load, starts};

const HALF: i32 = 2048;

fn main() -> Result<(), Box<dyn Error>> {
    let (data, card) = load()?;

    println!("milliseconds   pass: mean     most    step: mean     most    mesh: mean     most    corners");
    let words: Vec<_> = env::args().skip(3).collect();
    let is_software = words.iter().any(|word| word == "software");
    let names: Vec<_> = words.iter().filter(|word| *word != "software").collect();
    for game in starts(&data, &card) {
        let scene = game.scene().to_string();
        if !names.is_empty() && !names.contains(&&scene) {
            continue;
        }
        play(&data, game, is_software)?;
    }
    Ok(())
}

/// Plays a scene, and prints its times.
fn play(data: &GameData, mut game: Game, is_software: bool) -> Result<(), Box<dyn Error>> {
    let scene = game.scene();
    let mut view = GameView::new(data)?;
    let mut times = [const { Vec::new() }; 4];
    let mut corners = 0;

    for passes in 0..PASSES {
        if game.scene() != scene {
            break;
        }
        let layer = (passes + 1) % 2;
        let mut measure = |column: usize, act: &mut dyn FnMut()| {
            let start = Instant::now();
            act();
            times[column].push(start.elapsed().as_secs_f64() * 1000.0);
        };

        measure(0, &mut || drop(game.pass(data, input(passes), layer == 0)));
        let mut outcome = Ok(false);
        measure(1, &mut || outcome = view.step(data, &game, layer));
        outcome?;
        measure(2, &mut || {
            let moments = view.moments([HALF; 2], [None; 2]);
            let meshes = moments.iter().flatten().flat_map(|moment| &moment.mesh);
            corners += meshes.map(|mesh| mesh.corners.len()).sum::<usize>();
        });
        if is_software {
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
