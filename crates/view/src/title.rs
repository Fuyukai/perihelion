use perihelion_game::{Game, GameData, Title};
use perihelion_graphics::{Backdrop, Camera, Command, Fade, Frame, Picture, SpaceFrame};

use crate::{
    ViewError,
    flyby::{Flyby, camera},
    glints::GlintView,
    panel::paint,
    props::aim,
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
    fn commands(&self, title: &Title, clock: u32, layer: usize) -> Vec<Command> {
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
            .draw_ships(&camera, [place].into_iter(), &mut commands);

        if let Some(dust) = self.flyby.sky.props.first() {
            let specks = title
                .dust
                .iter()
                .map(|speck| [0, 1, 2].map(|axis| near_to(speck[axis], view.target[axis])));
            dust.model.strew(specks, &camera, dust.skin, &mut commands);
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

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        title: &Title,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let commands = self.commands(data, game, title, layer)?;
        if let Some(cast) = &mut self.cast {
            cast.flyby.sky.highlights = title.highlights;
            cast.flyby
                .prepare(&commands, title.passes, game.world.clock, layer);
        }

        Ok(self.picture(title, layer))
    }

    /// Keeps a screen, whose bright spots glint in the second picture after it.
    pub fn watch(&mut self, frame: &Frame, layer: usize) {
        self.glints.watch(frame, layer);
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        self.cast
            .as_ref()
            .map(|cast| cast.flyby.draw(layer))
            .unwrap_or_default()
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        title: &Title,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let cast = match self.cast.take() {
            Some(cast) if cast.flyby.sky.area == game.world.area && cast.ship == title.ship => cast,
            _ => Box::new(Cast {
                ship: title.ship,
                flyby: Flyby::load(data, game.world.area, &[DUST], title.ship.into_iter())?,
            }),
        };

        // The original counts a picture of the upper screen after it has drawn it.
        let clock = game.world.clock.wrapping_sub(u32::from(layer == UPPER));
        Ok(self.cast.insert(cast).commands(title, clock, layer))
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

/// Returns the one of the places at which a speck repeats that is close to a point.
fn near_to(speck: u16, point: i32) -> i32 {
    const REACH: i32 = 0x7fff;
    const PERIOD: i32 = 0xffff;

    let place = i32::from(speck) + (point & !0xffff);
    if place < point - REACH {
        place + PERIOD
    } else if place > point + REACH {
        place - PERIOD
    } else {
        place
    }
}
