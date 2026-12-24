use std::{error::Error, fs, mem, path::Path};

use perihelion_game::{Choice, DialogueInput, Game, GameData, Pending};
use perihelion_graphics::{Command, Frame};
use perihelion_script::Scene;
use perihelion_view::{DialogueView, Moment};

use crate::recording::{Entry, read};

/// What to compare with the original.
pub struct Replay<'argument> {
    /// Trace of the original.
    pub trace: &'argument Path,
    /// Segment at which the scene starts, if it is not the usual one.
    pub segment: Option<usize>,
    /// Value of the counter that shakes and backdrops follow.
    pub clock: u32,
    /// State of the random numbers that effects use.
    pub dice: Option<u64>,
    /// Directory that receives pictures.
    pub pictures: Option<&'argument Path>,
    /// Recording of the original's geometry.
    pub recording: Option<&'argument str>,
}

impl Replay<'_> {
    /// Replays the inputs of a trace of the original from New Game, and prints our own.
    ///
    /// Both have one line for each pass of the dialogue scene: the input, the segment
    /// and the state of the scene, and the elements of the page. If `pictures` names a
    /// directory, it receives the screen that each pass draws, named after the line of
    /// the trace. Differences from the recorded geometry commands
    /// go to the standard error stream.
    pub fn run(self, data: &GameData) -> Result<(), Box<dyn Error>> {
        let Self {
            trace,
            segment,
            clock,
            dice,
            pictures,
            recording,
        } = self;
        let recorded = recording
            .map(recorded_passes)
            .transpose()?
            .unwrap_or_default();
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
        if let Some(state) = dice {
            game.world.dice.state = state;
        }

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
                    ..DialogueInput::default()
                };
                game.pass(data, input, phase == 1);
            }

            let Some(dialogue) = game.dialogue() else {
                return Ok(());
            };
            println!("{input} | {} {}", game.script.segment, dialogue.trace());

            let layer = usize::from(phase == 0);
            if let Some(original) = recorded.get(index) {
                let ours = view.commands(data, &game.world, dialogue, layer)?;
                compare(index, original, &ours);
            }

            if let Some(directory) = pictures {
                let moments = [0, 1].map(|at| (at == layer).then_some(Moment::Now));
                let frames = view.draw(data, &game.world, dialogue, moments)?;
                for frame in frames.iter().flatten() {
                    fs::write(directory.join(format!("{index:05}.rgb")), pixels(frame))?;
                }
            }
        }

        Ok(())
    }
}

/// Splits a recording into the commands of each pass.
///
/// The scene sets its lights just before its first pass, so what is older is left out.
fn recorded_passes(prefix: &str) -> Result<Vec<Vec<Command>>, Box<dyn Error>> {
    let mut passes = Vec::new();
    let mut pass = Vec::new();

    for entry in read(prefix)? {
        let Entry::Command(command) = entry else {
            continue;
        };
        if matches!(command, Command::LightColour(..)) {
            passes.clear();
            pass.clear();
            continue;
        }

        let ends = command == Command::Swap;
        pass.push(command);
        if ends {
            passes.push(mem::take(&mut pass));
        }
    }

    Ok(passes)
}

/// Prints the first difference between the commands of a pass.
fn compare(index: usize, original: &[Command], ours: &[Command]) {
    if original == ours {
        return;
    }

    let same = original
        .iter()
        .zip(ours)
        .take_while(|(a, b)| a == b)
        .count();
    eprintln!(
        "pass {index}: {} commands, not {}, differ from {same}",
        ours.len(),
        original.len(),
    );
    let around = same.saturating_sub(2)..same + 6;
    for (name, list) in [("original", original), ("ours", ours)] {
        for command in around.clone().filter_map(|at| list.get(at)) {
            eprintln!("  {name} {command:?}");
        }
    }
}

/// Returns a frame as bytes for red, green, and blue.
fn pixels(frame: &Frame) -> Vec<u8> {
    frame
        .iter()
        .flatten()
        .map(|component| component << 2 | component >> 4)
        .collect()
}
