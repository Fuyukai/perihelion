//! Space behind a screen that compares two things: a chart with both, and the model of one of them.

use std::{collections::BTreeMap, sync::Arc};

use perihelion_fixed::sine_cosine;
use perihelion_game::{Area, Game, GameData, Light, Turntable};
use perihelion_graphics::{Camera, Command, Lens, Matrix, MatrixMode, Primitive, Skin, SpaceScene};

use crate::{
    ViewError,
    props::{Prop, Shelf, aim, load_prop, look_through, reset, stand},
    showroom::SHIFTS,
    sky::{Sky, UPPER, WHOLE_SCREEN},
    station::clock,
};

const CHART_LENS: Lens = Lens {
    angle: [0x165, 0xff0],
    range: [0x200, 0x6_4000],
    scale: 0x1000,
    aspect: 0x1555,
    shift: 0,
};
/// How far away the camera in front of the chart is, and where the chart is.
const CHART_DISTANCE: i32 = 0x100;
const CHART_AT: [i32; 3] = [0x1dd0, -0x10f0, 0];

/// Where the upper screen shows the model, and how.
const MODEL_VIEW: [u8; 4] = [3, 111, 107, 179];
const MODEL_LENS: Lens = Lens {
    angle: [711, 0xfc2],
    range: [0x800, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};
const MODEL_DISTANCE: i32 = 0x100;
const MODEL_AT: [i32; 3] = [0, 0, -0x8000];

/// Colours on the chart: of what the ship has, and of what the upper screen is about.
pub const OWN_COLOUR: [u16; 3] = [0xc, 0x1c, 0x1f];
pub const OFFER_COLOUR: [u16; 3] = [0x17, 0x1f, 0xf];

/// What a screen shows in space.
#[derive(Debug)]
pub struct ChartPlan {
    /// Names of the models in the order in which they load. The first one is the chart.
    pub models: [&'static str; 3],
    /// Which of them turns.
    pub exhibit: usize,
    /// Which of them is the grid behind that one.
    pub grid: usize,
    /// The number of the model that turns at first.
    pub number: i32,
    /// The letter in front of such numbers.
    pub letter: char,
    /// Where the camera in front of the chart looks.
    pub target: [i32; 3],
    /// The directions of the corners.
    pub angles: &'static [u16],
}

/// Lines around the middle of the chart, by the distances of the corners.
#[derive(Debug, Clone)]
pub struct Figure {
    /// The distances.
    pub lengths: Vec<i32>,
    /// The colour of the lines.
    pub colour: [u16; 3],
}

/// Everything in space.
#[derive(Debug)]
struct Cast {
    sky: Box<Sky>,
    light: Light,
    /// The number of the model that turns, and where the textures of such models go.
    number: i32,
    skin: Skin,
}

/// A chart and a model in space.
#[derive(Debug)]
pub struct Chart {
    plan: &'static ChartPlan,
    cast: Option<Cast>,
}

impl Chart {
    /// Creates one without anything loaded.
    pub const fn new(plan: &'static ChartPlan) -> Self {
        Self { plan, cast: None }
    }

    /// Returns a scene from the commands that draw it, on the screen that shows it.
    pub fn record(&mut self, commands: Vec<Command>, layer: usize) -> Option<SpaceScene> {
        // The original draws a scene for the lower screen too, but does not show it.
        let cast = self.cast.as_mut().filter(|_| layer == UPPER);
        cast.map(|cast| cast.sky.record(commands))
    }

    /// Returns the commands that draw a screen, after a number of passes. The model only
    /// shows with `true`.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        passes: u32,
        (model, has_model): (Turntable, bool),
        figures: &[Figure],
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let area = game.world.area;
        let light = game.world.site.orbit.light;
        let mut cast = match self.cast.take() {
            Some(cast) if cast.sky.area == area && cast.light == light => cast,
            _ => Cast::load(data, self.plan, area, light)?,
        };

        let mut commands = cast.sky.commands(passes, clock(&game.world, layer), layer);
        if layer == UPPER {
            cast.swap(data, self.plan, model.number)?;
            cast.show_chart(self.plan, passes, figures, &mut commands);
            cast.show_model(self.plan, has_model.then_some(model.angle), &mut commands);
        }
        commands.push(Command::Swap);
        self.cast = Some(cast);
        Ok(commands)
    }
}

impl Cast {
    const CHART: usize = 0;

    fn load(
        data: &GameData,
        plan: &ChartPlan,
        area: Area,
        light: Light,
    ) -> Result<Self, ViewError> {
        const EFFECTS: [&str; 5] = ["E000", "E001", "E002", "E003", "E004"];

        let mut sky = Sky::load(data, area, &plan.models, &EFFECTS)?;
        sky.shifts = SHIFTS;
        sky.light(light);

        Ok(Self {
            skin: sky.props[plan.exhibit].skin,
            sky: Box::new(sky),
            light,
            number: plan.number,
        })
    }

    /// Loads the model with a number in place of the last one, unless it is there.
    fn swap(&mut self, data: &GameData, plan: &ChartPlan, number: i32) -> Result<(), ViewError> {
        if self.number == number {
            return Ok(());
        }

        let mut shelf = Shelf {
            texels: self.skin.texels(),
            palette: self.skin.colours(),
            is_reversed: false,
        };
        let memory = Arc::make_mut(&mut self.sky.memory);
        let skins = &mut BTreeMap::new();
        let name = format!("{}{number:03}", plan.letter);
        self.sky.props[plan.exhibit] = load_prop(data, &name, false, memory, &mut shelf, skins)?;
        self.number = number;
        Ok(())
    }

    /// Adds the commands that draw the chart.
    fn show_chart(
        &self,
        plan: &ChartPlan,
        passes: u32,
        figures: &[Figure],
        commands: &mut Vec<Command>,
    ) {
        /// The original moves the chart to its place after it has drawn the first lines.
        const FIRST_PASSES: u32 = 2;

        let camera = Camera::around(plan.target, [0; 2], CHART_DISTANCE);
        commands.extend(reset());
        commands.push(Command::Viewport(WHOLE_SCREEN));
        commands.extend(aim(&camera));
        commands.extend(look_through(&CHART_LENS));

        let place = if passes <= FIRST_PASSES {
            [0; 3]
        } else {
            CHART_AT
        };
        commands.extend(prepare_lines(&camera, place));
        for figure in figures {
            draw_figure(plan.angles, figure, commands);
        }

        commands.extend(reset());
        commands.extend(aim(&camera));
        show(&self.sky.props[Self::CHART], CHART_AT, 0, &camera, commands);
    }

    /// Adds the commands that draw the model, if it shows, and the grid behind it.
    fn show_model(&self, plan: &ChartPlan, angle: Option<u16>, commands: &mut Vec<Command>) {
        let camera = Camera::around([0; 3], [0; 2], MODEL_DISTANCE);
        commands.extend(aim(&camera));
        commands.push(Command::Viewport(MODEL_VIEW));
        commands.extend(look_through(&MODEL_LENS));

        let props = &self.sky.props;
        if let Some(angle) = angle {
            show(&props[plan.exhibit], MODEL_AT, angle, &camera, commands);
        }
        show(&props[plan.grid], [0; 3], 0, &camera, commands);
    }
}

fn show(prop: &Prop, position: [i32; 3], angle: u16, camera: &Camera, commands: &mut Vec<Command>) {
    let poses = stand(prop, None, position, angle);
    prop.model.draw(&poses, camera, prop.skin, None, commands);
}

/// Returns the commands before lines around a place.
fn prepare_lines(camera: &Camera, [x, y, z]: [i32; 3]) -> [Command; 11] {
    let look = Matrix::from_rows(&camera.rows);
    let mut shift = Matrix::IDENTITY;
    shift.0[3][..3].copy_from_slice(&[x, y, z]);

    [
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Mode(MatrixMode::Position),
        Command::Load(look.into()),
        Command::Store(0),
        Command::Texture(0),
        Command::DiffuseAmbient(0xd294),
        Command::Attributes(0x10_00c0),
        Command::Mode(MatrixMode::PositionAndDirection),
        Command::Mode(MatrixMode::Position),
        Command::Load(look.then(&shift).into()),
        Command::Store(0),
    ]
}

/// Returns how far a corner is from the middle of the chart, for a value and the range of these.
pub const fn reach(value: i32, [least, most]: [i32; 2]) -> i32 {
    (value - least) * LONGEST / (most - least)
}

/// How far corners are from the middle at most.
pub const LONGEST: i32 = 2000;

/// Adds the commands that draw lines between corners.
fn draw_figure(angles: &[u16], figure: &Figure, commands: &mut Vec<Command>) {
    const OPAQUE: u32 = 0x8000;

    let [red, green, blue] = figure.colour;
    let colour = u32::from(red | green << 5 | blue << 10);
    commands.push(Command::DiffuseAmbient(colour | colour << 16 | OPAQUE));
    commands.push(Command::SpecularEmission(colour | colour << 16));

    let corners: Vec<[i32; 2]> = angles
        .iter()
        .zip(&figure.lengths)
        .map(|(angle, length)| sine_cosine(*angle).map(|share| (length * share) >> 12))
        .collect();
    for (at, corner) in corners.iter().enumerate() {
        draw_line(*corner, corners[(at + 1) % corners.len()], commands);
    }
}

/// Adds the commands that draw a line, which is as thick in each direction.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the original writes coordinates with 16 bits"
)]
fn draw_line(from: [i32; 2], to: [i32; 2], commands: &mut Vec<Command>) {
    const WIDTH: i32 = 5;

    commands.push(Command::Begin(Primitive::Quads));
    for [across, up, deep] in [[0, WIDTH, 0], [WIDTH, 0, 0], [0, 0, WIDTH]] {
        for ([x, y], side) in [(from, 1), (to, 1), (to, -1), (from, -1)] {
            let point = [x + side * across, y + side * up, side * deep];
            commands.push(Command::Vertex(point.map(|value| Some(value as i16))));
        }
    }
    commands.push(Command::End);
}
