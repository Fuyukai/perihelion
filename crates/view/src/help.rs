use std::{collections::BTreeMap, sync::Arc};

use perihelion_game::{Game, GameData, HelpLook, HelpScreen};
use perihelion_graphics::{
    Backdrop, Backing, Camera, Command, Fade, Geometry, Lens, List, Picture, Plane, SpaceScene,
    SpriteSheet, TextureMemory, Window,
};

use crate::{
    Shot, ViewError,
    panel::{look, paint},
    props::{Prop, Shelf, aim, load_prop, look_through, reset, shine, stand},
    showroom::blend,
    sky::{LENS, UPPER, WHOLE_SCREEN, light},
    stage::load,
};

const FRAME_PRIORITY: u8 = 2;
const FRAME_BANK: u8 = 0;
const LIST_PRIORITY: u8 = 2;
const LIST_BANK: u8 = 3;
const LOWER_ROW: i32 = 32;
const ROW_HEIGHT: i32 = 24;

const NEAR_LENS: Lens = Lens {
    angle: [0x2c7, 0xd1b],
    shift: 0,
    ..LENS
};
/// How far the picture of the lower screen is below that of the upper one.
const LOWER_SHIFT: i32 = -304;

/// The room with the robot that explains everything.
#[derive(Debug)]
struct Room {
    props: Vec<Prop>,
    memory: Arc<TextureMemory>,
    engine: Geometry,
}

impl Room {
    fn load(data: &GameData) -> Result<Self, ViewError> {
        const NAMES: [(&str, bool); 3] = [("W069", true), ("W070", true), ("W071", false)];

        let mut memory = TextureMemory::default();
        let mut shelf = Shelf {
            texels: 0,
            palette: 0,
            is_reversed: false,
        };
        let mut skins = BTreeMap::new();
        let props = NAMES
            .into_iter()
            .map(|(name, moves)| load_prop(data, name, moves, &mut memory, &mut shelf, &mut skins))
            .collect::<Result<_, _>>()?;

        let mut engine = Geometry::default();
        for command in shine(0, light()) {
            engine.run(&command);
        }

        Ok(Self {
            props,
            memory: Arc::new(memory),
            engine,
        })
    }

    /// Returns the commands that draw a screen, after a number of passes.
    fn commands(&self, passes: u32, layer: usize) -> Vec<Command> {
        const TARGET: [i32; 3] = [-16_928, 3066, 32_321];
        const ANGLES: [u16; 2] = [0xfce0, 0xebb0];
        const DISTANCE: i32 = 0x1000;

        let camera = Camera::around(TARGET, ANGLES, DISTANCE);
        let lens = Lens {
            shift: if layer == UPPER { 0 } else { LOWER_SHIFT },
            ..NEAR_LENS
        };

        let mut commands = vec![Command::Viewport(WHOLE_SCREEN)];
        commands.extend(look_through(&lens));
        commands.extend(reset());
        commands.extend(aim(&camera));
        for prop in &self.props {
            let poses = stand(prop, Some((0, passes)), [0; 3], 0);
            prop.model
                .draw(&poses, &camera, prop.skin, None, &mut commands);
        }
        commands.push(Command::Swap);
        commands
    }

    /// Returns the picture that commands make.
    fn record(&mut self, game: &Game, commands: Vec<Command>) -> SpaceScene {
        let backing = Backing {
            colour: 0,
            alpha: 31,
            highlights: game.world.area.highlights,
            outlines: None,
            fog: None,
        };
        self.engine.record(commands, &self.memory, backing)
    }
}

/// Draws the help.
#[derive(Debug)]
pub struct HelpView {
    frame: Backdrop,
    list: Backdrop,
    signs: SpriteSheet,
    room: Option<Room>,
}

impl HelpView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/H000OBJ.obd";

        Ok(Self {
            frame: load(data, "H000BG1")?,
            list: load(data, "H000BG2")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            room: None,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        help: &HelpScreen,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, help, layer)?;
        let scene = self.room.as_mut().map(|room| room.record(game, commands));

        let mut frame = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        let mut picture = Picture::default();
        picture.plane_palette.load(FRAME_BANK, &self.frame.palette);
        if layer == UPPER {
            picture.planes.push((frame, Fade::default()));
            return Ok(Shot::new(scene, picture));
        }

        frame.scroll[1] = LOWER_ROW * 8;
        self.show_buttons(&mut frame, help);
        picture.planes.push((frame, Fade::default()));
        picture.planes.push((self.list(help), Fade::default()));
        picture.plane_palette.load(LIST_BANK, &self.list.palette);

        self.show_signs(&mut picture, help);
        Ok(Shot::new(scene, picture))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        help: &HelpScreen,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let room = match self.room.take() {
            Some(room) => room,
            None => Room::load(data)?,
        };

        Ok(self.room.insert(room).commands(help.passes, layer))
    }

    fn show_buttons(&self, plane: &mut Plane, help: &HelpScreen) {
        const UP: i32 = 0;
        const DOWN: i32 = 3;
        const EXIT: i32 = 6;
        const BACK: i32 = 8;

        let buttons = &help.buttons;
        for (ready, button) in [
            (UP, buttons.up),
            (DOWN, buttons.down),
            (EXIT, buttons.exit),
            (BACK, buttons.back),
        ] {
            paint(
                &self.frame,
                plane,
                look(ready, button),
                button.age,
                [0, LOWER_ROW],
            );
        }
    }

    /// Returns the plane with the articles.
    fn list(&self, help: &HelpScreen) -> Plane {
        const FIRST: i32 = 10;
        const LOOK_COUNT: i32 = 3;
        const COLUMN: i32 = 17;

        let mut plane = self.list.plane(LIST_PRIORITY, LIST_BANK);
        let position = help.article_list.position;
        let scroll = position % ROW_HEIGHT;
        plane.scroll[1] = scroll;
        plane.window = Some(window());
        plane.list = Some(List {
            passed: position - scroll,
            start: 0,
        });

        for (label, y) in help.rows.iter().zip((1..).step_by(3)) {
            let Some(label) = label else {
                continue;
            };
            let look = match label.look {
                HelpLook::Ready => 0,
                HelpLook::Chosen => 1,
                HelpLook::Unknown => 2,
            };
            let number = i32::try_from(label.article.number()).unwrap_or_default();
            let animation = FIRST + number * LOOK_COUNT + look;
            paint(&self.list, &mut plane, animation, label.age, [COLUMN, y]);
        }

        plane
    }

    /// Puts the names of topics in front of everything else.
    fn show_signs(&self, picture: &mut Picture, help: &HelpScreen) {
        const UNKNOWN: usize = 28;

        let objects = help.signs.iter().flat_map(|sign| {
            let animation = match sign.look {
                HelpLook::Ready => sign.topic * 2,
                HelpLook::Chosen => sign.topic * 2 + 1,
                HelpLook::Unknown => UNKNOWN,
            };
            self.signs.objects(animation, sign.age, sign.at)
        });
        picture.objects = objects.collect();
        picture.object_tiles = self.signs.tiles.clone();
        picture.object_window = Some(window());
        picture.object_glow = Some(blend(help.fade));
        picture.object_palette.load(0, &self.signs.palette);
    }
}

/// Returns the part of the lower screen in which the lists show.
fn window() -> Window {
    Window::Within([0..255, 0x20..0x98])
}
