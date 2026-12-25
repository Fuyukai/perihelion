use perihelion_game::{Emblem, GameData, Logo};
use perihelion_graphics::{Backdrop, Fade, Picture};

use crate::{Shot, ViewError, sky::UPPER, stage::load};

const WHITE: u16 = 0x7fff;

/// Draws the logos that are not films.
#[derive(Debug)]
pub struct LogoView {
    backdrops: [Backdrop; 4],
}

impl LogoView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            backdrops: [
                load(data, "SEGA_logo")?,
                load(data, "logo")?,
                load(data, "CRI_logo")?,
                load(data, "Nintendo_logo")?,
            ],
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(&self, logo: &Logo, layer: usize) -> Shot {
        const PRIORITY: u8 = 0;
        const BANK: u8 = 0;

        let mut picture = Picture::default();
        if layer == UPPER {
            let backdrop = match logo.emblem {
                Emblem::Sega => &self.backdrops[0],
                Emblem::Mobiclip => &self.backdrops[1],
                Emblem::Criware => &self.backdrops[2],
                Emblem::Nintendo => &self.backdrops[3],
            };
            let plane = backdrop.plane(PRIORITY, BANK);
            picture.planes.push((plane, Fade::default()));
            picture.plane_palette.load(BANK, &backdrop.palette);
        }
        picture.plane_palette.load(BANK, &[WHITE]);

        Shot::new(None, picture)
    }
}
