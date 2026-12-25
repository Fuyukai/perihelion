use perihelion_game::{Area, GameData, Viewpoint};
use perihelion_graphics::{Camera, Command, Lens, SpaceFrame};

use crate::{
    ViewError,
    glimmer::Glimmer,
    props::{look_through, reset, stand},
    sky::{LENS, Sky, UPPER, WHOLE_SCREEN},
};

/// How far the picture of what is far away moves down on the upper screen, and up on the lower.
const FAR_SHIFT: i32 = 0x188;
const NEAR_LENS: Lens = Lens {
    angle: [0x2c7, 0xd1b],
    ..LENS
};
/// The same on the lower screen for what is near.
const LOWER_SHIFT: i32 = -0x130;

/// Ships in space, over both screens.
#[derive(Debug)]
pub struct Flyby {
    /// Space with everything in it.
    pub sky: Sky,
    /// The first of the props that is a ship. All after it are ships too.
    first: usize,
    glimmers: Vec<Glimmer>,
}

impl Flyby {
    /// Loads the props and the ships with some names. Some of the props load before what is far away.
    pub fn load(
        data: &GameData,
        area: Area,
        [before, after]: [&[&str]; 2],
        ships: &[String],
    ) -> Result<Self, ViewError> {
        let ships = ships.iter().map(String::as_str);
        let names: Vec<_> = after.iter().copied().chain(ships).collect();
        let sky = Sky::load(data, area, before, &names)?;
        let first = before.len() + after.len();

        Ok(Self {
            first,
            glimmers: sky.props[first..]
                .iter()
                .map(|ship| Glimmer::ship(&sky.memory, ship.skin))
                .collect(),
            sky,
        })
    }

    /// Adds the commands that draw what is far away.
    pub fn draw_far(
        &self,
        camera: &Camera,
        passes: u32,
        clock: u32,
        layer: usize,
        commands: &mut Vec<Command>,
    ) {
        let shift = if layer == UPPER {
            FAR_SHIFT
        } else {
            -FAR_SHIFT
        };

        commands.push(Command::Viewport(WHOLE_SCREEN));
        commands.extend(look_through(&Lens { shift, ..LENS }));
        commands.extend(reset());
        self.sky.surround(camera, passes, clock, commands);

        let shift = if layer == UPPER { 0 } else { LOWER_SHIFT };
        commands.extend(look_through(&Lens { shift, ..NEAR_LENS }));
    }

    /// Adds the commands that draw the ships at some places, at a time in their motion.
    pub fn draw_ships(
        &self,
        camera: &Camera,
        places: impl Iterator<Item = [i32; 3]>,
        time: u32,
        commands: &mut Vec<Command>,
    ) {
        for (ship, place) in self.sky.props[self.first..].iter().zip(places) {
            let poses = stand(ship, Some((0, time)), place, 0);
            ship.model.draw(&poses, camera, ship.skin, None, commands);
        }
    }

    /// Prepares a screen for drawing with some commands.
    pub fn prepare(&mut self, commands: &[Command], passes: u32, clock: u32, layer: usize) {
        // The colours were already in place when the picture before was drawn.
        let late = 1 + u32::from(layer == UPPER);
        let clock = (passes > 1).then(|| clock.wrapping_sub(late));
        for glimmer in &self.glimmers {
            glimmer.show(&mut self.sky.memory, clock);
        }

        self.sky.prepare(commands, layer);
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        self.sky.draw(layer)
    }
}

/// Returns the name of the model of a ship, from its row in the table of ships.
pub fn ship_name(ship: i32) -> String {
    format!("S{ship:03}")
}

/// Returns the camera at a place.
pub fn camera(view: Viewpoint) -> Camera {
    Camera::around(view.target, view.angles, view.distance)
}
