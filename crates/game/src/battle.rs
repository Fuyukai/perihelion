use std::fmt::{self, Display, Formatter};

use perihelion_script::{Effect, Engine, Next, ScriptFault, ScriptState, Table};
use serde::{Deserialize, Serialize};

use crate::{
    Battlefield, Buttons, Curtain, Cutscene, GameData, Glints, Input, World, WorldHost,
    battlefield::{Moment, Phase},
    button::hit,
    game::BATTLE_RESULT,
    sounds::Reply,
};

const SITUATION: usize = 12;
const SHIP: usize = 733;
const SHIP_CLASS: usize = 416;
const FORMATION: usize = 433;
const CREW: [usize; 2] = [15, 21];
const HEALTH: [usize; 2] = [22, 23];
const FIGHTERS: usize = 33;
const WEAPONS: [usize; 5] = [103, 97, 109, 115, 88];
const WEAPONS_IN_RANGE: [usize; 5] = [609, 610, 612, 599, 597];
const WEAPON_TYPE: usize = 408;

const COMMAND_ORDER: usize = 1230;
const COMMAND: usize = 782;
const COMMANDS_READY: [usize; 9] = [1209, 1210, 1211, 1212, 1213, 1214, 1215, 1216, 1217];
/// Whether the player may use the commands after the first three at all.
const COMMANDS_ALLOWED: [usize; 6] = [829, 830, 831, 826, 827, 828];
const MOVEMENT_ORDER: usize = 1233;
const MOVEMENT: usize = 611;
const MOVEMENTS_ALLOWED: [usize; 3] = [295, 235, 234];
const RETREAT: usize = 1360;
const TARGET_ORDER: usize = 1234;
const TARGET: usize = 1218;
const HAS_HIDDEN_ENEMY: usize = 907;
const GAUGE: usize = 1036;
const ENEMY_GAUGE: usize = 1035;
const GAUGE_LIMIT: usize = 1037;

const PLACE: usize = 820;
const REACH: usize = 819;
const ENEMY_PLACE: usize = 832;
const FIGHTER_PLACES: [usize; 2] = [860, 861];
const FIGHTER_STATES: [usize; 2] = [862, 863];
const ADVANTAGES: [usize; 6] = [1355, 1357, 777, 1359, 774, 1353];

const MELEE: usize = 1679;
const MELEE_ORDER: usize = 1236;
const MELEE_CHOICES: [usize; 5] = [1685, 1684, 1686, 1688, 1687];
const MELEE_SKILL: usize = 806;
const IS_BOARDED: usize = 1540;
const CREW_COUNTS: [usize; 2] = [786, 796];
const CREW_COMMANDS: [usize; 2] = [852, 853];
const UPPER_HAND: usize = 1228;
const MELEE_ENDED: usize = 572;
/// Effects that go on until they are stopped.
const LOOP_SOUNDS: [i32; 2] = [25, 26];

const EVENT_FILE: usize = 869;
const EVENT_LABEL: usize = 868;
const EVENT_LENGTH: usize = 671;
const EVENT_KIND: usize = 760;
const EVENT_SKIPPED: usize = 1145;

const MUSIC: usize = 569;
const BATTLE_MUSIC: usize = 573;
const MELEE_MUSIC: usize = 570;

/// The value of a ship that takes part in the battle, and of one that was destroyed.
const FIGHTS: i32 = 1;
const IS_LOST: i32 = 2;
const FLEET_SIZE: i32 = 5;
/// The most requests of the script that count.
const EFFECT_LIMIT: usize = 10;

/// What the player orders between two steps of a battle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Orders {
    /// What the fleet does.
    pub command: Option<Command>,
    /// Where the fleet goes.
    pub movement: Option<Movement>,
    /// The place of the enemy's ship that becomes the target.
    pub target: Option<u8>,
    /// What the crew does in a melee.
    pub melee: Option<MeleeOrder>,
    /// Whether the player skips the view of an event.
    pub skips_event: bool,
}

impl Orders {
    /// Tells whether the player lets the battle go on as it is.
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }
}

impl Display for Orders {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return write!(f, "Fight on");
        }

        let target = self.target.map(|target| format!("Target {}", target + 1));
        let parts = [
            self.command.map(|command| command.to_string()),
            self.movement.map(|movement| movement.to_string()),
            target,
            self.melee.map(|order| order.to_string()),
            self.skips_event.then(|| "Skip".to_owned()),
        ];
        write!(
            f,
            "{}",
            parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
        )
    }
}

/// A command for the fleet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are those on the buttons")]
pub enum Command {
    Barrage,
    Normal,
    Dodge,
    Melee,
    Fighters,
    AntiAir,
    Special(u8),
}

impl Command {
    /// Every command, in the order of their numbers.
    const ALL: [Self; 9] = [
        Self::Barrage,
        Self::Normal,
        Self::Dodge,
        Self::Melee,
        Self::Fighters,
        Self::AntiAir,
        Self::Special(1),
        Self::Special(2),
        Self::Special(3),
    ];

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|command| *command == self)
            .unwrap_or_default()
    }
}

impl Display for Command {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Barrage => write!(f, "Barrage"),
            Self::Normal => write!(f, "Normal"),
            Self::Dodge => write!(f, "Dodge"),
            Self::Melee => write!(f, "Melee"),
            Self::Fighters => write!(f, "Fighters"),
            Self::AntiAir => write!(f, "AA"),
            Self::Special(number) => write!(f, "Special {number}"),
        }
    }
}

/// Where the fleet goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are those on the buttons")]
pub enum Movement {
    StandBy,
    Forward,
    Back,
}

impl Movement {
    const ALL: [Self; 3] = [Self::StandBy, Self::Forward, Self::Back];
}

impl Display for Movement {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::StandBy => write!(f, "Stand By"),
            Self::Forward => write!(f, "Forward"),
            Self::Back => write!(f, "Back"),
        }
    }
}

/// What the crew does in a melee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are those on the buttons")]
pub enum MeleeOrder {
    Leader,
    Slash,
    Shoot,
    Retreat,
    Skill,
}

impl MeleeOrder {
    const ALL: [Self; 5] = [
        Self::Leader,
        Self::Slash,
        Self::Shoot,
        Self::Retreat,
        Self::Skill,
    ];
}

impl Display for MeleeOrder {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

/// How a battle ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub enum Outcome {
    Victory = 1,
    Defeat = 2,
    Draw = 3,
}

impl Outcome {
    /// Returns the outcome that a script variable keeps. Anything unknown is no victory.
    pub(crate) const fn from_result(result: i32) -> Self {
        match result {
            1 => Self::Victory,
            2 => Self::Defeat,
            _ => Self::Draw,
        }
    }

    const fn from_route(route: u16) -> Option<Self> {
        match route {
            1 => Some(Self::Victory),
            2 => Some(Self::Defeat),
            3 => Some(Self::Draw),
            _ => None,
        }
    }
}

/// The state of a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Key {
    /// It can be chosen.
    Ready,
    /// It is chosen.
    Chosen,
    /// It cannot be chosen now.
    Off,
}

/// How a button for moving back looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Retreat {
    /// The fleet moves back.
    Back,
    /// The fleet can leave the battle.
    Leave,
    /// The fleet cannot move back.
    Blocked,
}

/// What is known about a ship of the enemy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Foe {
    /// Number of its class.
    pub class: i32,
    /// Its row in the formation.
    pub formation: i32,
    /// Its button.
    pub key: Key,
    /// Whether nothing is known about its class.
    pub is_hidden: bool,
}

/// A weapon of a ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weapon {
    /// Number of its kind.
    pub kind: i32,
    /// Whether it reaches the target. This is unknown once the ship is lost.
    pub reaches: Option<bool>,
}

/// What is known about one of the player's ships.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vessel {
    /// Its weapons.
    pub weapons: [Option<Weapon>; 5],
    /// Its crew, and how many there can be.
    pub crew: [i32; 2],
    /// Its durability, and how high that can be.
    pub health: [i32; 2],
    /// Its fighters.
    pub fighters: i32,
}

/// Where everyone is on the battlefield, in the units of the scripts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    /// How far the player's fleet has come.
    pub player: i32,
    /// How far its radar reaches.
    pub reach: i32,
    /// How far its fighters have come, if they are out.
    pub fighters: Option<i32>,
    /// How far the enemy has come, unless it has been defeated.
    pub enemy: Option<i32>,
    /// How far its fighters have come, if they are out.
    pub enemy_fighters: Option<i32>,
}

/// What is known about a crew in a melee.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crew {
    /// How many people there are.
    pub count: i32,
    /// Rows of the two who lead it in the table of characters.
    pub leaders: [i32; 2],
    /// How often each of them can still act.
    pub stars: [i32; 2],
    /// How skilled they are together.
    pub skill: i32,
    /// What it does.
    pub command: i32,
    /// The power for the skill, and how high that can be.
    pub gauge: [i32; 2],
    /// Number of the leader's portrait.
    pub portrait: i32,
    /// Number of the crew's uniform.
    pub uniform: i32,
}

/// Everything that the labels on both screens say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    /// The power for commands, and how high that can be.
    pub gauge: [i32; 2],
    /// The buttons for commands. The player does not know those that are missing.
    pub commands: [Option<Key>; 9],
    /// The buttons for moving, of which the last is described by `retreat`.
    pub movements: [Option<Key>; 3],
    /// What the last of them does.
    pub retreat: Option<Retreat>,
    /// The enemy's ships, by their place in the fleet.
    pub foes: [Option<Foe>; 5],
    /// The player's ships, by their place in the fleet.
    pub vessels: [Option<Vessel>; 5],
    /// Where everyone is.
    pub field: Field,
    /// Whether enemy fighters attack the fleet.
    pub is_raided: bool,
    /// Numbers of the advantages that the fleet has.
    pub advantages: Vec<i32>,
    /// The buttons in a melee, in the order of [`MeleeOrder`].
    pub melee: [Option<Key>; 5],
    /// Number of the skill that the crew can use in a melee, or 0.
    pub skill: i32,
    /// Both crews in a melee, first the player's.
    pub crews: [Crew; 2],
    /// Number of the sign for the crew whose command beats the other's.
    pub upper_hand: i32,
}

/// The name of what happens during an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventLabel {
    /// Whether the enemy does it.
    pub is_enemy: bool,
    /// Number of the name.
    pub name: i32,
    /// How little power is left for it, from 0 to 2.
    pub weakness: i32,
}

/// Something that the upper screen shows from close by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleEvent {
    /// Its row in the table of events.
    pub kind: i32,
    /// The row of the ship that it is about in the table of parties.
    pub actor: i32,
    /// What it is called, if that shows.
    pub label: Option<EventLabel>,
}

/// How far a melee has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Melee {
    /// There is none.
    None,
    /// It is ordered.
    Ordered,
    /// The battle disappears for it.
    Starting,
    /// The crews fight.
    Fighting,
    /// It disappears.
    Ending,
    /// It was the end of the battle.
    Final,
}

impl Melee {
    /// Returns how far the battle has given way.
    const fn phase(self) -> Phase {
        match self {
            Self::None | Self::Ordered => Phase::Battle,
            Self::Starting => Phase::Farewell,
            Self::Fighting | Self::Ending | Self::Final => Phase::Melee,
        }
    }
}

/// A battle (GAME). A script decides what happens in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Battle {
    /// How it ended, once that is decided.
    pub outcome: Option<Outcome>,
    /// The event that the upper screen shows.
    pub event: Option<BattleEvent>,
    /// How far a melee has come.
    pub melee: Melee,
    /// What the labels say.
    pub board: Board,
    /// The ships, and how they are seen.
    pub battlefield: Box<Battlefield>,
    /// How much the buttons show, up to [`Self::GLOW_LIMIT`].
    pub glow: i32,
    /// Whether the camera looks at the enemy's fleet, and not the player's.
    pub watches_enemy: bool,
    /// Pictures of the upper screen for which the battlefield has been shown.
    pub age: u32,
    /// Glints on what is bright on the upper screen.
    pub glints: Glints,
    /// Whether everything on the battlefield disappears at the end of this pass.
    is_cleared: bool,
    /// How far the battle had given way to a melee when this pass started.
    phase: Phase,
    /// Whether nothing happens, while everything else goes on.
    pub(crate) is_held: bool,
    /// What the player has ordered since the last step.
    orders: Orders,
    /// Passes left until the scene ends, once there is an outcome.
    pub countdown: i32,
}

impl Battle {
    /// The script group that decides what happens in each step.
    const STEP_SCRIPT: u16 = 0x137;
    /// How bright the buttons get.
    pub const GLOW_LIMIT: i32 = 0x1c;

    /// Opens the scene, after a script has prepared the fleets.
    pub(crate) fn open(data: &GameData, world: &mut World, script: &mut ScriptState) -> Self {
        /// Passes from the outcome to the end of the scene.
        const COUNTDOWN: i32 = 60;

        world.clock = 0;
        world.scatter_dust();
        script.set(MELEE_ENDED, 0);
        let music = script.variables[BATTLE_MUSIC].value.into();
        world.sounds.play_music(script, music);

        Self {
            outcome: None,
            event: None,
            melee: Melee::None,
            board: Board::read(data, world, script, None),
            battlefield: Box::new(Battlefield::open(data, world, script)),
            glow: Self::GLOW_LIMIT,
            watches_enemy: false,
            age: 0,
            glints: Glints::default(),
            is_cleared: false,
            phase: Phase::Battle,
            is_held: false,
            orders: Orders::default(),
            countdown: COUNTDOWN,
        }
    }

    /// Tells whether the battle gives way to a melee, or already has.
    pub const fn is_boarding(&self) -> bool {
        !matches!(self.melee.phase(), Phase::Battle)
    }

    /// Tells whether a melee shows, and not the battlefield.
    pub const fn shows_melee(&self) -> bool {
        matches!(self.melee.phase(), Phase::Melee)
    }

    /// Tells whether a melee has shown already when this pass started.
    pub const fn began_in_melee(&self) -> bool {
        matches!(self.phase, Phase::Melee)
    }

    /// Takes what the player has ordered since the last time.
    pub(crate) fn take_orders(&mut self) -> Orders {
        std::mem::take(&mut self.orders)
    }

    /// Ends the battle at once.
    pub(crate) fn finish(&mut self, script: &mut ScriptState, outcome: Outcome) {
        self.outcome = Some(outcome);
        script.set(BATTLE_RESULT, outcome as i32);
    }

    /// Tells whether the scene can end now.
    pub(crate) fn is_over(&self, curtain: Curtain) -> bool {
        self.countdown < 0 && (curtain.is_open() || self.melee == Melee::Final)
    }

    /// Stops the sounds that would outlast the scene.
    pub(crate) fn quieten(&self, world: &mut World, script: &mut ScriptState) {
        for loop_sound in LOOP_SOUNDS {
            world.sounds.stop_effect(loop_sound, 0);
        }
        world.sounds.stop_recording(script);

        if script.variables[MELEE_ENDED].value == 1 {
            world.sounds.stop_music(script, 0);
        }
    }

    /// Tells whether nothing changes any more while the battle is held.
    pub(crate) fn is_still(&self) -> bool {
        let shows_buttons = self.event.is_none();
        let limit = if shows_buttons { Self::GLOW_LIMIT } else { 0 };
        self.is_held && self.glow == limit
    }

    /// Tells whether the scene has to disappear, to show another place or for good.
    pub(crate) const fn is_disappearing(&self) -> bool {
        matches!(self.melee, Melee::Starting | Melee::Ending | Melee::Final)
    }

    /// Goes through a pass of the main loop, except for what the player does.
    ///
    /// The fleets only act on the passes of the upper screen, when `orders` are carried out.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &mut ScriptState,
        curtain: Curtain,
        orders: Option<Orders>,
    ) -> Result<(), ScriptFault> {
        self.phase = self.melee.phase();
        if let Some(orders) = orders {
            carry_out(script, orders);
            let effects = self.step(data, world, script)?;
            let clock = world.clock.wrapping_sub(1);
            self.battlefield.act(data, world, script, &effects, clock);
        }

        self.glow += if self.event.is_none() { 4 } else { -4 };
        self.glow = self.glow.clamp(0, Self::GLOW_LIMIT);
        self.change_place(world, script, curtain);

        if orders.is_some() || self.is_held {
            let shows_field = self.event.is_none() && matches!(self.melee, Melee::None);
            self.age = if shows_field { self.age + 1 } else { 0 };
        }
        if matches!(self.melee, Melee::None | Melee::Ordered | Melee::Fighting) {
            self.board = Board::read(data, world, script, self.outcome);
            if let Some(order) = self.orders.melee {
                self.board.press(order);
            }
        }
        if self.outcome.is_some() && self.countdown >= 0 {
            self.countdown -= 1;
        }
        Ok(())
    }

    /// Lets the script decide what happens next, and returns what the scene has to show.
    fn step(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &mut ScriptState,
    ) -> Result<Vec<[i32; 4]>, ScriptFault> {
        if self.outcome.is_some() {
            return Ok(Vec::new());
        }

        script.calls.clear();
        script.segment = data
            .script
            .group_start(Self::STEP_SCRIPT)
            .ok_or(ScriptFault::MissingGroup(Self::STEP_SCRIPT))?;

        let mut host = WorldHost::new(data, world);
        let mut engine = Engine {
            script: &data.script,
            state: script,
            host: &mut host,
        };
        let mut count = 0;
        let end = loop {
            let step = engine.step()?;
            if !matches!(step.next, Next::Segment(_)) {
                break step.next;
            }

            count += 1;
            if count == ScriptFault::LONGEST_RUN {
                return Err(ScriptFault::Endless(engine.state.segment));
            }
        };

        let mut effects: Vec<[i32; 4]> = Vec::new();
        for effect in host.unhandled {
            if let Effect::QueueBattleEffect(effect) = effect {
                effects.truncate(EFFECT_LIMIT - 1);
                effects.push(effect);
            }
        }

        if let Next::Scene { route, .. } = end
            && let Some(outcome) = Outcome::from_route(route)
        {
            self.finish(script, outcome);
            self.countdown -= 1;
        }
        for effect in &effects {
            self.name(data, world, script, *effect);
        }
        Ok(effects)
    }

    /// Names the event that the script asks for, if it does.
    fn name(
        &mut self,
        data: &GameData,
        world: &World,
        script: &mut ScriptState,
        [effect, kind, actor, variant]: [i32; 4],
    ) {
        const EVENT: i32 = 0;
        const NO_EVENT: i32 = 0xff;
        /// The labels from here on are for what the enemy does.
        const ENEMY: i32 = 0x10;
        const MIDDLE: i32 = 3000;
        const HIGH: i32 = 6000;

        if effect != EVENT {
            return;
        }
        if kind == NO_EVENT {
            self.event = None;
            return;
        }

        let file = world.cell(data, Table::BattleEvent, kind, EVENT_FILE) + variant;
        if let Some(length) = Cutscene::length(data, file) {
            script.set(EVENT_LENGTH, length);
        }

        let label = world.cell(data, Table::BattleEvent, kind, EVENT_LABEL);
        let is_enemy = label >= ENEMY;
        let gauge = script.variables[if is_enemy { ENEMY_GAUGE } else { GAUGE }].value;
        self.event = Some(BattleEvent {
            kind,
            actor,
            label: (label % ENEMY != 0).then_some(EventLabel {
                is_enemy,
                name: label % ENEMY,
                weakness: match i32::from(gauge) {
                    ..MIDDLE => 2,
                    MIDDLE..HIGH => 1,
                    _ => 0,
                },
            }),
        });
    }

    /// Goes from the battle to a melee or back, once the script and the curtain allow that.
    fn change_place(&mut self, world: &mut World, script: &mut ScriptState, curtain: Curtain) {
        let is_boarding = script.variables[MELEE].value != 0;

        match self.melee {
            Melee::None if self.outcome.is_none() && is_boarding => {
                self.melee = Melee::Ordered;
            }
            Melee::Ordered => {
                self.melee = Melee::Starting;
                self.is_cleared = true;
                self.battlefield.gather(world);
                change_music(world, script, MELEE_MUSIC);
                world.sounds.load_melee();
            }
            Melee::Starting if curtain.is_closed() => {
                self.melee = Melee::Fighting;
                self.battlefield.begin_melee(crew_counts(script));
            }
            Melee::Fighting if self.outcome.is_some() || !is_boarding => {
                self.melee = Melee::Ending;
            }
            Melee::Ending if curtain.is_closed() && self.outcome.is_some() => {
                self.melee = Melee::Final;
                script.set(MELEE_ENDED, 1);
            }
            Melee::Ending if curtain.is_closed() => {
                self.melee = Melee::None;
                self.is_cleared = true;
                change_music(world, script, BATTLE_MUSIC);
            }
            _ => {}
        }
    }

    /// Heeds the player during a pass. Input only counts while `is_open`.
    pub(crate) fn listen(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        input: Input,
        is_open: bool,
    ) {
        if !is_open {
            return;
        }

        world.shows_outside ^= input.pressed.any(Buttons::A);
        if self.event.is_some() {
            self.skip(world, script, input);
            return;
        }

        let tapped = |plane: usize| input.tap.map_or(0, |tap| hit(data, "W000", plane, tap));
        match self.melee {
            Melee::None if self.outcome.is_none() => {
                self.command(world, script, input, tapped(0));
            }
            Melee::Fighting => self.fight(world, script, tapped(1)),
            _ => {}
        }
    }

    /// Lets everything on the battlefield go on after the player has had a say.
    pub(crate) fn follow(
        &mut self,
        data: &GameData,
        world: &mut World,
        script: &ScriptState,
        input: Input,
        is_lower: bool,
    ) {
        if self.is_held {
            return;
        }

        let moment = Moment {
            clock: world.clock.wrapping_sub(u32::from(!is_lower)),
            is_lower,
            phase: self.phase,
            shown: self.melee.phase(),
        };
        self.battlefield
            .follow(data, world, script, input, self.watches_enemy, moment);
        if std::mem::take(&mut self.is_cleared) {
            self.battlefield.clear();
            if !self.is_boarding() {
                self.battlefield.end_melee();
            }
        }

        if !is_lower && moment.shown == Phase::Melee {
            let commands = (self.melee == Melee::Fighting)
                .then(|| CREW_COMMANDS.map(|id| script.variables[id].value.into()));
            self.battlefield
                .brawl(data, world, crew_counts(script), commands);
        }

        let shows_field = self.event.is_none() && self.melee.phase() == Phase::Battle;
        if !is_lower && shows_field {
            self.glints.search(&mut world.dice);
        } else {
            self.glints.skip();
        }
    }

    /// Skips the view of an event, unless the player has to see it.
    fn skip(&mut self, world: &mut World, script: &ScriptState, input: Input) {
        const DAMAGE: usize = 758;
        const DEPARTURE: usize = 663;

        let value = |id: usize| script.variables[id].value;
        let kind = value(EVENT_KIND);
        let shoulders = Buttons::L.with(Buttons::R);
        let buttons = if kind == value(DAMAGE) {
            input.pressed
        } else {
            input.held
        };

        if (buttons.any(shoulders) || input.tap.is_some()) && kind != value(DEPARTURE) {
            self.orders.skips_event = true;
            self.battlefield.clear();
            world.sounds.silence(script);
        }
    }

    /// Heeds the buttons of the battle.
    fn command(&mut self, world: &mut World, script: &ScriptState, input: Input, tapped: u8) {
        const COMMANDS: u8 = 1;
        const STAND_BY: u8 = 10;
        const FORWARD: u8 = 11;
        const BACK: u8 = 12;
        const CAMERA: u8 = 13;
        const OTHER_CAMERA: u8 = 14;
        const TARGETS: u8 = 15;
        const LAST_TARGET: u8 = 19;

        let button = [
            (Buttons::B, STAND_BY),
            (Buttons::Y, BACK),
            (Buttons::A, FORWARD),
        ]
        .into_iter()
        .find_map(|(button, spot)| input.pressed.any(button).then_some(spot))
        .unwrap_or(tapped);
        let value = |id: usize| i32::from(script.variables[id].value);

        let is_new = match button {
            COMMANDS..STAND_BY => {
                let command = Command::ALL[usize::from(button - COMMANDS)];
                if !self.board.can(command) {
                    return;
                }
                self.orders.command = Some(command);
                value(COMMAND) != i32::from(button)
            }
            STAND_BY..=BACK => {
                let index = button - STAND_BY;
                if value(MOVEMENTS_ALLOWED[usize::from(index)]) != 1 {
                    return;
                }
                self.orders.movement = Some(Movement::ALL[usize::from(index)]);
                let is_blocked = button == BACK && self.board.retreat == Some(Retreat::Blocked);
                value(MOVEMENT) != i32::from(index) + 1 && !is_blocked
            }
            CAMERA | OTHER_CAMERA => {
                self.watches_enemy = !self.watches_enemy;
                self.battlefield.look_away();
                true
            }
            TARGETS..=LAST_TARGET => {
                let target = button - TARGETS;
                let foe = self.board.foes[usize::from(target)];
                if foe.is_none_or(|foe| foe.key == Key::Off) {
                    return;
                }
                self.orders.target = Some(target);
                let is_new = value(TARGET) != i32::from(target);
                if is_new {
                    self.battlefield.look_away();
                }
                is_new
            }
            _ => return,
        };

        if is_new {
            world.sounds.reply(Reply::Press);
        }
    }

    /// Heeds the buttons of a melee.
    fn fight(&mut self, world: &mut World, script: &ScriptState, tapped: u8) {
        const PORTRAIT: u8 = 6;

        if tapped == PORTRAIT {
            self.battlefield.look_on();
            world.sounds.reply(Reply::Press);
            return;
        }

        let Some(index) = usize::from(tapped).checked_sub(1) else {
            return;
        };
        let Some(order) = MeleeOrder::ALL.get(index) else {
            return;
        };
        let is_ready = match order {
            MeleeOrder::Retreat if script.variables[IS_BOARDED].value != 0 => false,
            MeleeOrder::Skill if self.board.skill == 0 => false,
            _ => script.variables[MELEE_CHOICES[index]].value == 1,
        };
        if is_ready {
            self.orders.melee = Some(*order);
            self.board.press(*order);
            world.sounds.reply(Reply::Press);
        }
    }

    /// Lists what the player can order at the moment.
    pub(crate) fn choices(&self, script: &ScriptState) -> Vec<Orders> {
        let nothing = Orders::default();
        let mut choices = vec![nothing];

        if self.outcome.is_some() {
            return choices;
        }
        if self.event.is_some() {
            choices.push(Orders {
                skips_event: true,
                ..nothing
            });
            return choices;
        }

        if self.melee == Melee::Fighting {
            let orders = MeleeOrder::ALL.into_iter().zip(self.board.melee);
            choices.extend(
                orders
                    .filter(|(_, key)| key.is_some_and(|key| key != Key::Off))
                    .map(|(order, _)| Orders {
                        melee: Some(order),
                        ..nothing
                    }),
            );
            return choices;
        }

        let commands = Command::ALL.into_iter();
        choices.extend(
            commands
                .filter(|command| self.board.can(*command))
                .map(|command| Orders {
                    command: Some(command),
                    ..nothing
                }),
        );
        let movements = Movement::ALL.into_iter().zip(MOVEMENTS_ALLOWED);
        choices.extend(
            movements
                .filter(|(_, allowed)| script.variables[*allowed].value == 1)
                .map(|(movement, _)| Orders {
                    movement: Some(movement),
                    ..nothing
                }),
        );
        let targets = (0..).zip(self.board.foes);
        choices.extend(
            targets
                .filter(|(_, foe)| foe.is_some_and(|foe| foe.key == Key::Ready))
                .map(|(target, _)| Orders {
                    target: Some(target),
                    ..nothing
                }),
        );
        choices
    }
}

impl Board {
    /// Shows an order for the crew as chosen, before anybody obeys.
    fn press(&mut self, order: MeleeOrder) {
        for (index, key) in self.melee.iter_mut().enumerate() {
            *key = match key {
                Some(Key::Chosen | Key::Ready) if index == order as usize => Some(Key::Chosen),
                Some(Key::Chosen) => Some(Key::Ready),
                _ => *key,
            };
        }
    }

    /// Tells whether a command can be given.
    fn can(&self, command: Command) -> bool {
        self.commands[command.index()].is_some_and(|key| key != Key::Off)
    }

    /// Reads what the labels say from the variables and tables of the script.
    fn read(
        data: &GameData,
        world: &World,
        script: &ScriptState,
        outcome: Option<Outcome>,
    ) -> Self {
        const RAID: i32 = 4;

        let value = |id: usize| i32::from(script.variables[id].value);
        let party = |row: i32, column: usize| world.cell(data, Table::Party, row, column);
        let places = [0, 1, 2, 3, 4];

        let command = value(COMMAND);
        let commands = std::array::from_fn(|index| {
            let is_known = index
                .checked_sub(COMMANDS_READY.len() - COMMANDS_ALLOWED.len())
                .is_none_or(|index| value(COMMANDS_ALLOWED[index]) == 1);
            is_known.then(|| {
                if value(COMMANDS_READY[index]) != 1 {
                    Key::Off
                } else if command == index as i32 + 1 {
                    Key::Chosen
                } else {
                    Key::Ready
                }
            })
        });

        let movement = value(MOVEMENT);
        let movements = [1, 2, 3].map(|number| {
            Some(if movement == number {
                Key::Chosen
            } else {
                Key::Ready
            })
        });
        let retreat = match value(RETREAT) {
            0 => Some(Retreat::Back),
            1 => Some(Retreat::Leave),
            2 => Some(Retreat::Blocked),
            _ => None,
        };

        let foes = places.map(|place| {
            let row = place + FLEET_SIZE;
            let situation = party(row, SITUATION);
            if ![FIGHTS, IS_LOST].contains(&situation) {
                return None;
            }

            let is_hidden =
                situation == FIGHTS && place == FLEET_SIZE - 1 && value(HAS_HIDDEN_ENEMY) != 0;
            Some(Foe {
                class: world.cell(data, Table::Ship, party(row, SHIP), SHIP_CLASS),
                formation: party(row, FORMATION),
                key: if situation == IS_LOST || is_hidden {
                    Key::Off
                } else if value(TARGET) == place {
                    Key::Chosen
                } else {
                    Key::Ready
                },
                is_hidden,
            })
        });
        let vessels = places.map(|row| Vessel::read(data, world, row));

        let [fighters, enemy_fighters] = [0, 1].map(|side| {
            let is_out = ![0, 7].contains(&value(FIGHTER_STATES[side]));
            is_out.then(|| value(FIGHTER_PLACES[side]))
        });
        let field = Field {
            player: value(PLACE),
            reach: value(REACH),
            fighters,
            enemy: (outcome != Some(Outcome::Victory)).then(|| value(ENEMY_PLACE)),
            enemy_fighters,
        };

        let order = value(MELEE_ORDER);
        let skill = value(MELEE_SKILL);
        let melee = std::array::from_fn(|index| {
            let is_skill = index == MeleeOrder::Skill as usize;
            let is_retreat = index == MeleeOrder::Retreat as usize;
            if is_skill && skill == 0 || is_retreat && value(IS_BOARDED) != 0 {
                return None;
            }

            let number = index as i32 + 1;
            let is_chosen = order == number || is_skill && order > number;
            Some(if value(MELEE_CHOICES[index]) == 0 {
                Key::Off
            } else if is_chosen {
                Key::Chosen
            } else {
                Key::Ready
            })
        });

        Self {
            gauge: [GAUGE, GAUGE_LIMIT].map(value),
            commands,
            movements,
            retreat,
            foes,
            vessels,
            field,
            is_raided: value(FIGHTER_STATES[1]) == RAID,
            advantages: (0..)
                .zip(ADVANTAGES)
                .filter(|(_, id)| value(*id) != 0)
                .map(|(number, _)| number)
                .collect(),
            melee,
            skill,
            crews: [0, 1].map(|side| Crew::read(data, world, script, side)),
            upper_hand: value(UPPER_HAND),
        }
    }
}

impl Crew {
    fn read(data: &GameData, world: &World, script: &ScriptState, side: usize) -> Self {
        const LEADERS: [[usize; 2]; 2] = [[787, 791], [797, 801]];
        const STARS: [[usize; 2]; 2] = [[788, 792], [798, 802]];
        const SKILLS: [[usize; 2]; 2] = [[790, 794], [800, 804]];
        const GAUGES: [usize; 2] = [805, 1675];
        const GAUGE_LIMIT: usize = 807;
        const PORTRAIT: usize = 315;
        const UNIFORM: usize = 318;

        let value = |id: usize| i32::from(script.variables[id].value);
        let leaders = LEADERS[side].map(value);
        let leader = |column: usize| world.cell(data, Table::Character, leaders[0], column);

        Self {
            count: value(CREW_COUNTS[side]),
            leaders,
            stars: STARS[side].map(value),
            skill: SKILLS[side].map(value).iter().sum(),
            command: value(CREW_COMMANDS[side]),
            gauge: [GAUGES[side], GAUGE_LIMIT].map(value),
            portrait: leader(PORTRAIT),
            uniform: leader(UNIFORM),
        }
    }
}

impl Vessel {
    fn read(data: &GameData, world: &World, row: i32) -> Option<Self> {
        let party = |column: usize| world.cell(data, Table::Party, row, column);
        let situation = party(SITUATION);
        if ![FIGHTS, IS_LOST].contains(&situation) {
            return None;
        }

        let weapons = std::array::from_fn(|index| {
            let weapon = party(WEAPONS[index]);
            (weapon != 0).then(|| Weapon {
                kind: world.cell(data, Table::Weapon, weapon, WEAPON_TYPE) & 15,
                reaches: (situation == FIGHTS).then(|| party(WEAPONS_IN_RANGE[index]) == 1),
            })
        });
        let [crew, crew_limit] = CREW.map(party);
        let is_fighting = situation == FIGHTS;

        Some(Self {
            weapons,
            crew: [if is_fighting { crew } else { 0 }, crew_limit],
            health: HEALTH.map(party),
            fighters: if is_fighting { party(FIGHTERS) } else { 0 },
        })
    }
}

/// Passes on what both sides have ordered to the script.
fn carry_out(script: &mut ScriptState, orders: Orders) {
    const NEW_COMMAND: usize = 1729;
    const NEW_MOVEMENT: usize = 766;
    const MELEE_COMMAND: usize = 785;
    const ENEMY_COMMAND_ORDER: usize = 1231;
    const ENEMY_NEW_COMMAND: usize = 1730;
    const ENEMY_MOVEMENT_ORDER: usize = 1232;
    const ENEMY_NEW_MOVEMENT: usize = 768;
    const ENEMY_TARGET_ORDER: usize = 1235;
    const ENEMY_TARGET: usize = 1219;
    const ENEMY_MELEE_ORDER: usize = 1237;
    const ENEMY_MELEE_COMMAND: usize = 795;

    if let Some(command) = orders.command {
        script.set(COMMAND_ORDER, command.index() as i32 + 1);
    }
    if let Some(movement) = orders.movement {
        script.set(MOVEMENT_ORDER, movement as i32 + 1);
    }
    if let Some(target) = orders.target {
        script.set(TARGET_ORDER, target.into());
    }
    if let Some(order) = orders.melee {
        // The skills follow the four orders that every crew knows.
        let number = match order {
            MeleeOrder::Skill => i32::from(script.variables[MELEE_SKILL].value) + 4,
            _ => order as i32 + 1,
        };
        script.set(MELEE_ORDER, number);
    }
    if orders.skips_event {
        script.set(EVENT_SKIPPED, 1);
    }

    let variables = &mut script.variables;
    for (order, target) in [
        (COMMAND_ORDER, NEW_COMMAND),
        (MOVEMENT_ORDER, NEW_MOVEMENT),
        (ENEMY_COMMAND_ORDER, ENEMY_NEW_COMMAND),
        (ENEMY_MOVEMENT_ORDER, ENEMY_NEW_MOVEMENT),
    ] {
        let order = std::mem::take(&mut variables[order].value);
        if order != 0 {
            variables[target].value = order;
        }
    }
    for (order, target) in [
        (TARGET_ORDER, TARGET),
        (MELEE_ORDER, MELEE_COMMAND),
        (ENEMY_TARGET_ORDER, ENEMY_TARGET),
        (ENEMY_MELEE_ORDER, ENEMY_MELEE_COMMAND),
    ] {
        variables[target].value = variables[order].value;
    }
}

/// Returns how many people there are on each side of a melee.
fn crew_counts(script: &ScriptState) -> [i32; 2] {
    CREW_COUNTS.map(|id| script.variables[id].value.into())
}

/// Starts the music that a variable names, even if it plays already.
fn change_music(world: &mut World, script: &mut ScriptState, id: usize) {
    let music = script.variables[id].value.into();
    world.sounds.silence(script);
    script.variables[MUSIC].value = 0;
    world.sounds.play_music(script, music);
}
