use perihelion_game::{Face, Game, GameData, Label, Page, TitleMenu};
use perihelion_graphics::{Backdrop, Command, Fade, Lens, Picture, Plane, SpaceFrame};

use crate::{
    ViewError,
    panel::paint,
    props::{look_through, stand},
    sky::{Sky, UPPER},
    stage::load,
};

const CUBE: &str = "X376";
const CUBE_POSITION: [i32; 3] = [0, 20_000, 0];
const CUBE_LENS: Lens = Lens {
    angle: [0x579, 0xf09],
    range: [0x800, 0x6_4000],
    scale: 0xa000,
    aspect: 0x1555,
    shift: 0,
};

const FRAME_PRIORITY: u8 = 2;
const MENU_PRIORITY: u8 = 1;
const DATABASE_PRIORITY: u8 = 0;
const FRAME_BANK: u8 = 0;
const MENU_BANK: u8 = 3;
const DATABASE_BANK: u8 = 6;

/// Draws the title menu.
#[derive(Debug)]
pub struct TitleMenuView {
    frame: Backdrop,
    menu: Backdrop,
    database: Backdrop,
    sky: Option<Box<Sky>>,
}

impl TitleMenuView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            frame: load(data, "TITLE000BG1")?,
            menu: load(data, "TITLE000BG2")?,
            database: load(data, "TITLE000BG3")?,
            sky: None,
        })
    }

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        menu: &TitleMenu,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let commands = self.commands(data, game, menu, layer)?;
        if let Some(sky) = &mut self.sky {
            sky.prepare(&commands, layer);
        }

        Ok(self.picture(menu, layer))
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        self.sky
            .as_ref()
            .map(|sky| sky.draw(layer))
            .unwrap_or_default()
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        menu: &TitleMenu,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let area = game.world.area;
        let sky = match self.sky.take() {
            Some(sky) if sky.area == area => sky,
            _ => Box::new(Sky::load(data, area, &[CUBE], false)?),
        };

        // The original counts a picture of the upper screen after it has drawn it.
        let clock = game.world.clock.wrapping_sub(u32::from(layer == UPPER));
        let mut commands = sky.commands(menu.passes, clock, layer);
        if layer == UPPER {
            commands.extend(look_through(&CUBE_LENS));
            let cube = &sky.props[0];
            let poses = stand(cube, None, CUBE_POSITION, menu.angle);
            cube.model
                .draw(&poses, &Sky::camera(), cube.skin, None, &mut commands);
        }
        commands.push(Command::Swap);

        self.sky = Some(sky);
        Ok(commands)
    }

    fn picture(&self, menu: &TitleMenu, layer: usize) -> Picture {
        const LOWER_TOP: i32 = 256;

        let mut picture = Picture::default();
        let mut frame = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);

        if layer != UPPER {
            frame.scroll[1] = LOWER_TOP;
            picture.planes = self.lists(menu);
        }
        picture.planes.push((frame, Fade::default()));

        let palette = &mut picture.plane_palette;
        palette.load(FRAME_BANK, &self.frame.palette);
        palette.load(MENU_BANK, &self.menu.palette);
        palette.load(DATABASE_BANK, &self.database.palette);
        picture
    }

    /// Writes the lists, of which the database appears over the main menu.
    fn lists(&self, menu: &TitleMenu) -> Vec<(Plane, Fade)> {
        const FULL: i32 = 16;

        let mut database = self.database.plane(DATABASE_PRIORITY, DATABASE_BANK);
        write(&self.database, &mut database, &menu.categories);
        database.glow = Some([menu.blend.min(FULL), (31 - menu.blend).min(FULL)]);
        let mut planes = vec![(database, Fade::default())];

        if menu.page != Page::Database {
            let mut main = self.menu.plane(MENU_PRIORITY, MENU_BANK);
            write(&self.menu, &mut main, &menu.entries);
            planes.push((main, Fade::default()));
        }
        planes
    }
}

/// Writes the entries of a list, for each of which there are two animations.
fn write(backdrop: &Backdrop, plane: &mut Plane, labels: &[Label]) {
    const LEFT: i32 = 16;
    const TOP: i32 = 7;
    const HEIGHT: i32 = 3;

    for (animation, label) in (0..).step_by(2).zip(labels) {
        let Some(row) = label.row else {
            continue;
        };

        let animation = match label.button.face {
            Face::Pressed => animation + 1,
            Face::Ready | Face::Off => animation,
        };
        let y = (i32::from(row) - 1) * HEIGHT + TOP;
        paint(backdrop, plane, animation, label.button.age, [LEFT, y]);
    }
}
