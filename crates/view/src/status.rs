use std::iter;

use perihelion_game::{Face, Game, GameData, StatusScreen};
use perihelion_graphics::{Backdrop, Command, Fade, Picture, Plane};

use crate::{
    Shot, ViewError,
    panel::{Digits, number, paint},
    sky::UPPER,
    stage::load,
    station::Station,
};

const PRIORITY: u8 = 0;
const BANK: u8 = 0;
const LOWER_ROW: i32 = 32;

/// Draws the overview of the player's progress.
#[derive(Debug)]
pub struct StatusView {
    panel: Backdrop,
    station: Station,
}

impl StatusView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            panel: load(data, "ST000BG1")?,
            station: Station::default(),
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        status: &StatusScreen,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, game, status, layer)?;
        let scene = self.station.record(&game.world, commands, layer);

        let mut picture = Picture::default();
        let mut plane = self.panel.plane(PRIORITY, BANK);
        if layer != UPPER {
            plane.scroll[1] = LOWER_ROW * 8;
        }
        self.write(&mut plane, game.world.ship_name(), status);
        picture.planes.push((plane, Fade::default()));
        picture.plane_palette.load(BANK, &self.panel.palette);
        Ok(Shot::new(scene, picture))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        status: &StatusScreen,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let world = &game.world;

        self.station
            .commands(data, world, world.site.orbit.station, status.passes, layer)
    }

    /// Writes the name of the flagship, the numbers, and the button.
    fn write(&self, plane: &mut Plane, name: &[u8], status: &StatusScreen) {
        const BACK: i32 = 127;
        const NAME_LENGTH: usize = 12;
        const NAME_PLACE: [i32; 2] = [18, 4];
        const DIGITS: Digits = Digits {
            zero: 0,
            blank: BLANK,
        };
        const BLANK: i32 = 121;

        let mut show = |animation: i32, at: [i32; 2]| {
            paint(&self.panel, plane, animation, 0, at);
        };
        let letters = name.iter().copied().map(i32::from);
        let letters = letters.chain(iter::repeat(BLANK)).take(NAME_LENGTH);
        let [x, y] = NAME_PLACE;
        for (letter, x) in letters.zip(x..) {
            show(letter, [x, y]);
        }

        let totals = &status.totals;
        let [won, lost, drawn] = totals.versus;
        for (value, width, at) in [
            (totals.level, 2, [28, 6]),
            (totals.credits, 8, [22, 8]),
            (totals.fame, 5, [25, 10]),
            (totals.victories, 8, [22, 13]),
            (totals.escapes, 8, [22, 15]),
            (won, 3, [27, 17]),
            (lost, 3, [27, 19]),
            (drawn, 3, [27, 21]),
            (totals.planets, 3, [27, 34]),
            (totals.phenomena, 2, [28, 36]),
            (totals.distance, 9, [21, 38]),
            (totals.crew, 3, [27, 42]),
            (totals.ships, 2, [28, 44]),
            (totals.ship_blueprints, 3, [27, 46]),
            (totals.fighter_blueprints, 2, [28, 48]),
        ] {
            number(&mut show, value, width, DIGITS, at);
        }

        let pressed = i32::from(status.back.face == Face::Pressed);
        paint(
            &self.panel,
            plane,
            BACK + pressed,
            status.back.age,
            [0, LOWER_ROW],
        );
    }
}
