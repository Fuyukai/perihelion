use std::sync::Arc;

use perihelion_game::{Area, GameData, World};
use perihelion_graphics::{Command, SpaceScene};

use crate::{
    ViewError,
    glimmer::Glimmer,
    props::{Prop, stand},
    sky::{Sky, UPPER},
};

/// Where the station is, and how far it turns in each pass.
const POSITION: [i32; 3] = [-6096, -12_192, -120_592];
const TURN: u16 = 10;

/// The models that a station needs.
#[derive(Debug)]
struct Cast {
    sky: Box<Sky>,
    number: u32,
    glimmer: Glimmer,
}

impl Cast {
    fn load(data: &GameData, area: Area, number: u32) -> Result<Self, ViewError> {
        let sky = Sky::load(data, area, &[&format!("U{number:03}")], &[])?;

        Ok(Self {
            number,
            glimmer: Glimmer::ship(&sky.memory, sky.props[0].skin),
            sky: Box::new(sky),
        })
    }

    fn commands(&self, clock: u32, passes: u32, layer: usize) -> Vec<Command> {
        let mut commands = self.sky.commands(passes, clock, layer);

        turn(&self.sky.props[0], passes, &mut commands);
        commands.push(Command::Swap);
        commands
    }
}

/// Adds the commands that draw a station, which has turned for a number of passes.
pub fn turn(station: &Prop, passes: u32, commands: &mut Vec<Command>) {
    let turned = (passes as u16).wrapping_mul(TURN);
    let poses = stand(station, None, POSITION, turned.wrapping_neg());
    station
        .model
        .draw(&poses, &Sky::camera(), station.skin, None, commands);
}

/// The station that turns behind a menu, in front of what is far away.
#[derive(Debug, Default)]
pub struct Station {
    cast: Option<Cast>,
}

impl Station {
    /// Returns the commands that draw a screen, after a number of passes.
    pub fn commands(
        &mut self,
        data: &GameData,
        world: &World,
        number: u32,
        passes: u32,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let cast = match self.cast.take() {
            Some(cast) if cast.sky.area == world.area && cast.number == number => cast,
            _ => Cast::load(data, world.area, number)?,
        };

        let commands = cast.commands(clock(world, layer), passes, layer);
        self.cast = Some(cast);
        Ok(commands)
    }

    /// Returns the picture that the commands of a screen make.
    pub fn record(
        &mut self,
        world: &World,
        commands: Vec<Command>,
        layer: usize,
    ) -> Option<SpaceScene> {
        let cast = self.cast.as_mut()?;

        // The colours only change along with the lower screen.
        let clock = clock(world, layer);
        cast.glimmer
            .show(Arc::make_mut(&mut cast.sky.memory), Some(clock));
        Some(cast.sky.record(commands))
    }
}

/// Returns the clock for a screen. The original counts a picture of the upper one after it has
/// drawn it.
pub fn clock(world: &World, layer: usize) -> u32 {
    world.clock.wrapping_sub(u32::from(layer == UPPER))
}
