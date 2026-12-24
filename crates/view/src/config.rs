use perihelion_game::{Button, ConfigScreen, Face, Game, GameData};
use perihelion_graphics::{Backdrop, Command, Fade, Picture, Plane, SpaceFrame};

use crate::{ViewError, panel::paint, sky::UPPER, stage::load, station::Station};

const PRIORITY: u8 = 0;
const BANK: u8 = 0;
const LOWER_ROW: i32 = 32;

/// Draws the settings.
#[derive(Debug)]
pub struct ConfigView {
    panel: Backdrop,
    station: Station,
}

impl ConfigView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            panel: load(data, "I000BG1")?,
            station: Station::default(),
        })
    }

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        config: &ConfigScreen,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let commands = self.commands(data, game, config, layer)?;
        self.station.prepare(&game.world, &commands, layer);

        let mut picture = Picture::default();
        let mut plane = self.panel.plane(PRIORITY, BANK);
        if layer != UPPER {
            plane.scroll[1] = LOWER_ROW * 8;
            self.write(&mut plane, config);
        }
        picture.planes.push((plane, Fade::default()));
        picture.plane_palette.load(BANK, &self.panel.palette);
        Ok(picture)
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        self.station.draw(layer)
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        config: &ConfigScreen,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let world = &game.world;

        self.station
            .commands(data, world, world.station, config.passes, layer)
    }

    /// Writes the options and the buttons.
    fn write(&self, plane: &mut Plane, config: &ConfigScreen) {
        const EXTRA_NAME: i32 = 20;
        const DEFAULTS: i32 = 26;
        const CANCEL: i32 = 28;
        const DONE: i32 = 30;
        /// Settings whose names are part of the picture.
        const USUAL: usize = 4;

        let mut show = |animation: i32, age: u32| {
            paint(&self.panel, plane, animation, age, [0, LOWER_ROW]);
        };
        if config.options.len() > USUAL {
            show(EXTRA_NAME, 0);
        }

        // Each option has a picture for when it is chosen, and one for when it is not.
        for (first, option) in (0..).step_by(4).zip(&config.options) {
            let [left, right] = if option.is_left { [1, 2] } else { [0, 3] };
            show(first + left, 0);
            show(first + right, 0);
        }

        let buttons: [(i32, Button); 3] = [
            (DEFAULTS, config.defaults),
            (CANCEL, config.cancel),
            (DONE, config.done),
        ];
        for (animation, button) in buttons {
            let pressed = i32::from(button.face == Face::Pressed);
            show(animation + pressed, button.age);
        }
    }
}
