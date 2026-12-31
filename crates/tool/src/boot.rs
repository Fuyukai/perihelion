use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use clap::Args;
use perihelion_game::{Dice, Game, GameData, Input};
use perihelion_view::{GameView, Renderer};

use crate::{recording::pixels, sound::SoundList};

/// What to play from the moment the console is turned on.
#[derive(Debug, Args)]
pub struct Boot {
    /// Pictures of the screen to play, of which a second has about 60.
    #[arg(long, default_value_t = 3600)]
    length: usize,
    /// Pictures at which the player touches the screen.
    #[arg(long)]
    touch: Vec<usize>,
    /// Directory that receives the screens that each pass draws, as `PASS-SCREEN.rgb`, with 0 for
    /// the lower screen and 1 for the upper.
    #[arg(long)]
    pictures: Option<PathBuf>,
    /// File that receives what the game asks to hear, as `sound_trace.py` writes it.
    #[arg(long)]
    sounds: Option<PathBuf>,
}

impl Boot {
    /// Plays the logos and what follows, and prints when each scene starts.
    pub fn run(&self, data: &GameData) -> Result<(), Box<dyn Error>> {
        let mut game = Game::new(data, Arc::default(), Dice { state: 1 });
        let mut view = GameView::new(data)?;
        let mut sounds = self.sounds.as_deref().map(SoundList::create).transpose()?;
        println!("0 {}", describe(&game));

        for pass in 0..self.length {
            let tap = self.touch.contains(&pass).then_some([128, 96]);
            let input = Input {
                tap,
                touch: tap,
                ..Input::default()
            };
            let lower = pass % 2 == 1;
            let events = game.pass(data, input, lower);
            if let Some(sounds) = &mut sounds {
                sounds.note(pass, &mut game)?;
            }

            if events.iter().any(|event| event.entered) {
                println!("{} {}", pass + 1, describe(&game));
                continue;
            }
            if let Some(directory) = &self.pictures {
                draw(data, &game, &mut view, lower, directory, pass)?;
            }
        }

        Ok(())
    }
}

fn draw(
    data: &GameData,
    game: &Game,
    view: &mut GameView,
    lower: bool,
    directory: &Path,
    pass: usize,
) -> Result<(), Box<dyn Error>> {
    for &layer in game.drawn(lower).iter().rev() {
        view.step(data, game, layer, Renderer::Software)?;
        if let Some(frame) = view.frame(layer) {
            fs::write(
                directory.join(format!("{pass:05}-{layer}.rgb")),
                pixels(frame),
            )?;
        }
    }

    Ok(())
}

/// Names the scene, and the film or logo in it.
fn describe(game: &Game) -> String {
    let scene = game.scene();
    match (game.movie(), game.logo()) {
        (Some(movie), _) => format!("{scene} {:?}", movie.reel),
        (_, Some(logo)) => format!("{scene} {:?}", logo.emblem),
        _ => scene.to_string(),
    }
}
