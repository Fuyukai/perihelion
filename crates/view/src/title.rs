use std::collections::VecDeque;

use perihelion_game::{Game, GameData, Title, Viewpoint};
use perihelion_graphics::{
    Backdrop, Camera, Command, Fade, Frame, Lens, Object, Picture, SpaceFrame, SpriteSheet, WIDTH,
};

use crate::{
    ViewError,
    glimmer::Glimmer,
    panel::paint,
    props::{aim, look_through, reset, stand},
    sky::{LENS, Sky, UPPER, WHOLE_SCREEN},
    stage::load,
};

/// The model whose first shape is a speck of dust.
const DUST: &str = "E000";

/// How far the picture of what is far away moves down on the upper screen, and up on the lower.
const FAR_SHIFT: i32 = 0x188;
const NEAR_LENS: Lens = Lens {
    angle: [0x2c7, 0xd1b],
    ..LENS
};
/// The same on the lower screen for the ship.
const LOWER_SHIFT: i32 = -0x130;

const LOGO_PRIORITY: u8 = 1;
const LOGO_BANK: u8 = 0;
/// How bright glints and what is behind them are.
const GLINT_GLOW: [i32; 2] = [5, 16];

/// The models on the title screen.
#[derive(Debug)]
struct Cast {
    ship: Option<i32>,
    /// Space with the dust, and the ship if there is one.
    sky: Sky,
    glimmer: Option<Glimmer>,
}

impl Cast {
    fn load(data: &GameData, game: &Game, title: &Title) -> Result<Self, ViewError> {
        let ship = title.ship.map(|ship| format!("S{ship:03}"));
        let names: Vec<_> = [DUST].into_iter().chain(ship.as_deref()).collect();
        let sky = Sky::load(data, game.world.area, &names, false)?;

        Ok(Self {
            ship: title.ship,
            glimmer: sky
                .props
                .get(1)
                .map(|ship| Glimmer::ship(&sky.memory, ship.skin)),
            sky,
        })
    }

    fn commands(&self, title: &Title, clock: u32, layer: usize) -> Vec<Command> {
        // Nothing shows during the first pass, so it does not matter where the camera was.
        let last_camera = title
            .last_view
            .map_or_else(|| Camera::around([0; 3], [0; 2], 0), camera);
        let camera = camera(title.view);
        let [far, near] = if layer == UPPER {
            [FAR_SHIFT, 0]
        } else {
            [-FAR_SHIFT, LOWER_SHIFT]
        };

        // What is far away is drawn before the camera moves.
        let mut commands = vec![Command::Viewport(WHOLE_SCREEN)];
        commands.extend(look_through(&Lens { shift: far, ..LENS }));
        commands.extend(reset());
        self.sky
            .surround(&last_camera, title.passes, clock, &mut commands);

        commands.extend(look_through(&Lens {
            shift: near,
            ..NEAR_LENS
        }));
        commands.extend(aim(&camera));
        if let Some(ship) = self.sky.props.get(1) {
            let position = [0, 0, title.position - title.lead()];
            let poses = stand(ship, Some((0, 0)), position, 0);
            ship.model
                .draw(&poses, &camera, ship.skin, None, &mut commands);
        }
        if let Some(dust) = self.sky.props.first() {
            let specks = title
                .dust
                .iter()
                .map(|speck| [0, 1, 2].map(|axis| near_to(speck[axis], title.view.target[axis])));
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
    glints: SpriteSheet,
    /// The last two pictures of each screen, as the hardware copies them.
    shown: [VecDeque<Vec<u16>>; 2],
    cast: Option<Box<Cast>>,
}

impl TitleView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const GLINTS: &str = "/data/Cg/obd/debugfont.obd";

        Ok(Self {
            logo: load(data, "title")?,
            glints: SpriteSheet::parse(data.file(GLINTS)?)
                .ok_or_else(|| ViewError::Format(GLINTS.to_owned()))?,
            shown: Default::default(),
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
            // The colours were already in place when the picture before was drawn.
            let late = 1 + u32::from(layer == UPPER);
            let clock = (title.passes > 1).then(|| game.world.clock.wrapping_sub(late));
            if let Some(glimmer) = &cast.glimmer {
                glimmer.show(&mut cast.sky.memory, clock);
            }
            cast.sky.highlights = title.highlights;
            cast.sky.prepare(&commands, layer);
        }

        Ok(self.picture(title, layer))
    }

    /// Keeps a screen, whose bright spots glint in the second picture after it.
    pub fn watch(&mut self, frame: &Frame, layer: usize) {
        const DELAY: usize = 2;

        let shown = &mut self.shown[layer];
        shown.push_back(frame.reduced(1));
        if shown.len() > DELAY {
            shown.pop_front();
        }
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        self.cast
            .as_ref()
            .map(|cast| cast.sky.draw(layer))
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
            Some(cast) if cast.sky.area == game.world.area && cast.ship == title.ship => cast,
            _ => Box::new(Cast::load(data, game, title)?),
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
            object_tiles: self.glints.tiles.clone(),
            objects: self.glints(title, layer),
            object_glow: Some(GLINT_GLOW),
            ..Picture::default()
        };
        picture.object_palette.load(0, &self.glints.palette);
        picture.plane_palette.load(LOGO_BANK, &self.logo.palette);
        picture
    }

    /// Returns the sprites on the white spots of the last picture.
    fn glints(&self, title: &Title, layer: usize) -> Vec<Object> {
        const FIRST: usize = 0x40;
        const COUNT: usize = 7;
        const STEP: usize = 8;
        const WHITE: u16 = 0x7fff;

        let shown = self.shown[layer].front().filter(|_| title.passes > 4);
        let is_white = |x: usize, y: i32| {
            let at = y as usize * WIDTH + x;
            shown
                .and_then(|shown| shown.get(at))
                .is_some_and(|colour| colour & WHITE == WHITE)
                || title.is_dazzled()
        };

        title
            .glints
            .iter()
            .flat_map(|[start, y]| (*start as usize..WIDTH).step_by(STEP).map(move |x| (x, *y)))
            .filter(|(x, y)| is_white(*x, *y))
            .flat_map(|(x, y)| {
                let looks = FIRST + x / 4 % COUNT;
                self.glints.picture(looks, [x as i32, y])
            })
            .collect()
    }
}

fn camera(view: Viewpoint) -> Camera {
    Camera::around(view.target, view.angles, view.distance)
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
