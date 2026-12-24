use std::collections::BTreeMap;

use perihelion_game::{Category, Details, Face, Game, GameData, Library, Light, Record};
use perihelion_graphics::{
    Backdrop, Backing, Camera, Command, Fade, Geometry, Lens, Picture, Plane, Pose, SpaceFrame,
    SpriteSheet, TextureMemory, draw,
};

use crate::{
    ViewError,
    glimmer::Glimmer,
    panel::{number, paint, play},
    props::{Prop, Shelf, aim, load_prop, look_through, reset, shine, stand},
    sky::UPPER,
    stage::load,
};

const LENS: Lens = Lens {
    angle: [0x2c7, 0xfc2],
    range: [0x800, 0x12_c000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};
const LIGHT_DIRECTION: [i32; 3] = [0x999, -0xb33, -0x199];
const LIGHT_COLOUR: [i32; 3] = [31; 3];
const WHOLE_SCREEN: [u8; 4] = [0, 0, 255, 191];

/// Distances of the camera from what is far away, and from the model.
const FAR: i32 = 0xffff;
const NEAR: i32 = 256;
/// How far the model turns with the clock.
const TURN: u32 = 0x32;

const LIST_PRIORITY: u8 = 0;
const FRAME_PRIORITY: u8 = 1;
const GRID_PRIORITY: u8 = 2;
const FRAME_BANK: u8 = 0;
const GRID_BANK: u8 = 3;
const LIST_BANK: u8 = 4;

/// Lines around ships, of which only the first eight groups have a colour of their own.
const OUTLINES: [u16; 8] = {
    let mut colours = [0x7720; 8];
    colours[0] = 0;
    colours
};

/// The model or the picture of a record.
#[derive(Debug)]
enum Exhibit {
    Model {
        prop: Box<Prop>,
        lights: Option<Glimmer>,
    },
    Picture(Box<Backdrop>),
}

impl Exhibit {
    fn load(
        data: &GameData,
        record: Record,
        memory: &mut TextureMemory,
        mut place: Shelf,
    ) -> Result<Self, ViewError> {
        let row = record.row;
        let is_ship = matches!(record.details, Details::Ship { .. });
        let mut model = |name: String| {
            let skins = &mut BTreeMap::new();
            let prop = load_prop(data, &name, false, memory, &mut place, skins)?;
            Ok(Self::Model {
                lights: is_ship.then(|| Glimmer::ship(memory, prop.skin)),
                prop: Box::new(prop),
            })
        };
        let picture =
            |name: String| load(data, &name).map(|picture| Self::Picture(Box::new(picture)));

        match record.details {
            Details::Ship { .. } => model(format!("S{row:03}")),
            Details::Fighter { .. } => model(format!("R{row:03}")),
            Details::Person { portrait, .. } => picture(format!("FACE{portrait:03}BG")),
            Details::Place => picture(format!("ZA{row:03}")),
        }
    }
}

/// Draws the database.
#[derive(Debug)]
pub struct LibraryView {
    frame: Backdrop,
    grid: Backdrop,
    signs: SpriteSheet,
    /// The list of the category that was open last.
    list: Option<(Category, Backdrop)>,
    exhibit: Option<(Record, Exhibit)>,
    /// What is far away.
    space: Prop,
    memory: TextureMemory,
    /// Where the texture of the model goes.
    place: Shelf,
    /// Colours of highlights.
    highlights: [u16; 32],
    engine: Geometry,
    /// The geometry engine with the polygons of each screen.
    prepared: [Geometry; 2],
}

impl LibraryView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/ZA000OBJ.obd";
        /// Effects, which take up memory.
        const EFFECTS: [&str; 5] = ["E000", "E001", "E002", "E003", "E004"];

        let mut memory = TextureMemory::default();
        let mut place = Shelf {
            texels: 0,
            palette: 0,
            is_reversed: false,
        };
        let mut skins = BTreeMap::new();
        let space = load_prop(data, "A010", true, &mut memory, &mut place, &mut skins)?;
        for name in EFFECTS {
            load_prop(data, name, false, &mut memory, &mut place, &mut skins)?;
        }

        Ok(Self {
            frame: load(data, "ZA000BG1")?,
            grid: load(data, "ZA000BG2")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            list: None,
            exhibit: None,
            space,
            memory,
            place,
            highlights: [0; 32],
            engine: Geometry::default(),
            prepared: <[Geometry; 2]>::default(),
        })
    }

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        library: &Library,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let category = library.category;
        if self.list.as_ref().is_none_or(|(old, _)| *old != category) {
            let name = format!("ZA00{}BG3", category as u8);
            self.list = Some((category, load(data, &name)?));
        }

        for command in self.commands(data, game, library, layer)? {
            self.engine.run(&command);
        }
        self.prepared[layer].clone_from(&self.engine);

        if let Some((
            _,
            Exhibit::Model {
                lights: Some(lights),
                ..
            },
        )) = &self.exhibit
        {
            let clock = game.world.clock.wrapping_sub(1);
            lights.show(&mut self.memory, Some(clock));
        }

        self.highlights = game.world.area.highlights;
        Ok(self.picture(library, layer))
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        let backing = Backing {
            colour: 0,
            alpha: 31,
            highlights: self.highlights,
            outlines: Some(OUTLINES),
            fog: None,
        };
        draw(&self.prepared[layer], &self.memory, &backing)
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        library: &Library,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let light = Light::new(LIGHT_DIRECTION, LIGHT_COLOUR);
        let mut commands = shine(0, light).to_vec();
        if layer != UPPER {
            commands.push(Command::Swap);
            return Ok(commands);
        }

        let shown = library.shown.and_then(|at| library.records.get(at));
        if let Some(record) = shown.filter(|record| self.is_missing(record)) {
            let exhibit = Exhibit::load(data, *record, &mut self.memory, self.place)?;
            self.exhibit = Some((*record, exhibit));
        }

        commands.extend(reset());
        commands.push(Command::Viewport(WHOLE_SCREEN));
        commands.extend(shine(0, light));
        commands.extend(look_through(&LENS));

        let camera = Camera::around([0; 3], [0; 2], FAR);
        commands.extend(aim(&camera));
        let motion = Some((0, library.upper_passes));
        let poses = stand(&self.space, motion, camera.eye, 0);
        self.space
            .model
            .draw(&poses, &camera, self.space.skin, None, &mut commands);

        // The original counts a picture of the upper screen after it has drawn it.
        let clock = game.world.clock.wrapping_sub(1);
        if let Some((record, Exhibit::Model { prop, .. })) = &self.exhibit
            && !library.is_loading
        {
            let camera = Camera::around([0; 3], [0; 2], NEAR);
            commands.extend(aim(&camera));
            let poses = pose(prop, record, library, clock);
            prop.model
                .draw(&poses, &camera, prop.skin, None, &mut commands);
        }
        commands.push(Command::Swap);
        Ok(commands)
    }

    /// Tells whether the model or the picture of a record has to be loaded.
    fn is_missing(&self, record: &Record) -> bool {
        self.exhibit.as_ref().is_none_or(|(old, _)| old != record)
    }

    fn picture(&self, library: &Library, layer: usize) -> Picture {
        let mut picture = Picture::default();
        let Some((_, backdrop)) = &self.list else {
            return picture;
        };
        let mut list = backdrop.plane(LIST_PRIORITY, LIST_BANK);

        if layer == UPPER {
            if let Some(record) = library.records.get(library.named) {
                describe(backdrop, &mut list, record);
            }
            picture.planes.push((self.grid(library), Fade::default()));
        } else {
            write_rows(backdrop, &mut list, library);
            picture.planes.push((self.frame(library), Fade::default()));
            picture.object_tiles.clone_from(&self.signs.tiles);
            picture.objects = {
                let knob = usize::from(library.scroller.is_fixed());
                let at = [0xf0, library.scroller.knob()];
                self.signs.objects(knob, 0, at).collect()
            };
            picture.object_palette.load(0, &self.signs.palette);
        }

        let palette = &mut picture.plane_palette;
        palette.load(FRAME_BANK, &self.frame.palette);
        palette.load(GRID_BANK, &self.grid.palette);
        palette.load(LIST_BANK, &backdrop.palette);
        if let Some((_, Exhibit::Picture(exhibit))) = &self.exhibit {
            exhibit.replace_tiles(&mut list, 0);
            palette.load(LIST_BANK, &exhibit.palette);
        }

        picture.planes.push((list, Fade::default()));
        picture
    }

    /// Returns the lines over space.
    fn grid(&self, library: &Library) -> Plane {
        const ANIMATIONS: [usize; 2] = [0, 8];

        let mut plane = self.grid.plane(GRID_PRIORITY, GRID_BANK);
        plane.glow = Some([10, 16]);
        for animation in ANIMATIONS {
            play(&self.grid, &mut plane, animation, library.passes - 1);
        }
        plane
    }

    /// Writes the buttons, the category, and how much the player has seen.
    fn frame(&self, library: &Library) -> Plane {
        const INFO: i32 = 0xe;
        const BACK: i32 = 0x10;
        const CATEGORIES: i32 = 0x15;
        const SIGNS: [usize; 2] = [0x1d, 0x1e];
        const SHARE_AT: [i32; 2] = [3, 0x10];

        let mut plane = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        let age = library.passes - 1;

        for (animation, button) in [(INFO, library.info), (BACK, library.back)] {
            let pressed = i32::from(button.face == Face::Pressed);
            let animation = animation + pressed;
            paint(&self.frame, &mut plane, animation, button.age, [0, 0]);
        }
        let category = CATEGORIES + i32::from(library.category as u8);
        paint(&self.frame, &mut plane, category, age, [0, 0]);
        // Signs that start again are a pass behind.
        for animation in SIGNS {
            play(&self.frame, &mut plane, animation, age.saturating_sub(1));
        }

        // Each digit is two tiles wide.
        let [left, y] = SHARE_AT;
        let mut show = |animation: i32, [x, y]: [i32; 2]| {
            let at = [left + (x - left) * 2, y];
            paint(&self.frame, &mut plane, animation, 0, at);
        };
        number(&mut show, library.share, 3, 1, [left, y]);
        plane
    }
}

/// Returns the pose of a model that turns with the clock.
fn pose(prop: &Prop, record: &Record, library: &Library, clock: u32) -> Vec<Pose> {
    let angle = clock.wrapping_mul(TURN).wrapping_add_signed(library.spin) as u16;
    let mut poses = stand(prop, None, [0, 0, library.distance], angle);

    if let Details::Ship { scale, .. } = record.details
        && let Some(root) = poses.first_mut()
    {
        root.scale = [scale; 3];
    }
    poses
}

/// Writes the name of a record, and what is known of it.
fn describe(backdrop: &Backdrop, plane: &mut Plane, record: &Record) {
    const NAMES: i32 = 0x2e;
    const KINDS: i32 = 0xe;
    const SEXES: i32 = 0x1d;
    const NOTES: i32 = 0x9d;
    const ZERO: i32 = 1;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    let name = NAMES + record.row;

    match record.details {
        Details::Ship { size, .. } | Details::Fighter { size } => {
            show(name, [1, 1]);
            if let Details::Ship { kind, .. } = record.details {
                show(KINDS + kind, [0xd, 1]);
            }
            for (value, y) in size.into_iter().zip(0x12..) {
                number(&mut show, value, 5, ZERO, [0x18, y]);
            }
        }
        Details::Person { sex, years, .. } => {
            show(name, [0, 1]);
            show(SEXES + sex, [0x1b, 0x12]);
            number(&mut show, years, 2, ZERO, [0x1b, 0x14]);
        }
        Details::Place => {
            show(name, [0, 1]);
            show(NOTES + record.row, [0x10, 0x13]);
        }
    }
}

/// Writes the part of the list that is in view.
fn write_rows(backdrop: &Backdrop, plane: &mut Plane, library: &Library) {
    const PANELS: i32 = 0x22;
    const NAMES: [i32; 2] = [0x161, 0x294];
    const KINDS: i32 = 0x15;
    const TOP: i32 = 0x24;
    const HEIGHT: i32 = 3;
    const LEFT: i32 = 0xe;
    const LOWER_TOP: i32 = 256;

    let (rows, scroll) = library.rows();
    plane.scroll[1] = LOWER_TOP + scroll;
    plane.window = Some([0x70..0xf0, 0x20..0x98]);
    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);

    for (position, y) in rows.into_iter().zip((TOP..).step_by(HEIGHT as usize)) {
        let Some(record) = library.records.get(position) else {
            show(NAMES[0], [LEFT, y]);
            continue;
        };

        let is_selected = position == library.listed;
        show(PANELS + i32::from(is_selected), [LEFT, y]);
        let names = NAMES[usize::from(is_selected)];
        show(names + record.row, [LEFT + 2, y]);
        if let Details::Ship { kind, .. } = record.details {
            let kind = KINDS + kind * 2 + i32::from(is_selected);
            show(kind, [LEFT + 2, y + 2]);
        }
    }
}
