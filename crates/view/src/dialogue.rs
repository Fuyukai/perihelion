use std::{panic::resume_unwind, thread};

use perihelion_game::{Dialogue, Game, GameData};
use perihelion_graphics::{Command, Fade, Frame, Picture};

use crate::{Moment, ViewError, cutscene::CutsceneView, stage::StageView};

const SCENE_PRIORITY: u8 = 3;

/// Draws the dialogue scene.
#[derive(Debug)]
pub struct DialogueView {
    stage: StageView,
    cutscenes: CutsceneView,
}

impl DialogueView {
    /// Loads the pictures that the scene always needs.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            stage: StageView::new(data)?,
            cutscenes: CutsceneView::new(data)?,
        })
    }

    /// Draws the lower screen for layer 0, and the upper one for layer 1.
    ///
    /// `moments` says what to show of each layer, if anything. A layer without a picture
    /// in the result keeps its last one. There are none in other scenes.
    pub fn draw(
        &mut self,
        data: &GameData,
        game: &Game,
        moments: [Option<Moment>; 2],
    ) -> Result<[Option<Frame>; 2], ViewError> {
        let mut pictures = [None, None];
        let Some(dialogue) = game.dialogue() else {
            return Ok([None, None]);
        };
        let world = &game.world;

        for (layer, moment) in moments.into_iter().enumerate() {
            let Some(moment) = moment else {
                continue;
            };

            if self
                .cutscenes
                .arrange(data, world, dialogue, layer, moment)?
            {
                pictures[layer] = Some(Picture {
                    whiteness: game.curtain.whiteness(),
                    ..self.picture(data, dialogue, layer)?
                });
            }
        }

        let cutscenes = &self.cutscenes;
        let finish = |layer: usize, picture: Option<Picture>| {
            picture.map(|picture| picture.draw(&cutscenes.draw(world, layer)))
        };
        let [lower, upper] = pictures;
        if lower.is_none() || upper.is_none() {
            return Ok([finish(0, lower), finish(1, upper)]);
        }

        Ok(thread::scope(|scope| {
            let upper = scope.spawn(|| finish(1, upper));
            let lower = finish(0, lower);
            [
                lower,
                upper.join().unwrap_or_else(|panic| resume_unwind(panic)),
            ]
        }))
    }

    /// Collects the parts of a screen that are not in three dimensions.
    fn picture(
        &mut self,
        data: &GameData,
        dialogue: &Dialogue,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let picture = match layer {
            0 => self.stage.picture(data, dialogue)?,
            _ => Picture::default(),
        };

        let darkness = dialogue.layers[layer].darkness();
        let turns_white = layer == 0 && dialogue.stage.fades_to_white;
        Ok(Picture {
            scene_priority: SCENE_PRIORITY,
            scene_shift: dialogue.stage.scene_shift,
            scene_fade: Fade(if turns_white { darkness } else { -darkness }),
            ..picture
        })
    }

    /// Returns the geometry commands that draw the cutscene of a layer.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let Some(dialogue) = game.dialogue() else {
            return Ok(Vec::new());
        };

        self.cutscenes
            .commands(data, &game.world, dialogue, layer, Moment::Now)
    }
}
