//! Draws a picture halfway between every two steps of a screen, and tells how well it fits.
//!
//! One that fits is closer to both of its neighbours than these are to each other.
//! With a directory as the third argument, it keeps those that do not, between their neighbours.

#[path = "../starts.rs"]
mod starts;

use std::{env, error::Error, fs, path::PathBuf, thread};

use perihelion_game::{Game, GameData};
use perihelion_graphics::Frame;
use perihelion_view::GameView;

use starts::{PASSES, input, load, starts};

const HALF: i32 = 2048;

fn main() -> Result<(), Box<dyn Error>> {
    let (data, card) = load()?;
    let directory = env::args().nth(3).map(PathBuf::from);

    let starts = starts(&data, &card);
    let lines: Vec<_> = thread::scope(|scope| {
        let runs: Vec<_> = starts
            .into_iter()
            .enumerate()
            .map(|(number, game)| {
                let directory = directory.as_ref();
                let directory = directory.map(|it| it.join(format!("{number:02}")));
                scope.spawn(|| play(&data, game, directory))
            })
            .collect();
        runs.into_iter().map(|run| run.join()).collect()
    });

    println!("scene      layer  moving  fitting  held  misfits");
    for line in lines {
        print!("{}", line.map_err(|_| "a scene could not be played")?);
    }
    Ok(())
}

/// Plays a scene, and counts the pictures of both screens.
fn play(data: &GameData, mut game: Game, directory: Option<PathBuf>) -> String {
    let scene = game.scene();
    let mut view = GameView::new(data).expect("the pictures are in the ROM");
    let mut last = [None, None];
    let mut counts = [[0; 3]; 2];

    for passes in 0..PASSES {
        if game.scene() != scene {
            break;
        }
        let layer = (passes + 1) % 2;
        game.pass(data, input(passes), layer == 0);
        if !matches!(view.step(data, &game, layer), Ok(true)) {
            continue;
        }

        let now = view.frame(layer).map(colours).unwrap_or_default();
        let Some(before) = last[layer].replace(now.clone()) else {
            continue;
        };
        let whole = distance(&before, &now);
        if whole == 0 {
            continue;
        }

        let middle = &view.between([HALF; 2])[layer];
        let middle = middle.as_deref().map(colours).unwrap_or_default();
        let parts = [distance(&before, &middle), distance(&middle, &now)];
        let kind = match parts {
            [0, _] => 1,
            [one, other] if one.max(other) < whole => 0,
            _ => 2,
        };
        counts[layer][kind] += 1;

        if let Some(directory) = directory.as_ref().filter(|_| kind != 0) {
            let name = ["", "held", "misfit"][kind];
            let path = directory.join(format!("{passes:04}-{layer}-{name}.rgb"));
            let _ = fs::create_dir_all(directory);
            let _ = fs::write(path, [before, middle, now].concat());
        }
    }

    let line = |(layer, [fitting, held, misfits]): (usize, [i32; 3])| {
        let moving = fitting + held + misfits;
        format!("{scene:<10} {layer:>5} {moving:>7} {fitting:>8} {held:>5} {misfits:>8}\n")
    };
    (0..).zip(counts).map(line).collect()
}

fn colours(frame: &Frame) -> Vec<u8> {
    frame.drawn().flatten().collect()
}

fn distance(one: &[u8], other: &[u8]) -> u32 {
    let pairs = one.iter().zip(other);
    pairs
        .map(|(one, other)| u32::from(one.abs_diff(*other)))
        .sum()
}
