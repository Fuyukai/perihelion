use std::ops::Range;

use perihelion_game::{Game, GameData, Headline, Outcome, Results};
use perihelion_graphics::{
    Backdrop, Camera, Command, Fade, Frame, ObjectWindow, Picture, Plane, SpaceFrame,
};

use crate::{
    ViewError,
    encounter::{EFFECTS, look},
    flyby::{Flyby, camera, ship_name},
    glints::GlintView,
    panel::{number, paint, play},
    props::{aim, near_dust, stand},
    sky::UPPER,
    stage::load,
};

/// The model of what is left of a fleet, which loads before everything else.
const WRECKAGE: &str = "A020";
/// The place among the props of the model whose first shape is a speck of dust.
const DUST: usize = 1;
/// The time in their motion that ships stay at.
const POSE_TIME: u32 = 1000;
/// Places next to the flagship.
const FORMATION: [i32; 5] = [0, -20_000, 20_000, -40_000, 40_000];

const PANEL_PRIORITY: u8 = 2;
const PANEL_BANK: u8 = 0;
/// How bright the panels and what is behind them are.
const PANEL_GLOW: [i32; 2] = [5, 16];
const LIST_PRIORITY: u8 = 0;
const LIST_BANK: u8 = 1;
const TOTALS_PRIORITY: u8 = 0;
const TOTALS_BANK: u8 = 6;
/// Where glints would be in the way of the panels on each screen.
const LIST_WINDOW: [Range<usize>; 2] = [32..248, 32..168];
const TOTALS_WINDOW: [Range<usize>; 2] = [0..255, 40..168];

/// The models on the screen.
#[derive(Debug)]
struct Cast {
    ships: Vec<String>,
    flyby: Flyby,
}

/// Draws the screen after a battle.
#[derive(Debug)]
pub struct ResultsView {
    panels: Backdrop,
    list: Backdrop,
    totals: Backdrop,
    glints: GlintView,
    cast: Option<Box<Cast>>,
}

impl ResultsView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            panels: load(data, "Q000BG1")?,
            list: load(data, "Q000BG2")?,
            totals: load(data, "Q000BG3")?,
            glints: GlintView::new(data)?,
            cast: None,
        })
    }

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        results: &Results,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let commands = self.commands(data, game, results, layer)?;
        if let Some(cast) = &mut self.cast {
            cast.flyby
                .prepare(&commands, results.passes, game.world.clock, layer);
        }

        let (writing, window) = if layer == UPPER {
            (self.totals(results), TOTALS_WINDOW)
        } else {
            (self.list(results), LIST_WINDOW)
        };
        let shows_rewards = results.headline == Headline::Rewards;
        let mut picture = Picture {
            planes: vec![
                (self.panels(results, layer), Fade::default()),
                (writing, Fade::default()),
            ],
            object_window: shows_rewards.then_some(ObjectWindow::Outside(window)),
            ..self.glints.picture(&results.glints, layer)
        };
        for (bank, backdrop) in [
            (PANEL_BANK, &self.panels),
            (LIST_BANK, &self.list),
            (TOTALS_BANK, &self.totals),
        ] {
            picture.plane_palette.load(bank, &backdrop.palette);
        }

        Ok(picture)
    }

    /// Keeps a screen, on which later ones depend.
    pub fn watch(&mut self, frame: &Frame, layer: usize) {
        self.glints.watch(frame, layer);
    }

    /// Draws a screen as it was prepared last.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        self.cast
            .as_ref()
            .map(|cast| cast.flyby.draw(layer))
            .unwrap_or_default()
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        results: &Results,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let area = game.world.area;
        let is_lost = results.outcome == Outcome::Defeat;
        let ending = if is_lost { "BR" } else { "" };
        let ships: Vec<_> = results
            .fleet
            .iter()
            .flatten()
            .map(|ship| ship_name(*ship) + ending)
            .collect();
        let cast = match self.cast.take() {
            Some(cast) if cast.flyby.sky.area == area && cast.ships == ships => cast,
            _ => Box::new(Cast {
                flyby: Flyby::load(data, area, [&[WRECKAGE], &EFFECTS], &ships)?,
                ships,
            }),
        };
        let cast = self.cast.insert(cast);

        // Nothing shows during the first pass, so it does not matter where the camera was.
        let last_camera = results
            .last_view
            .map_or_else(|| Camera::around([0; 3], [0; 2], 0), camera);
        let view = results.flight.view;
        let camera = camera(view);
        // The original counts a picture of the upper screen after it has drawn it.
        let clock = game.world.clock.wrapping_sub(u32::from(layer == UPPER));

        // What is far away is drawn before the camera moves.
        let mut commands = Vec::new();
        cast.flyby
            .draw_far(&last_camera, results.passes, clock, layer, &mut commands);
        commands.extend(aim(&camera));

        let place = results.flight.place();
        let places = FORMATION
            .iter()
            .zip(results.fleet)
            .filter(|(_, ship)| ship.is_some())
            .map(|(x, _)| [*x, 0, place]);
        cast.flyby
            .draw_ships(&camera, places, POSE_TIME, &mut commands);

        let props = &cast.flyby.sky.props;
        if let Some(wreckage) = props.first().filter(|_| is_lost) {
            let poses = stand(wreckage, None, [0, 0, place], 0);
            wreckage
                .model
                .draw(&poses, &camera, wreckage.skin, None, &mut commands);
        }
        if let Some(prop) = props.get(DUST) {
            let specks = near_dust(&game.world.dust, view.target);
            prop.model.strew(specks, &camera, prop.skin, &mut commands);
        }
        commands.push(Command::Swap);

        Ok(commands)
    }

    /// Draws the panels behind the writing.
    fn panels(&self, results: &Results, layer: usize) -> Plane {
        const LOWER_ROW: i32 = 32;
        const UPPER_PANELS: Range<i32> = 0..4;
        const LOWER_PANELS: Range<i32> = 4..7;

        let mut plane = self.panels.plane(PANEL_PRIORITY, PANEL_BANK);
        plane.glow = Some(PANEL_GLOW);
        if layer != UPPER {
            plane.scroll[1] = LOWER_ROW * 8;
        }

        let (painting, panels, row) = if layer == UPPER {
            (results.shown, UPPER_PANELS, 0)
        } else {
            (results.painted, LOWER_PANELS, LOWER_ROW)
        };
        if painting.headline == Some(Headline::Rewards) {
            for panel in panels {
                paint(&self.panels, &mut plane, panel, 0, [0, row]);
            }
        }

        plane
    }

    /// Writes how the battle ended, and what the player gains from it.
    fn totals(&self, results: &Results) -> Plane {
        const FIRST_OUTCOME: usize = 0x64;
        const TITLE: usize = 0x62;
        const GAME_OVER: usize = 0x68;
        const LABELS: Range<i32> = 0x30..0x34;
        const FIRST_SHIP: i32 = 0x88;
        const SHIP_PLACE: [i32; 2] = [1, 6];
        const SHIP_HEIGHT: usize = 2;
        const TOTALS_ROW: i32 = 17;
        /// Left edge, width, and first digit while counting and after that, for each total.
        const TOTALS: [(i32, usize, [i32; 2]); 3] = [
            (9, 6, [0x43, 0x4d]),
            (18, 5, [0x01, 0x15]),
            (25, 6, [0x0b, 0x1f]),
        ];

        let mut plane = self.totals.plane(TOTALS_PRIORITY, TOTALS_BANK);
        let outcome = FIRST_OUTCOME + results.outcome as usize;
        play(&self.totals, &mut plane, outcome, results.outcome_age);
        if results.headline == Headline::Outcome {
            return plane;
        }

        play(&self.totals, &mut plane, TITLE, 0);
        let Some(age) = results.age.checked_sub(1) else {
            return plane;
        };
        if results.headline == Headline::GameOver {
            play(&self.totals, &mut plane, GAME_OVER, age);
            return plane;
        }

        let mut show = |animation, at| paint(&self.totals, &mut plane, animation, 0, at);
        for label in LABELS {
            show(label, [0, 0]);
        }

        let [x, top] = SHIP_PLACE;
        for (y, ship) in (top..).step_by(SHIP_HEIGHT).zip(results.enemies) {
            if let Some(ship) = ship {
                show(FIRST_SHIP + ship, [x, y]);
            }
        }

        let is_complete = results.tallies.iter().all(|tally| tally.is_complete());
        for (tally, (x, width, zeros)) in results.tallies.iter().zip(TOTALS) {
            write_number(
                &mut show,
                tally.shown,
                width,
                zeros[usize::from(is_complete)],
                [x, TOTALS_ROW],
            );
        }

        plane
    }

    /// Lists who has reached a higher level, with the buttons.
    fn list(&self, results: &Results) -> Plane {
        const ACCEPT: [i32; 3] = [0x0b, 0x0c, 0x0b];
        const PREVIOUS: [i32; 3] = [0x0d, 0x0e, 0x0f];
        const NEXT: [i32; 3] = [0x10, 0x11, 0x12];
        const LABELS: Range<i32> = 0x1b..0x1f;
        /// Covers the first row if there is nobody at all.
        const NOBODY: i32 = 0x1a;
        /// The first of the names covers a row without anybody.
        const FIRST_NAME: i32 = 0x1f;
        const LEVEL: i32 = 0x19;
        const ZERO: i32 = 1;
        const LEVEL_DIGITS: usize = 2;
        const TOP: i32 = 5;
        const HEIGHT: usize = 2;
        const NAME_LEFT: i32 = 4;
        const LEVEL_LEFT: i32 = 20;
        const NUMBER_LEFT: i32 = 25;

        let mut plane = self.list.plane(LIST_PRIORITY, LIST_BANK);
        let painting = results.shown;
        let Some(headline) = painting.headline else {
            return plane;
        };

        let mut buttons = vec![(ACCEPT, painting.accept)];
        let mut show = |animation, at| paint(&self.list, &mut plane, animation, 0, at);
        if headline == Headline::Rewards {
            buttons.extend([(PREVIOUS, painting.previous), (NEXT, painting.next)]);
            for label in LABELS {
                show(label, [0, 0]);
            }

            let listed = results.listed();
            for (row, y) in (TOP..).step_by(HEIGHT).take(Results::PAGE_SIZE).enumerate() {
                let Some(promotion) = listed.get(row) else {
                    show(if row == 0 { NOBODY } else { FIRST_NAME }, [NAME_LEFT, y]);
                    continue;
                };

                show(FIRST_NAME + promotion.character, [NAME_LEFT, y]);
                show(LEVEL, [LEVEL_LEFT, y]);
                let at = [NUMBER_LEFT, y];
                write_number(&mut show, promotion.level, LEVEL_DIGITS, ZERO, at);
            }
        }

        for (looks, button) in buttons {
            let looks = look(looks, button);
            paint(&self.list, &mut plane, looks, button.age, [0, 0]);
        }

        plane
    }
}

/// Writes a number at the right edge of a place, without anything before it.
fn write_number(
    show: &mut impl FnMut(i32, [i32; 2]),
    value: i32,
    width: usize,
    zero: i32,
    [x, y]: [i32; 2],
) {
    let digits = value.unsigned_abs().checked_ilog10().unwrap_or(0) as usize + 1;
    let blanks = width.saturating_sub(digits) as i32;

    number(show, value, digits, zero, [x + blanks, y]);
}
