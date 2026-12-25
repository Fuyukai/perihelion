use perihelion_game::{Category, Details, Face, Game, GameData, Library, Light, Record};
use perihelion_graphics::{Backdrop, Command, Fade, List, Picture, Plane, SpriteSheet, Window};

use crate::{
    Shot, ViewError,
    panel::{number, paint, play},
    preview::{self, LENS, Preview, Stance, near},
    props::{aim, look_through, shine},
    sky::UPPER,
    stage::load,
};

const LIGHT_DIRECTION: [i32; 3] = [0x999, -0xb33, -0x199];
const LIGHT_COLOUR: [i32; 3] = [31; 3];

const LIST_PRIORITY: u8 = 0;
const FRAME_PRIORITY: u8 = 1;
const GRID_PRIORITY: u8 = 2;
const FRAME_BANK: u8 = 0;
const GRID_BANK: u8 = 3;
const LIST_BANK: u8 = 4;

/// Draws the database.
#[derive(Debug)]
pub struct LibraryView {
    frame: Backdrop,
    grid: Backdrop,
    signs: SpriteSheet,
    /// The list of the category that was open last.
    list: Option<(Category, Backdrop)>,
    /// The picture of the last record that has one, if it is of the category that is open.
    portrait: Option<(Record, Backdrop)>,
    preview: Preview,
}

impl LibraryView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/ZA000OBJ.obd";

        Ok(Self {
            frame: load(data, "ZA000BG1")?,
            grid: load(data, "ZA000BG2")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            list: None,
            portrait: None,
            preview: Preview::new(data)?,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        library: &Library,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let category = library.category;
        if self.list.as_ref().is_none_or(|(old, _)| *old != category) {
            let name = format!("ZA00{}BG3", category as u8);
            self.list = Some((category, load(data, &name)?));
            self.portrait = None;
        }

        let commands = self.commands(data, game, library, layer)?;
        let scene = self.preview.record(game, commands);
        Ok(Shot::new(Some(scene), self.picture(library, layer)))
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

        let shown = library
            .shown
            .and_then(|at| library.records.get(at))
            .copied();
        if let Some(record) = shown {
            self.load(data, record)?;
        }

        let stance = shown.filter(|_| !library.is_loading).and_then(|record| {
            let scale = match record.details {
                Details::Ship { scale, .. } => Some(scale),
                Details::Fighter { .. } => None,
                Details::Person { .. } | Details::Place => return None,
            };
            Some(Stance {
                distance: library.distance,
                spin: library.spin,
                scale,
                finish: None,
            })
        });

        commands.extend(preview::start());
        commands.extend(shine(0, light));
        commands.extend(look_through(&LENS));
        self.preview.show_space(library.upper_passes, &mut commands);
        if let Some(stance) = stance {
            commands.extend(aim(&near()));
            self.preview.show_model(game, stance, &mut commands);
        }
        commands.push(Command::Swap);
        Ok(commands)
    }

    /// Loads the model or the picture of a record.
    fn load(&mut self, data: &GameData, record: Record) -> Result<(), ViewError> {
        let row = record.row;
        let name = match record.details {
            Details::Ship { .. } => return self.preview.load(data, format!("S{row:03}"), true),
            Details::Fighter { .. } => return self.preview.load(data, format!("R{row:03}"), false),
            Details::Person { portrait, .. } => format!("FACE{portrait:03}BG"),
            Details::Place => format!("ZA{row:03}"),
        };

        if self.portrait.as_ref().is_none_or(|(old, _)| *old != record) {
            self.portrait = Some((record, load(data, &name)?));
        }
        Ok(())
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
        if let Some((_, portrait)) = &self.portrait {
            portrait.replace_tiles(&mut list, 0);
            palette.load(LIST_BANK, &portrait.palette);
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
            play(
                &self.grid,
                &mut plane,
                animation,
                library.passes - 1,
                [0, 0],
            );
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
            play(
                &self.frame,
                &mut plane,
                animation,
                age.saturating_sub(1),
                [0, 0],
            );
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
    plane.list = Some(List {
        passed: library.scroller.position - scroll,
        start: LOWER_TOP,
    });
    plane.window = Some(Window::Within([0x70..0xf0, 0x20..0x98]));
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
