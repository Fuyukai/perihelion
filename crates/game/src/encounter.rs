use perihelion_script::{ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{
    Button, Choice, Cutscene, Dice, Face, Flight, GameData, Glints, Input, Shot, Viewpoint, World,
    button::hit,
};

/// The rows of the enemy's ships in the table of parties.
const ENEMY_ROWS: [i32; 5] = [5, 6, 7, 8, 9];

/// Where the camera is before it moves for the first time.
const FIRST_VIEW: Viewpoint = Viewpoint {
    target: [-8370, 43_200, -17_912],
    angles: [0x1e78, 0x9430],
    distance: 0x1000,
};

/// A ship of the enemy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Enemy {
    /// Its row in the table of ships.
    pub ship: i32,
    /// Where it is.
    pub position: [i32; 3],
}

/// How the enemy's fleet is shown, which the player can choose in the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Display {
    /// The fleet waits, and the camera follows a path made for its flagship.
    Path(Box<Cutscene>),
    /// The fleet flies past.
    Flight {
        /** How the flagship flies. */
        flight: Flight,
        /** How much each ship moves within the fleet with every pass. */
        drift: [i32; 5],
        /** How far each ship has moved within the fleet. */
        offsets: [i32; 5],
    },
}

/// The screen before a battle (ENCOUNTER), which shows the enemy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Encounter {
    /// The enemy's ships, by their place in the fleet.
    pub enemies: [Option<Enemy>; 5],
    /// Number of the enemy's commander.
    pub commander: i32,
    /// Whether the player can avoid the battle.
    pub can_escape: bool,
    /// Whether the player is told that the enemy cannot be boarded.
    pub forbids_boarding: bool,
    /// The button for avoiding the battle.
    pub escape: Button,
    /// The button for the battle.
    pub battle: Button,
    /// How the fleet is shown.
    pub display: Display,
    /// Where the camera is.
    pub view: Viewpoint,
    /// The same for what is far away.
    pub far_view: Viewpoint,
    /// Glints on what is bright.
    pub glints: Glints,
    /// Passes so far.
    pub passes: u32,
}

impl Encounter {
    /// Opens the screen, after a script has prepared the enemy's fleet.
    pub(crate) fn open(data: &GameData, world: &mut World, script: &ScriptState) -> Self {
        const SITUATION: usize = 12;
        const IS_PRESENT: i32 = 1;
        const SHIP: usize = 733;
        const CANNOT_BOARD: usize = 1490;
        const COMMANDER: usize = 1549;
        const KNOWS_BOARDING: usize = 829;
        const DISPLAY: usize = 2060;

        let flagship = ENEMY_ROWS[0];
        let enemies = ENEMY_ROWS.map(|row| {
            let is_present = world.cell(data, Table::Party, row, SITUATION) == IS_PRESENT;
            is_present.then(|| Enemy {
                ship: world.cell(data, Table::Party, row, SHIP),
                position: [0; 3],
            })
        });

        let ship = world.cell(data, Table::Party, flagship, SHIP);
        // The original prepares dust and a flight in any case, although it does not show the dust.
        world.scatter_dust();
        let flight = Flight::start(data, world, Some(ship));
        let drift = scatter(&mut world.dice, Shot::First);
        let display = if script.variables[DISPLAY].value == 0 {
            Display::Path(Box::new(Cutscene::preview(data, ship)))
        } else {
            Display::Flight {
                flight,
                drift,
                offsets: [0; 5],
            }
        };

        let button = Button {
            face: Face::Ready,
            age: u32::MAX,
        };
        Self {
            enemies,
            commander: world.cell(data, Table::Party, flagship, COMMANDER),
            can_escape: can_escape(data, world),
            forbids_boarding: world.cell(data, Table::Party, flagship, CANNOT_BOARD) == 1
                && script.variables[KNOWS_BOARDING].value != 0,
            escape: button,
            battle: button,
            display,
            view: FIRST_VIEW,
            far_view: FIRST_VIEW,
            glints: Glints::default(),
            passes: 0,
        }
    }

    /// Goes through one pass of the main loop, and returns how the player leaves.
    ///
    /// Buttons only work while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        input: Input,
        is_open: bool,
        lower: bool,
        dice: &mut Dice,
    ) -> Option<Choice> {
        self.passes += 1;
        let choice = self.listen(data, input, is_open);

        if !lower || matches!(self.display, Display::Flight { .. }) {
            self.look(dice);
        }
        self.glints.search(dice);

        choice
    }

    fn listen(&mut self, data: &GameData, input: Input, is_open: bool) -> Option<Choice> {
        const ESCAPE: u8 = 1;
        const BATTLE: u8 = 2;
        const STEADY: u32 = 2;

        let tap = input.tap.filter(|_| is_open);
        let choice = match tap.map_or(0, |tap| hit(data, "F000", 0, tap)) {
            ESCAPE if self.can_escape => Some(Choice::Escape),
            BATTLE => Some(Choice::Battle),
            _ => None,
        };

        let ready = if self.can_escape {
            Face::Ready
        } else {
            Face::Off
        };
        for (button, own, usual) in [
            (&mut self.escape, Choice::Escape, ready),
            (&mut self.battle, Choice::Battle, Face::Ready),
        ] {
            let face = if choice == Some(own) {
                Face::Pressed
            } else {
                usual
            };
            button.show(face, STEADY);
        }

        choice
    }

    /// Moves the camera, and the fleet if it flies.
    fn look(&mut self, dice: &mut Dice) {
        /// Places next to the flagship, for a fleet that waits and for one that flies.
        const WAITING: [i32; 5] = [0, 28_000, -28_000, 56_000, -56_000];
        const FLYING: [i32; 5] = [0, -20_000, 20_000, -40_000, 40_000];

        let places = match &mut self.display {
            Display::Path(path) => {
                if let Some(pose) = path.film() {
                    self.view = Viewpoint {
                        target: pose.position,
                        angles: pose.angles,
                        ..self.view
                    };
                }
                self.far_view = self.view;

                WAITING.map(|x| [x, 0, 0])
            }
            Display::Flight {
                flight,
                drift,
                offsets,
            } => {
                if let Some(shot) = flight.step(dice) {
                    *drift = scatter(dice, shot);
                    if shot == Shot::First {
                        *offsets = [0; 5];
                    }
                }
                for ((offset, drift), enemy) in offsets.iter_mut().zip(drift).zip(&self.enemies) {
                    *offset += if enemy.is_some() { *drift } else { 0 };
                }

                // What is far away is drawn before the camera moves.
                self.far_view = self.view;
                self.view = flight.view;

                let place = flight.place();
                [0, 1, 2, 3, 4].map(|at| [FLYING[at], 0, place + offsets[at]])
            }
        };

        for (enemy, place) in self.enemies.iter_mut().zip(places) {
            if let Some(enemy) = enemy {
                enemy.position = place;
            }
        }
    }
}

/// Tells whether the player can avoid the battle that is ahead.
pub(crate) fn can_escape(data: &GameData, world: &World) -> bool {
    const CANNOT_LEAVE: usize = 1491;

    world.cell(data, Table::Party, ENEMY_ROWS[0], CANNOT_LEAVE) == 0
}

/// Chooses how the ships behind the flagship move within the fleet during a shot.
fn scatter(dice: &mut Dice, shot: Shot) -> [i32; 5] {
    let (spread, least) = match shot {
        Shot::First => (100, -20),
        Shot::Second => (150, -75),
        Shot::Third => (150, -100),
    };

    let mut drift = [0; 5];
    for part in &mut drift[1..] {
        *part = dice.below(spread).cast_signed() + least;
    }
    drift
}
