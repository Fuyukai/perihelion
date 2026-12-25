use std::ops::Range;

use perihelion_game::{Face, Game, GameData, RankedFleet, Ranking};
use perihelion_graphics::{Backdrop, Command, Fade, Picture, Plane, Window};

use crate::{
    Shot, ViewError,
    panel::{Digits, look, number, paint},
    sky::UPPER,
    stage::load,
    station::Station,
};

const PANEL_PRIORITY: u8 = 2;
const PANEL_BANK: u8 = 0;
const LIST_PRIORITY: u8 = 1;
const LIST_BANK: u8 = 3;
const LOWER_ROW: i32 = 32;

/// Draws the ranking of fleets.
#[derive(Debug)]
pub struct RankingView {
    panel: Backdrop,
    list: Backdrop,
    station: Station,
}

impl RankingView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            panel: load(data, "B000BG1")?,
            list: load(data, "B000BG2")?,
            station: Station::default(),
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        ranking: &Ranking,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, game, ranking, layer)?;
        let scene = self.station.record(&game.world, commands, layer);

        let mut picture = Picture::default();
        let mut panel = self.panel.plane(PANEL_PRIORITY, PANEL_BANK);
        if layer != UPPER {
            panel.scroll[1] = LOWER_ROW * 8;
            self.show_buttons(&mut panel, ranking);
            picture.planes.push((self.list(ranking), Fade::default()));
        }
        picture.planes.push((panel, Fade::default()));
        picture.plane_palette.load(PANEL_BANK, &self.panel.palette);
        picture.plane_palette.load(LIST_BANK, &self.list.palette);
        Ok(Shot::new(scene, picture))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        ranking: &Ranking,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let world = &game.world;

        self.station
            .commands(data, world, world.site.orbit.station, ranking.passes, layer)
    }

    fn show_buttons(&self, plane: &mut Plane, ranking: &Ranking) {
        const TOP: i32 = 0;
        const PLAYER: i32 = 2;
        const CLOSE: i32 = 4;
        const UP: i32 = 6;
        const DOWN: i32 = 8;
        /// How many animations after that of the button the one for when it is off comes.
        const OFF: [i32; 2] = [10, 11];

        let buttons = &ranking.buttons;
        for (ready, off, button) in [
            (TOP, None, buttons.top),
            (PLAYER, None, buttons.player),
            (CLOSE, None, buttons.close),
            (UP, Some(OFF[0]), buttons.up),
            (DOWN, Some(OFF[1]), buttons.down),
        ] {
            let animation = match off {
                Some(off) if button.face == Face::Off => off,
                _ => look(ready, button),
            };
            paint(&self.panel, plane, animation, button.age, [0, LOWER_ROW]);
        }
    }

    /// Returns the plane with the fleets that are in view.
    fn list(&self, ranking: &Ranking) -> Plane {
        const AREA: [Range<usize>; 2] = [0x11..0xee, 0x28..0x99];
        const FIRST_ROW: i32 = 5;
        const ROW_HEIGHT: i32 = 2;
        const VISIBLE: Range<i32> = 25..152;
        /// The line above a fleet that is not among the best, and where it starts.
        const LINE: i32 = 110;
        const LINE_COLUMN: i32 = 3;

        let mut plane = self.list.plane(LIST_PRIORITY, LIST_BANK);
        plane.scroll[1] = ranking.position % (ROW_HEIGHT * 8);
        plane.window = Some(Window::Within(AREA));

        let heights = (FIRST_ROW..).step_by(2).map(|y| y * 8 - ranking.position);
        let in_view = ranking
            .fleets
            .iter()
            .enumerate()
            .zip(heights)
            .filter(|(_, height)| VISIBLE.contains(height))
            .map(|(fleet, _)| fleet);

        for ((index, fleet), y) in in_view.zip((FIRST_ROW..).step_by(2)) {
            let is_player = index == ranking.player;
            let colour = match i32::try_from(index) {
                _ if is_player => Colour::PLAYER,
                Ok(index) if fleet.rank < 3 => Colour(index + 1),
                _ => Colour::USUAL,
            };
            match ranking.distant_rank.filter(|_| is_player) {
                Some(rank) => {
                    paint(&self.list, &mut plane, LINE, 0, [LINE_COLUMN, y]);
                    let fleet = RankedFleet { rank, ..*fleet };
                    self.write(&mut plane, &fleet, colour, y + 1);
                }
                None => self.write(&mut plane, fleet, colour, y),
            }
        }

        plane
    }

    /// Writes the line of a fleet.
    fn write(&self, plane: &mut Plane, fleet: &RankedFleet, Colour(colour): Colour, y: i32) {
        const RANK_COLUMN: i32 = 3;
        const NAME_COLUMN: i32 = 7;
        const FAME_COLUMN: i32 = 24;
        const DIGIT_COUNT: i32 = 11;
        const RANKS: i32 = 0;
        const FAMES: i32 = 55;
        const NAMES: i32 = 115;
        const NAME_COUNT: i32 = 122;

        let mut show = |animation: i32, at: [i32; 2]| paint(&self.list, plane, animation, 0, at);
        let digits = |blank: i32| Digits::from(blank + colour * DIGIT_COUNT + 1);
        // The player's name has only one colour.
        let name = match Colour(colour) {
            Colour::PLAYER => NAMES,
            _ => NAMES + colour * NAME_COUNT + fleet.row,
        };

        show(name, [NAME_COLUMN, y]);
        number(&mut show, fleet.rank, 4, digits(RANKS), [RANK_COLUMN, y]);
        number(&mut show, fleet.fame, 5, digits(FAMES), [FAME_COLUMN, y]);
    }
}

/// The colour of a line, as the original counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Colour(i32);

impl Colour {
    const USUAL: Self = Self(0);
    const PLAYER: Self = Self(4);
}
