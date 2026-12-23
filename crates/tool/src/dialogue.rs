use std::{error::Error, fs, path::Path};

use perihelion_game::{Choice, DialogueInput, Game, GameData, Pending};
use perihelion_script::Scene;

/// Replays the inputs of a trace of the original from New Game, and prints our own.
///
/// Both have one line for each pass of the dialogue scene: the input, the segment
/// and the state of the scene, and the elements of the page.
pub fn replay(data: &GameData, trace: &Path, segment: Option<usize>) -> Result<(), Box<dyn Error>> {
    let mut game = Game::new(data);
    game.advance(data, Some(Choice::Start));
    game.advance(data, Some(Choice::NewGame));
    while game.scene() != Scene::Text && game.pending(data) == Pending::Nothing {
        game.advance(data, None);
    }

    if let Some(segment) = segment {
        game.script.segment = segment;
    }

    for line in fs::read_to_string(trace)?.lines() {
        let input = line.split(" | ").next().unwrap_or_default();
        let numbers = input
            .split_whitespace()
            .skip(1)
            .map(str::parse)
            .collect::<Result<Vec<i32>, _>>()?;
        let [phase, pressed, held, x, y, leaving] = numbers[..] else {
            return Err("a line of the trace has no input".into());
        };

        if leaving == -1 {
            let input = DialogueInput {
                accept: pressed & 1 != 0,
                start: pressed & 8 != 0,
                skip: held & 0x300 != 0,
                touch: (y != -1).then_some([x, y]),
            };
            game.pass(data, input, phase == 1);
        }

        let Some(dialogue) = game.dialogue() else {
            return Ok(());
        };
        println!("{input} | {} {}", game.script.segment, dialogue.trace());
    }

    Ok(())
}
