use perihelion_game::{Dialogue, GameData, World};
use perihelion_graphics::{Command, Fade, Frame, Picture};

use crate::{ViewError, cutscene::CutsceneView, stage::StageView};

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

    /// Draws the lower screen for layer 0, or the upper one for layer 1.
    pub fn draw(
        &mut self,
        data: &GameData,
        world: &World,
        dialogue: &Dialogue,
        layer: usize,
    ) -> Result<Frame, ViewError> {
        let scene = self.cutscenes.draw(data, world, dialogue, layer)?;
        let picture = match layer {
            0 => self.stage.picture(data, dialogue)?,
            _ => Picture::default(),
        };

        let darkness = dialogue.layers[layer].darkness();
        let turns_white = layer == 0 && dialogue.stage.fades_to_white;
        let picture = Picture {
            scene_priority: SCENE_PRIORITY,
            scene_shift: dialogue.stage.scene_shift,
            scene_fade: Fade(if turns_white { darkness } else { -darkness }),
            whiteness: dialogue.whiteness,
            ..picture
        };

        Ok(picture.draw(&scene))
    }

    /// Returns the geometry commands that draw the cutscene of a layer.
    pub fn commands(
        &mut self,
        data: &GameData,
        world: &World,
        dialogue: &Dialogue,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        self.cutscenes.commands(data, world, dialogue, layer)
    }
}
