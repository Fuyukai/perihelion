use std::{error::Error, fs, path::Path, sync::Arc};

use perihelion_game::{Buttons, Choice, Dice, Game, GameData, Input, Pending};
use perihelion_script::Scene;
use perihelion_view::{GameView, Moment};

use crate::{
    recording::{compare, pixels, recorded_scenes},
    sound::SoundList,
};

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
    /// Whether the text belongs to the database, which repeats its cutscene.
    pub shows_record: bool,
    /// Directory that receives pictures.
    pub pictures: Option<&'argument Path>,
    /// Recording of the original's geometry.
    pub recording: Option<&'argument str>,
    /// File that receives what is to be heard.
    pub sounds: Option<&'argument Path>,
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
            shows_record,
            pictures,
            recording,
            sounds,
        } = self;
        let recorded = recording
            .map(recorded_scenes)
            .transpose()?
            .and_then(|mut scenes| scenes.pop())
            .unwrap_or_default();
        let mut view = GameView::new(data)?;
        let mut game = Game::new(data, Arc::default(), Dice { state: 1 });
        game.advance(data, Some(Choice::Start));
        game.advance(data, Some(Choice::NewGame));
        while game.scene() != Scene::Text && game.pending(data) == Pending::Nothing {
            game.advance(data, None);
        }

        if let Some(segment) = segment {
            game.script.segment = segment;
        }
        game.world.clock = clock;
        game.world.shows_record = shows_record;
        if let Some(state) = dice {
            game.world.dice.state = state;
        }

        game.world.sounds.take();
        let mut sounds = sounds.map(SoundList::create).transpose()?;

        for (index, line) in fs::read_to_string(trace)?.lines().enumerate() {
            let shown = line.split(" | ").next().unwrap_or_default();
            let numbers = shown
                .split_whitespace()
                .skip(1)
                .map(str::parse)
                .collect::<Result<Vec<i32>, _>>()?;
            let [phase, pressed, held, x, y] = numbers[..] else {
                return Err("a line of the trace has no input".into());
            };

            let input = Input {
                pressed: Buttons(u16::try_from(pressed)?),
                held: Buttons(u16::try_from(held)?),
                tap: (y != -1).then_some([x, y]),
                ..Input::default()
            };
            game.pass(data, input, phase == 1);
            if let Some(sounds) = &mut sounds {
                sounds.note(index, &mut game)?;
            }

            let Some(dialogue) = game.dialogue() else {
                return Ok(());
            };
            println!("{shown} | {} {}", game.script.segment, dialogue.trace());

            let layer = usize::from(phase == 0);
            if let Some(original) = recorded.get(index) {
                let ours = view.commands(data, &game, layer)?;
                compare(index, original, &ours);
            }

            if let Some(directory) = pictures {
                let moments = [0, 1].map(|at| (at == layer).then_some(Moment::Now));
                let frames = view.draw(data, &game, moments)?;
                for frame in frames.iter().flatten() {
                    fs::write(directory.join(format!("{index:05}.rgb")), pixels(frame))?;
                }
            }
        }

        Ok(())
    }
}
