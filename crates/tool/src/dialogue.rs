use std::{error::Error, fs, path::Path};

use perihelion_game::{Choice, DialogueInput, Game, GameData, Pending};
use perihelion_graphics::{HEIGHT, Picture, WIDTH};
use perihelion_script::Scene;
use perihelion_view::DialogueView;

/// Replays the inputs of a trace of the original from New Game, and prints our own.
///
/// Both have one line for each pass of the dialogue scene: the input, the segment
/// and the state of the scene, and the elements of the page. If `pictures` names a
/// directory, it receives the flat parts of the lower screen after each pass that
/// draws it, named after the line of the trace.
pub fn replay(
    data: &GameData,
    trace: &Path,
    segment: Option<usize>,
    clock: u32,
    pictures: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    let mut view = DialogueView::new(data)?;
    let mut game = Game::new(data);
    game.advance(data, Some(Choice::Start));
    game.advance(data, Some(Choice::NewGame));
    while game.scene() != Scene::Text && game.pending(data) == Pending::Nothing {
        game.advance(data, None);
    }

    if let Some(segment) = segment {
        game.script.segment = segment;
    }
    game.set_clock(clock);

    for (index, line) in fs::read_to_string(trace)?.lines().enumerate() {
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

        if let Some(directory) = pictures.filter(|_| phase == 1) {
            let picture = view.lower(data, dialogue)?;
            fs::write(directory.join(format!("{index:05}.rgba")), pixels(&picture))?;
        }
    }

    Ok(())
}

/// Returns a picture as bytes for red, green, blue, and opacity.
fn pixels(picture: &Picture) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(WIDTH * HEIGHT * 4);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let Some((_, colour)) = picture.pixel(x, y) else {
                bytes.extend([0; 4]);
                continue;
            };

            let colour = picture.whiten(colour);
            bytes.extend(colour.map(|component| component << 2 | component >> 4));
            bytes.push(255);
        }
    }

    bytes
}
