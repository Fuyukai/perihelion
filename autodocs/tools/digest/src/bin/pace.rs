//! Measures how long it takes to take in a step of each scene, and to draw a moment after it.

#[path = "../starts.rs"]
mod starts;

use std::{error::Error, time::Instant};

use perihelion_game::{Game, GameData};
use perihelion_view::GameView;

use starts::{PASSES, input, load, starts};

const HALF: i32 = 2048;

fn main() -> Result<(), Box<dyn Error>> {
    let (data, card) = load()?;

    println!("milliseconds   step: mean     most   moment: mean     most");
    for game in starts(&data, &card) {
        play(&data, game)?;
    }
    Ok(())
}

/// Plays a scene, and prints its times.
fn play(data: &GameData, mut game: Game) -> Result<(), Box<dyn Error>> {
    let scene = game.scene();
    let mut view = GameView::new(data)?;
    let mut times = [Vec::new(), Vec::new()];

    for passes in 0..PASSES {
        if game.scene() != scene {
            break;
        }
        let layer = (passes + 1) % 2;
        game.pass(data, input(passes), layer == 0);

        let start = Instant::now();
        view.step(data, &game, layer)?;
        times[0].push(start.elapsed().as_secs_f64() * 1000.0);

        let start = Instant::now();
        view.between([HALF; 2], [None; 2]);
        times[1].push(start.elapsed().as_secs_f64() * 1000.0);
    }

    let [step, moment] = times.map(|times| {
        let most = times.iter().copied().fold(0.0, f64::max);
        let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
        format!("{mean:>10.1} {most:>8.1}")
    });
    println!("{scene:<12} {step}     {moment}");
    Ok(())
}
