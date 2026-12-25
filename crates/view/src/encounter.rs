use perihelion_game::{Button, Display, Encounter, Face, Game, GameData};
use perihelion_graphics::{Backdrop, Command, Fade, Frame, Picture, SpaceFrame};

use crate::{
    ViewError,
    flyby::{Flyby, camera, ship_name},
    glints::GlintView,
    panel::{paint, play},
    props::aim,
    sky::UPPER,
    stage::load,
};

/// Models of effects, which are loaded although this scene shows none.
pub const EFFECTS: [&str; 5] = ["E000", "E001", "E002", "E003", "E004"];

const PANEL_PRIORITY: u8 = 2;
const PANEL_BANK: u8 = 0;
const COVER_PRIORITY: u8 = 0;
const COVER_BANK: u8 = 10;

/// The models on the screen.
#[derive(Debug)]
struct Cast {
    ships: Vec<i32>,
    flyby: Flyby,
}

/// Draws the screen before a battle.
#[derive(Debug)]
pub struct EncounterView {
    panel: Backdrop,
    cover: Backdrop,
    glints: GlintView,
    cast: Option<Box<Cast>>,
}

impl EncounterView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            panel: load(data, "F000BG1")?,
            cover: load(data, "F000BG2")?,
            glints: GlintView::new(data)?,
            cast: None,
        })
    }

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        encounter: &Encounter,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let commands = self.commands(data, game, encounter, layer)?;
        if let Some(cast) = &mut self.cast {
            cast.flyby
                .prepare(&commands, encounter.passes, game.world.clock, layer);
        }

        let mut picture = self.glints.picture(&encounter.glints, layer);
        if layer != UPPER {
            self.write(&mut picture, encounter);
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
        encounter: &Encounter,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let area = game.world.area;
        let enemies = || encounter.enemies.iter().flatten();
        let ships = || enemies().map(|enemy| enemy.ship);
        let cast = match self.cast.take() {
            Some(cast) if cast.flyby.sky.area == area && cast.ships.iter().copied().eq(ships()) => {
                cast
            }
            _ => Box::new(Cast {
                ships: ships().collect(),
                flyby: Flyby::load(
                    data,
                    area,
                    [&[], &EFFECTS],
                    &ships().map(ship_name).collect::<Vec<_>>(),
                )?,
            }),
        };
        let flyby = &cast.flyby;

        // The original counts a picture of the upper screen after it has drawn it.
        let clock = game.world.clock.wrapping_sub(u32::from(layer == UPPER));
        let near = camera(encounter.view);
        let far = camera(encounter.far_view);
        let flies = matches!(encounter.display, Display::Flight { .. });

        let mut commands = Vec::new();
        if !flies {
            commands.extend(aim(&near));
        }
        flyby.draw_far(&far, encounter.passes, clock, layer, &mut commands);
        if flies {
            commands.extend(aim(&near));
        }
        flyby.draw_ships(
            &near,
            enemies().map(|enemy| enemy.position),
            0,
            &mut commands,
        );
        commands.push(Command::Swap);

        self.cast = Some(cast);
        Ok(commands)
    }

    /// Writes what is known about the enemy, and the buttons.
    fn write(&self, picture: &mut Picture, encounter: &Encounter) {
        const ESCAPE: [i32; 3] = [0, 1, 2];
        const BATTLE: [i32; 3] = [3, 4, 3];
        const NO_ESCAPE: usize = 6;
        const NO_BOARDING: usize = 7;
        const DECORATIONS: [usize; 2] = [8, 9];
        const FIRST_COMMANDER: i32 = 18;
        const COMMANDER_PLACE: [i32; 2] = [8, 1];
        const FIRST_SHIP: i32 = 268;
        const SHIP_PLACE: [i32; 2] = [4, 5];
        const SHIP_HEIGHT: i32 = 2;

        let mut panel = self.panel.plane(PANEL_PRIORITY, PANEL_BANK);
        let age = encounter.passes.saturating_sub(1);

        for (looks, button) in [(ESCAPE, encounter.escape), (BATTLE, encounter.battle)] {
            paint(
                &self.panel,
                &mut panel,
                look(looks, button),
                button.age,
                [0, 0],
            );
        }
        let labels = [
            (!encounter.can_escape).then_some(NO_ESCAPE),
            encounter.forbids_boarding.then_some(NO_BOARDING),
        ];
        for label in labels.into_iter().flatten().chain(DECORATIONS) {
            play(&self.panel, &mut panel, label, age);
        }

        let commander = FIRST_COMMANDER + encounter.commander;
        paint(&self.panel, &mut panel, commander, age, COMMANDER_PLACE);
        let [x, top] = SHIP_PLACE;
        for (y, enemy) in (top..).step_by(SHIP_HEIGHT as usize).zip(encounter.enemies) {
            if let Some(enemy) = enemy {
                paint(
                    &self.panel,
                    &mut panel,
                    FIRST_SHIP + enemy.ship,
                    age,
                    [x, y],
                );
            }
        }

        let mut cover = self.cover.plane(COVER_PRIORITY, COVER_BANK);
        paint(&self.cover, &mut cover, 0, age, [0, 0]);

        picture.planes = vec![(cover, Fade::default()), (panel, Fade::default())];
        picture.plane_palette.load(PANEL_BANK, &self.panel.palette);
        picture.plane_palette.load(COVER_BANK, &self.cover.palette);
    }
}

/// Returns the animation of a button, out of those for when it is ready, pressed, and off.
pub const fn look([ready, pressed, off]: [i32; 3], button: Button) -> i32 {
    match button.face {
        Face::Ready => ready,
        Face::Pressed => pressed,
        Face::Off => off,
    }
}
