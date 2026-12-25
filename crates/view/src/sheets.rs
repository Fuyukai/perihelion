use perihelion_game::{Drawer, DrawerStage, GameData};
use perihelion_graphics::{Backdrop, Fade, List, Picture, Plane, SpriteSheet, Window};

use crate::{
    ViewError,
    showroom::{Sign, blend, knob},
    stage::load,
};

const LIST_PRIORITY: u8 = 0;
const MENU_PRIORITY: u8 = 1;
const FRAME_PRIORITY: u8 = 2;

/// Where the lower screen starts on planes for both.
const LOWER_TOP: i32 = 256;
const ROW_HEIGHT: i32 = 24;

/// The pictures of a screen on which the player changes a ship.
#[derive(Debug)]
pub struct Sheets {
    /// What is behind everything else.
    pub frame: Backdrop,
    /// What is around the list.
    pub menu: Backdrop,
    /// The list, and some of the upper screen.
    pub list: Backdrop,
    signs: SpriteSheet,
    /// Where the colours of the frame, the menu, and the list go.
    banks: [u8; 3],
}

impl Sheets {
    /// Loads the pictures, whose names start with the same letters.
    pub fn load(data: &GameData, name: &str, banks: [u8; 3]) -> Result<Self, ViewError> {
        let signs = format!("/data/Cg/obd/{name}OBJ.obd");

        Ok(Self {
            frame: load(data, &format!("{name}BG1"))?,
            menu: load(data, &format!("{name}BG2"))?,
            list: load(data, &format!("{name}BG3"))?,
            signs: SpriteSheet::parse(data.file(&signs)?).ok_or(ViewError::Format(signs))?,
            banks,
        })
    }

    /// Returns the list and the frame of the upper screen without anything on them.
    pub fn upper(&self) -> [Plane; 2] {
        let [frame, _, list] = self.banks;
        [
            self.list.plane(LIST_PRIORITY, list),
            self.frame.plane(FRAME_PRIORITY, frame),
        ]
    }

    /// Returns the list, the menu, and the frame of the lower screen without anything on them.
    pub fn lower(&self, drawer: &Drawer) -> [Plane; 3] {
        const RIGHT: usize = 0xf0;
        const ROWS: std::ops::Range<usize> = 0x20..0x80;

        let window = [drawer.left as usize..RIGHT, ROWS];
        let glow = Some(blend(drawer.fade));
        let [frame_bank, menu_bank, list_bank] = self.banks;

        let mut frame = self.frame.plane(FRAME_PRIORITY, frame_bank);
        frame.scroll[1] = LOWER_TOP;

        let mut menu = self.menu.plane(MENU_PRIORITY, menu_bank);
        menu.glow = glow;
        menu.window = Some(Window::Outside(window.clone()));

        let scroll = drawer.scroller.position % ROW_HEIGHT;
        let mut list = self.list.plane(LIST_PRIORITY, list_bank);
        list.glow = glow;
        list.scroll[1] = LOWER_TOP + scroll;
        list.window = Some(Window::Within(window));
        list.list = Some(List {
            passed: drawer.scroller.position - scroll,
            start: LOWER_TOP,
        });

        [list, menu, frame]
    }

    /// Puts planes and what is in front of them together, both from front to back.
    pub fn picture(
        &self,
        planes: impl IntoIterator<Item = Plane>,
        signs: impl IntoIterator<Item = Sign>,
    ) -> Picture {
        let planes = planes.into_iter().map(|plane| (plane, Fade::default()));
        let mut picture = Picture {
            planes: planes.collect(),
            object_tiles: self.signs.tiles.clone(),
            objects: signs
                .into_iter()
                .flat_map(|(animation, age, at)| self.signs.objects(animation, age, at))
                .collect(),
            ..Picture::default()
        };
        picture.object_palette.load(0, &self.signs.palette);

        let palettes = [&self.frame, &self.menu, &self.list].map(|sheet| &sheet.palette);
        for (bank, palette) in self.banks.into_iter().zip(palettes) {
            picture.plane_palette.load(bank, palette);
        }
        picture
    }
}

/// Returns the knob of a list, if it is there.
pub fn handle(drawer: &Drawer) -> Option<Sign> {
    (drawer.stage != DrawerStage::Closed).then(|| knob(&drawer.scroller))
}
