use perihelion_script::{ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{
    Button, Face, Flight, GameData, Glints, Input, Outcome, Viewpoint, World,
    button::hit,
    game::BATTLE_RESULT,
    sounds::{Reply, Sounds},
};

/// Rows of the table of parties with the player's ships, and with those of the enemy.
const OWN_ROWS: [i32; 5] = [0, 1, 2, 3, 4];
const ENEMY_ROWS: [i32; 5] = [5, 6, 7, 8, 9];

/// What the screen after a battle shows in front of the fleet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Headline {
    /// How the battle ended.
    Outcome,
    /// What the player gains.
    Rewards,
    /// The game is over.
    GameOver,
}

/// A total that is counted up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    /// What it comes to.
    pub total: i32,
    /// What shows now.
    pub shown: i32,
}

impl Tally {
    const fn new(total: i32) -> Self {
        Self { total, shown: 0 }
    }

    /// Tells whether everything has been counted.
    pub const fn is_complete(self) -> bool {
        self.shown == self.total
    }

    fn count(&mut self) {
        const STEPS_BITS: i32 = 6;
        const MOST: i32 = 0xffff;

        let step = (self.total >> STEPS_BITS).clamp(1, MOST);
        self.shown = (self.shown + step).clamp(0, self.total.max(0));
    }
}

/// Somebody in the crew who has reached a higher level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Promotion {
    /// Row in the table of characters.
    pub character: i32,
    /// The new level, as the player sees it.
    pub level: i32,
}

/// What a pass paints on the screens besides the totals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Painting {
    /// What it paints in front of the fleet, once that has been there for a pass.
    pub headline: Option<Headline>,
    /// The page of promotions.
    pub page: usize,
    /// The button that leaves the screen.
    pub accept: Button,
    /// The button for the page before.
    pub previous: Button,
    /// The button for the page after.
    pub next: Button,
}

/// The screen after a battle (RESULT), with what the player has gained.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Results {
    /// How the battle ended.
    pub outcome: Outcome,
    /// The player's ships, as rows of the table of ships, by their place in the fleet.
    pub fleet: [Option<i32>; 5],
    /// The enemy's ships in the same way.
    pub enemies: [Option<i32>; 5],
    /// How the fleet flies.
    pub flight: Flight,
    /// Where the camera was in the pass before, if there was one.
    pub last_view: Option<Viewpoint>,
    /// What shows in front of the fleet.
    pub headline: Headline,
    /// Passes since that started to show.
    pub age: u32,
    /// Passes for which the outcome has shown.
    pub outcome_age: u32,
    /// Fame, experience, and money.
    pub tallies: [Tally; 3],
    /// Everybody who has reached a higher level.
    pub promotions: Vec<Promotion>,
    /// The page of these that the player has turned to.
    pub page: usize,
    /// What this pass has painted.
    pub painted: Painting,
    /// What the pass before had painted, which is what the list and the upper panels still show.
    pub shown: Painting,
    /// Glints on what is bright.
    pub glints: Glints,
    /// Passes so far.
    pub passes: u32,
}

impl Results {
    /// How many promotions fit on a page.
    pub const PAGE_SIZE: usize = 6;

    /// Opens the screen, after a script has given the player the rewards.
    pub(crate) fn open(data: &GameData, world: &mut World, script: &ScriptState) -> Self {
        const FAME: usize = 1538;
        const EXPERIENCE: usize = 1539;
        const MONEY: usize = 1537;
        const MONEY_UNIT: i32 = 10;
        const SITUATION: usize = 12;
        const SHIP: usize = 733;

        let value = |number: usize| i32::from(script.variables[number].value);
        let ship = |row: i32| world.cell(data, Table::Party, row, SHIP);
        let present = |row: i32| {
            let is_present = world.cell(data, Table::Party, row, SITUATION) != 0;
            is_present.then(|| ship(row))
        };
        let fleet = OWN_ROWS.map(present);
        let enemies = ENEMY_ROWS.map(present);
        let flagship = ship(OWN_ROWS[0]);
        world.scatter_dust();

        let button = Button {
            face: Face::Ready,
            age: u32::MAX,
        };
        let painting = Painting {
            headline: None,
            page: 0,
            accept: button,
            previous: button,
            next: button,
        };
        Self {
            outcome: Outcome::from_result(value(BATTLE_RESULT)),
            fleet,
            enemies,
            flight: Flight::start(data, world, Some(flagship)),
            last_view: None,
            headline: Headline::Outcome,
            age: 0,
            outcome_age: 0,
            tallies: [value(FAME), value(EXPERIENCE), value(MONEY) * MONEY_UNIT].map(Tally::new),
            promotions: promotions(data, world),
            page: 0,
            painted: painting,
            shown: painting,
            glints: Glints::default(),
            passes: 0,
        }
    }

    /// Returns the promotions on the page that shows.
    pub fn listed(&self) -> &[Promotion] {
        self.promotions
            .chunks(Self::PAGE_SIZE)
            .nth(self.shown.page)
            .unwrap_or_default()
    }

    /// Tells whether nothing but the fleet moves until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        match self.headline {
            Headline::Outcome => false,
            Headline::Rewards => self.tallies.iter().all(|tally| tally.is_complete()),
            Headline::GameOver => true,
        }
    }

    /// Goes through one pass of the main loop, and returns whether the player leaves.
    ///
    /// Buttons only work while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        world: &mut World,
        input: Input,
        is_open: bool,
    ) -> bool {
        self.last_view = (self.passes > 0).then_some(self.flight.view);
        self.shown = self.painted;
        self.passes += 1;
        self.flight.step(&mut world.dice);

        let button = input
            .tap
            .filter(|_| is_open)
            .map_or(0, |tap| hit(data, "Q000", 0, tap));
        let accepts = self.go_on(input, button, &mut world.sounds);
        self.glints.search(&mut world.dice);

        accepts
    }

    /// Moves on what shows in front of the fleet, and returns whether the player leaves.
    fn go_on(&mut self, input: Input, button: u8, sounds: &mut Sounds) -> bool {
        const ACCEPT: u8 = 1;
        /// The step at which the words about the outcome stand still.
        const OUTCOME_LENGTH: u32 = 154;

        if self.passes > 1 {
            self.age += 1;
        }

        if self.headline == Headline::Outcome {
            if self.age < OUTCOME_LENGTH && (self.passes == 1 || input.touch.is_none()) {
                self.outcome_age = self.age;
                return false;
            }

            self.age = 0;
            self.headline = match self.outcome {
                Outcome::Defeat => Headline::GameOver,
                Outcome::Victory | Outcome::Draw => Headline::Rewards,
            };
            return false;
        }

        self.painted.headline = Some(self.headline);
        if self.headline == Headline::Rewards {
            if self.tallies.iter().any(|tally| !tally.is_complete()) {
                self.tallies.iter_mut().for_each(Tally::count);
            }
            self.turn_page(button, sounds);
        }

        let accepts = button == ACCEPT;
        press(&mut self.painted.accept, accepts, true, sounds);
        accepts
    }

    fn turn_page(&mut self, button: u8, sounds: &mut Sounds) {
        const PREVIOUS: u8 = 2;
        const NEXT: u8 = 3;

        self.painted.page = self.page;
        let has_previous = self.page > 0;
        if press(
            &mut self.painted.previous,
            button == PREVIOUS,
            has_previous,
            sounds,
        ) {
            self.page -= 1;
        }

        let has_next = (self.page + 1) * Self::PAGE_SIZE < self.promotions.len();
        if press(&mut self.painted.next, button == NEXT, has_next, sounds) {
            self.page += 1;
        }
    }
}

/// Shows a button, and returns whether it was pressed, which only works if it `is_ready`.
fn press(button: &mut Button, is_touched: bool, is_ready: bool, sounds: &mut Sounds) -> bool {
    const STEADY: u32 = 2;

    let face = match (is_ready, is_touched) {
        (true, true) => Face::Pressed,
        (true, false) => Face::Ready,
        (false, _) => Face::Off,
    };
    button.show(face, STEADY);
    if face == Face::Pressed {
        sounds.reply(Reply::Press);
    }

    face == Face::Pressed
}

/// Finds everybody who has reached a higher level.
fn promotions(data: &GameData, world: &World) -> Vec<Promotion> {
    const HAS_RISEN: usize = 431;
    const LEVEL: usize = 339;

    let rows = i32::try_from(world.table(Table::Character).rows()).unwrap_or(i32::MAX);
    let cell = |row: i32, column: usize| world.cell(data, Table::Character, row, column);

    (0..rows)
        .filter(|row| cell(*row, HAS_RISEN) != 0)
        .map(|character| Promotion {
            character,
            level: cell(character, LEVEL) + 1,
        })
        .collect()
}
