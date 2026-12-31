//! Draws a picture halfway between every two steps of a screen, and tells how well it fits.
//!
//! One that fits is closer to both of its neighbours than these are to each other.
//! Ghosts are pictures with much that is the same in both neighbours, but not in between: something
//! went through there that belongs elsewhere, or that is fast.
//! With a directory as the third argument, it keeps those that do not fit and the ghosts, between their neighbours.

#[path = "../starts.rs"]
mod starts;

use std::{env, error::Error, fs, path::PathBuf, thread};

use perihelion_game::{Buttons, Choice, Game, GameData, Input, Pending};
use perihelion_graphics::Frame;
use perihelion_view::{GameView, Renderer};

use starts::{MONEY, PASSES, input, load, starts};

const HALF: i32 = 2048;
/// Pixels from which a picture has a ghost, and how different they are at least.
const GHOST: usize = 60;
const VISIBLE: u32 = 12;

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

    println!("scene      layer  moving  fitting  held  misfits  ghosts  ghost pixels");
    for line in lines {
        print!("{}", line.map_err(|_| "a scene could not be played")?);
    }
    Ok(())
}

/// Plays a scene, and counts the pictures of both screens.
fn play(data: &GameData, mut game: Game, directory: Option<PathBuf>) -> String {
    let scene = game.scene();
    repeat_module(data, &mut game);
    let mut view = GameView::new(data).expect("the pictures are in the ROM");
    let mut last = [None, None];
    let mut counts = [[0; 3]; 2];
    let mut ghosts = [[0; 2]; 2];

    for passes in 0..PASSES {
        if game.scene() != scene {
            break;
        }
        let layer = (passes + 1) % 2;
        let input = pick_up(&game, passes).unwrap_or_else(|| input(passes));
        game.pass(data, input, layer == 0);
        if !matches!(view.step(data, &game, layer, Renderer::Software), Ok(true)) {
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

        let middle = &view.between([HALF; 2], [None; 2])[layer];
        let middle = middle.as_deref().map(colours).unwrap_or_default();
        let parts = [distance(&before, &middle), distance(&middle, &now)];
        let kind = match parts {
            [0, _] => 1,
            [one, other] if one.max(other) < whole => 0,
            _ => 2,
        };
        counts[layer][kind] += 1;
        let ghost = ghost(&before, &middle, &now);
        if ghost >= GHOST {
            ghosts[layer][0] += 1;
            ghosts[layer][1] += ghost;
        }

        if let Some(directory) = directory.as_ref().filter(|_| kind != 0 || ghost >= GHOST) {
            let name = if ghost >= GHOST {
                "ghost"
            } else {
                ["", "held", "misfit"][kind]
            };
            let path = directory.join(format!("{passes:04}-{layer}-{name}.rgb"));
            let _ = fs::create_dir_all(directory);
            let _ = fs::write(path, [before, middle, now].concat());
        }
    }

    let line = |(layer, ([fitting, held, misfits], [ghosts, pixels])): (
        usize,
        ([i32; 3], [usize; 2]),
    )| {
        let moving = fitting + held + misfits;
        format!(
            "{scene:<10} {layer:>5} {moving:>7} {fitting:>8} {held:>5} {misfits:>8} {ghosts:>7} {pixels:>13}\n"
        )
    };
    (0..)
        .zip(counts.into_iter().zip(ghosts))
        .map(line)
        .collect()
}

/// Builds a module into a ship several times, on the screen for that.
fn repeat_module(data: &GameData, game: &mut Game) {
    const COPIES: usize = 4;
    const ENOUGH: i16 = 100;

    let choose = |game: &mut Game, is_wanted: fn(&Choice) -> bool| {
        let Pending::Choice(choices) = game.pending(data) else {
            return;
        };
        // What a ship can have several of comes last.
        let choice = choices.into_iter().rfind(is_wanted);
        if choice.is_some() {
            game.advance(data, choice);
        }
    };

    if game.module_editor().is_none() {
        return;
    }
    game.script.variables[MONEY].value = ENOUGH;
    for _ in 0..COPIES {
        choose(game, |choice| matches!(choice, Choice::Install(_)));
        choose(game, |choice| matches!(choice, Choice::Fit(..)));
    }
}

/// Returns the input for closing the list and picking up one module after another, on the screen for
/// that.
fn pick_up(game: &Game, passes: usize) -> Option<Input> {
    const CLOSE: usize = 40;
    const INTERVAL: usize = 20;
    const HOLD: usize = 8;
    const MIDDLE: i32 = 12;

    let editor = game.module_editor()?;
    if passes <= CLOSE {
        return Some(Input {
            pressed: if passes == CLOSE {
                Buttons::L
            } else {
                Buttons::default()
            },
            ..Input::default()
        });
    }

    let fitting = editor
        .fittings
        .get(passes / INTERVAL % editor.fittings.len().max(1))?;
    let is_held = passes % INTERVAL >= INTERVAL - HOLD;
    let touch = is_held.then(|| fitting.position.map(|edge| edge + MIDDLE));

    Some(Input {
        touch,
        ..Input::default()
    })
}

/// Counts the pixels that are the same in both neighbours, but not in the middle.
fn ghost(before: &[u8], middle: &[u8], now: &[u8]) -> usize {
    let pixels = before.chunks(3).zip(middle.chunks(3)).zip(now.chunks(3));
    pixels
        .filter(|((before, middle), now)| before == now && distance(before, middle) >= VISIBLE)
        .count()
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
