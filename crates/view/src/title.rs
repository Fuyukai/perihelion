use std::sync::Arc;

use perihelion_game::{Game, GameData, Title};
use perihelion_graphics::{Backdrop, Camera, Command, Fade, Picture};

use crate::{
    Shot, ViewError,
    flyby::{Flyby, camera, ship_name},
    glints::GlintView,
    panel::paint,
    props::{aim, near_dust},
    sky::UPPER,
    stage::load,
};

/// The model whose first shape is a speck of dust.
const DUST: &str = "E000";

const LOGO_PRIORITY: u8 = 1;
const LOGO_BANK: u8 = 0;

/// The models on the title screen.
#[derive(Debug)]
struct Cast {
    ship: Option<i32>,
    flyby: Flyby,
}

impl Cast {
    fn commands(&self, title: &Title, dust: &[[u16; 3]], clock: u32, layer: usize) -> Vec<Command> {
        // Nothing shows during the first pass, so it does not matter where the camera was.
        let last_camera = title
            .last_view
            .map_or_else(|| Camera::around([0; 3], [0; 2], 0), camera);
        let view = title.flight.view;
        let camera = camera(view);

        // What is far away is drawn before the camera moves.
        let mut commands = Vec::new();
        self.flyby
            .draw_far(&last_camera, title.passes, clock, layer, &mut commands);
        commands.extend(aim(&camera));
        let place = [0, 0, title.flight.place()];
        self.flyby
            .draw_ships(&camera, [place].into_iter(), 0, &mut commands);

        if let Some(prop) = self.flyby.sky.props.first() {
            let specks = near_dust(dust, view.target);
            prop.model.strew(specks, &camera, prop.skin, &mut commands);
        }
        commands.push(Command::Swap);

        commands
    }
}

/// Draws the title screen.
#[derive(Debug)]
pub struct TitleView {
    logo: Backdrop,
    glints: GlintView,
    cast: Option<Box<Cast>>,
}

impl TitleView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            logo: load(data, "title")?,
            glints: GlintView::new(data)?,
            cast: None,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        title: &Title,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, game, title, layer)?;
        let scene = self.cast.as_mut().map(|cast| {
            cast.flyby.sky.highlights = title.highlights;
            cast.flyby
                .record(commands, title.passes, game.world.clock, layer)
        });

        let glitter = self.glints.glitter(&title.glints, layer);
        Ok(Shot::new(scene, self.picture(title, layer)).with_glitter(glitter))
    }

    /// Keeps a screen, whose bright spots glint in the second picture after it.
    pub fn watch(&mut self, shot: &Arc<Shot>, layer: usize) {
        self.glints.watch(shot, layer);
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        title: &Title,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let ships: Vec<_> = title.ship.into_iter().map(ship_name).collect();
        let cast = match self.cast.take() {
            Some(cast) if cast.flyby.sky.area == game.world.area && cast.ship == title.ship => cast,
            _ => Box::new(Cast {
                ship: title.ship,
                flyby: Flyby::load(data, game.world.area, [&[], &[DUST]], &ships)?,
            }),
        };

        // The original counts a picture of the upper screen after it has drawn it.
        let clock = game.world.clock.wrapping_sub(u32::from(layer == UPPER));
        Ok(self
            .cast
            .insert(cast)
            .commands(title, &game.world.dust, clock, layer))
    }

    fn picture(&self, title: &Title, layer: usize) -> Picture {
        const PROMPT: i32 = 0;
        const LOWER_ROW: i32 = 32;

        let mut plane = self.logo.plane(LOGO_PRIORITY, LOGO_BANK);
        if layer != UPPER {
            // It moves along with both screens.
            let age = title.passes.saturating_sub(2);
            paint(&self.logo, &mut plane, PROMPT, age, [0, LOWER_ROW]);
            plane.scroll[1] = LOWER_ROW * 8;
        }

        let mut picture = Picture {
            planes: vec![(plane, Fade::default())],
            ..self.glints.picture(&title.glints, layer)
        };
        picture.plane_palette.load(LOGO_BANK, &self.logo.palette);
        picture
    }
}
