//! What the page shows of a battle.

use perihelion_game::Game;
use perihelion_script::Table;
use serde::Serialize;

use super::{Body, Fact, Teller, Worth, cell_target, compared};
use crate::{Target, view::situation};

/// How long the battlefield is, in the units of the scripts.
const LENGTH: i32 = 6000;
/// From how close by the crews can board each other.
const MELEE_RANGE: i32 = 500;
const FLEET_SIZE: usize = 5;
/// The patience that the enemy starts each plan with.
const PATIENCE: i32 = 70;

const MODE: u16 = 741;
const CANNOT_ESCAPE: u16 = 215;
const CANNOT_BOARD: u16 = 218;
const MELEE_LIMIT: u16 = 807;

// The columns of the party, by the constants that stand for them.
const SITUATION: u16 = 12;
const SHIP: u16 = 733;
const HEALTH: [u16; 2] = [22, 23];
const CREW: [u16; 2] = [15, 21];
const ROW: u16 = 433;
const FATIGUE: u16 = 14;
const VALUES: [(&str, u16); 4] = [
    ("Speed", 24),
    ("Mobility", 25),
    ("Armour", 596),
    ("Radar", 26),
];
const FIGHTERS: u16 = 38;
const FIGHTER_COUNTS: [u16; 2] = [33, 36];
const SKILLS: [u16; 3] = [2, 1, 835];
const WEAPONS: [u16; 5] = [103, 97, 109, 115, 88];
/// Where the strength, the range, and whether it reaches stand after the kind of a weapon.
const WEAPON_PARTS: [usize; 3] = [1, 2, 7];

// The columns of skills.
const COST: u16 = 1330;
const SKILL_KIND: u16 = 1333;

// How the enemy decides.
const KIND: u16 = 531;
const PLAN: u16 = 1542;
const STAGE: u16 = 561;
const PATIENCE_LEFT: u16 = 1668;
const NEXT_DECISION: u16 = 1056;
const WANTED_DISTANCE: u16 = 1667;
const REACHES: u16 = 1057;
const PLAYER_ACTED: u16 = 1661;
const HAS_GUNS: u16 = 442;
const MELEE_CHANCES: [u16; 2] = [1666, 1663];
const FIRES_MORE: u16 = 1733;
const LAUNCHES_MORE: u16 = 1734;
const DODGE_WEIGHT: u16 = 1064;
const ANTI_AIR_WEIGHT: u16 = 1066;
const ROUTINES: [(&str, u16); 3] = [
    ("Many people", 1786),
    ("Under two thirds", 1787),
    ("Under one third", 1788),
];
const AVOIDED: u16 = 1789;

/// Commands in the order of their numbers, after none.
const COMMANDS: [&str; 9] = [
    "Barrage",
    "Normal fire",
    "Dodge",
    "Melee",
    "Fighters",
    "Anti-air fire",
    "Special 1",
    "Special 2",
    "Special 3",
];

/// Where the scripts keep what is known about a fleet.
struct Side {
    title: &'static str,
    /// The row of its first ship in the table of the party.
    first: usize,
    /// The column with who is in command of a ship.
    commander: u16,
    gauge: [u16; 2],
    place: u16,
    radar: u16,
    speed: u16,
    command: u16,
    order: u16,
    movement: u16,
    target: u16,
    leaves: u16,
    /// The first of the variables that tell which commands are possible.
    possible: u16,
    fighters: u16,
    fighter_place: u16,
    /// How long each of the special commands goes on.
    effects: [u16; 3],
    melee: MeleeSide,
}

/// Where the scripts keep what is known about a crew in a melee.
struct MeleeSide {
    crew: u16,
    order: u16,
    action: u16,
    gauge: u16,
    /// The leaders, with how often each can still act.
    leaders: [[u16; 2]; 2],
}

const PLAYER: Side = Side {
    title: "The player",
    first: 0,
    commander: 87,
    gauge: [1036, 1037],
    place: 820,
    radar: 819,
    speed: 722,
    command: 782,
    order: 765,
    movement: 611,
    target: 1218,
    leaves: 1360,
    possible: 1209,
    fighters: 862,
    fighter_place: 860,
    effects: [1324, 1325, 1326],
    melee: MeleeSide {
        crew: 786,
        order: 785,
        action: 852,
        gauge: 805,
        leaders: [[787, 788], [791, 792]],
    },
};

const ENEMY: Side = Side {
    title: "The enemy",
    first: FLEET_SIZE,
    commander: 1549,
    gauge: [1035, 1038],
    place: 832,
    radar: 1034,
    speed: 725,
    command: 781,
    order: 767,
    movement: 780,
    target: 1219,
    leaves: 1361,
    possible: 1039,
    fighters: 863,
    fighter_place: 861,
    effects: [772, 776, 773],
    melee: MeleeSide {
        crew: 796,
        order: 795,
        action: 853,
        gauge: 1675,
        leaders: [[797, 798], [801, 802]],
    },
};

/// Where everyone is, from the player's end of the battlefield.
#[derive(Debug, Serialize)]
pub(super) struct Field {
    length: i32,
    fleets: [Position; 2],
}

#[derive(Debug, Serialize)]
struct Position {
    place: i32,
    /// How far its radar reaches.
    radar: i32,
    /// Where its fighters are, if they are out.
    fighters: Option<i32>,
}

/// Everything about one of the fleets.
#[derive(Debug, Serialize)]
pub(super) struct Fleet {
    title: &'static str,
    cards: Vec<BattleCard>,
}

#[derive(Debug, Default, Serialize)]
struct BattleCard {
    title: String,
    subtitle: String,
    is_lost: bool,
    meters: Vec<Meter>,
    facts: Vec<Fact>,
    /// What has to happen before the enemy does what it plans.
    waits: Vec<Wait>,
    weapons: Vec<Weapon>,
    /// How likely each plan is, if the enemy makes one now.
    odds: Vec<Odds>,
}

/// A number with an end.
#[derive(Debug, Serialize)]
struct Meter {
    fact: Fact,
    limit: i32,
}

#[derive(Debug, Serialize)]
struct Wait {
    text: String,
    holds: bool,
}

#[derive(Debug, Serialize)]
struct Weapon {
    name: String,
    strength: i32,
    range: i32,
    reaches: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Odds {
    plan: &'static str,
    weight: i32,
    percent: usize,
    /// Why it is impossible, if it is.
    obstacle: Option<&'static str>,
}

impl Teller<'_, '_> {
    pub(super) fn battle(&self) -> Body {
        let lead = match (self.now.battle(), self.now.encounter()) {
            (Some(battle), _) if battle.event.is_some() && battle.outcome.is_none() => {
                event(self.now).unwrap_or_else(|| situation(battle))
            }
            (Some(battle), _) => situation(battle),
            (None, Some(_)) => "The battle is about to begin".to_owned(),
            (None, None) => {
                return Body::Battle {
                    lead: "No battle is going on.".to_owned(),
                    field: None,
                    facts: Vec::new(),
                    fleets: Vec::new(),
                };
            }
        };

        Body::Battle {
            lead,
            field: Some(field(self.now)),
            facts: self.conditions(),
            fleets: [PLAYER, ENEMY]
                .iter()
                .map(|side| Fleet {
                    title: side.title,
                    cards: self.fleet(side),
                })
                .collect(),
        }
    }

    /// Compares a script variable, and puts its value into words.
    fn variable(&self, name: &str, id: u16, tell: impl Fn(i32) -> String) -> Fact {
        let values = [self.now, self.then].map(|game| told(number(game, id), &tell));
        compared(name, values).at(Target::Variable { id })
    }

    /// Compares a cell of a ship in the battle, and puts its value into words.
    fn part(&self, name: &str, ship: usize, column: u16, tell: impl Fn(i32) -> String) -> Fact {
        let values = [self.now, self.then].map(|game| told(cell(game, ship, column), &tell));
        let place = [ship, column_of(self.now, column)];
        compared(name, values).at(cell_target(Table::Party, place))
    }

    fn conditions(&self) -> Vec<Fact> {
        let distances = [self.now, self.then].map(|game| {
            told(distance(game), |distance| match distance {
                ..MELEE_RANGE => "close enough for a melee".to_owned(),
                _ => String::new(),
            })
        });
        let forbidden = |value| if value == 0 { "allowed" } else { "forbidden" }.to_owned();

        vec![
            compared("Distance", distances),
            self.variable("Escape", CANNOT_ESCAPE, forbidden),
            self.variable("Melee", CANNOT_BOARD, forbidden),
        ]
    }

    fn fleet(&self, side: &Side) -> Vec<BattleCard> {
        let is_enemy = side.first == ENEMY.first;
        let mut cards = Vec::new();

        if number(self.now, MODE) == 1 {
            cards.push(self.melee(side));
        }
        cards.push(self.standing(side));
        if is_enemy {
            cards.push(self.tactics());
            cards.extend(self.melee_tactics());
        }
        let ships = side.first..side.first + FLEET_SIZE;
        cards.extend(ships.filter_map(|ship| self.vessel(side, ship)));

        cards
            .into_iter()
            .filter_map(|card| self.narrowed(card))
            .collect()
    }

    /// Leaves only what was searched for.
    fn narrowed(&self, card: BattleCard) -> Option<BattleCard> {
        if self.matches(&card.title) || self.matches(&card.subtitle) {
            return Some(card);
        }

        let is_wanted = |fact: &Fact| self.matches(&fact.name) || self.matches(&fact.now.text);
        let mut card = BattleCard {
            waits: Vec::new(),
            odds: Vec::new(),
            ..card
        };
        card.meters.retain(|meter| is_wanted(&meter.fact));
        card.facts.retain(is_wanted);
        card.weapons.retain(|weapon| self.matches(&weapon.name));

        let is_empty = card.meters.is_empty() && card.facts.is_empty() && card.weapons.is_empty();
        (!is_empty).then_some(card)
    }

    /// Says what a fleet does.
    fn standing(&self, side: &Side) -> BattleCard {
        let aim = |target: i32| {
            let first = if side.first == 0 { ENEMY.first } else { 0 };
            let ship = first + usize::try_from(target).unwrap_or_default();
            self.class_name(ship)
        };
        let possible = [self.now, self.then].map(|game| {
            let names = (side.possible..).zip(COMMANDS);
            let names = names.filter(|(id, _)| number(game, *id) == 1);
            let names: Vec<_> = names.map(|(_, name)| name).collect();
            super::words(names.join(", "))
        });

        let mut facts = vec![
            self.variable("Does", side.command, command_name),
            self.variable("Ordered", side.order, command_name),
            compared("Could do", possible),
            self.variable("Moves", side.movement, |movement| {
                named(&["", "stands by", "forward", "back"], movement)
            }),
            self.variable("Way out", side.leaves, |leaves| {
                named(&["not yet", "open", "blocked"], leaves)
            }),
            self.variable("Target", side.target, aim),
            self.variable("Speed", side.speed, |_| String::new()),
            self.variable("Radar", side.radar, |_| {
                "ships further away count as the rear row".to_owned()
            }),
            self.variable("Fighters", side.fighters, |state| {
                named(&FIGHTER_STATES, state)
            }),
        ];

        for ((number, skill), effect) in (1..).zip(SKILLS).zip(side.effects) {
            let row = cell(self.now, side.first, skill);
            if row <= 0 {
                continue;
            }

            facts.push(self.part(&format!("Special {number}"), side.first, skill, skill_name));
            if self::number(self.now, effect) > 0 {
                facts.push(self.variable("… goes on for", effect, |_| "steps".to_owned()));
            }
        }

        let [gauge, limit] = side.gauge;
        BattleCard {
            title: "Fleet".to_owned(),
            meters: vec![Meter {
                fact: self.variable("Command gauge", gauge, |_| String::new()),
                limit: number(self.now, limit),
            }],
            facts,
            ..BattleCard::default()
        }
    }

    /// Describes a ship that takes part in the battle.
    fn vessel(&self, side: &Side, ship: usize) -> Option<BattleCard> {
        let situation = cell(self.now, ship, SITUATION);
        if situation == 0 {
            return None;
        }

        let kind = cell(self.now, ship, SHIP);
        let class = self.class_name(ship);
        let is_lost = situation == 2;
        let other = if side.first == 0 { &ENEMY } else { &PLAYER };
        let target = usize::try_from(number(self.now, other.target)).unwrap_or_default();
        let name = (side.first == 0).then(|| self.own_name(ship, kind));

        let meter = |name: &str, [now, limit]: [u16; 2]| Meter {
            fact: self.part(name, ship, now, |_| String::new()),
            limit: cell(self.now, ship, limit),
        };
        let mut facts = vec![
            self.part("Commander", ship, side.commander, |person| match person {
                ..=0 => String::new(),
                _ if side.first == 0 => self.named(Table::Character, person),
                _ => {
                    let names = &self.describer.session.phrasing.translations;
                    names.commander(person).unwrap_or_default().to_owned()
                }
            }),
            self.part("Row", ship, ROW, |row| {
                named(&["front", "middle", "rear"], row)
            }),
        ];
        facts.extend(VALUES.map(|(name, column)| self.part(name, ship, column, |_| String::new())));
        if side.first == 0 {
            facts.push(self.part("Fatigue", ship, FATIGUE, |_| String::new()));
        }

        let fighters = cell(self.now, ship, FIGHTERS);
        if fighters > 0 {
            let [_, most] = FIGHTER_COUNTS;
            let most = cell(self.now, ship, most);
            let fighters = self.named(Table::Cv, fighters);
            facts.push(self.part("Fighters", ship, FIGHTER_COUNTS[0], |_| {
                format!("of {most} {fighters}")
            }));
        }

        let title = name.flatten();
        Some(BattleCard {
            subtitle: match (is_lost, target + side.first == ship) {
                (true, _) => "lost".to_owned(),
                (false, true) => match &title {
                    Some(_) => format!("{class} · targeted"),
                    None => "targeted".to_owned(),
                },
                (false, false) => title.as_ref().map(|_| class.clone()).unwrap_or_default(),
            },
            title: title.unwrap_or(class),
            is_lost,
            meters: vec![meter("Durability", HEALTH), meter("Crew", CREW)],
            facts,
            weapons: self.weapons(ship),
            ..BattleCard::default()
        })
    }

    fn class_name(&self, ship: usize) -> String {
        match cell(self.now, ship, SHIP) {
            0 => "On foot".to_owned(),
            kind => self.named(Table::Ship, kind),
        }
    }

    /// Returns the name that the player gave a ship, by its number in the fleet.
    fn own_name(&self, ship: usize, kind: i32) -> Option<String> {
        let data = &self.describer.session.data;
        let order = i32::try_from(ship + 1).ok()?;
        let mut ships =
            (0..perihelion_game::SHIP_COUNT).filter_map(|record| self.now.world.ship(data, record));
        let ship = ships.find(|ship| ship.order == order && ship.kind == kind)?;
        ship.name
    }

    fn weapons(&self, ship: usize) -> Vec<Weapon> {
        let party = self.now.world.table(Table::Party);
        let row = i32::try_from(ship).unwrap_or_default();

        WEAPONS
            .iter()
            .filter_map(|weapon| {
                let kind = cell(self.now, ship, *weapon);
                let start = column_of(self.now, *weapon);
                let [strength, range, reaches] = WEAPON_PARTS.map(|part| {
                    let column = i32::try_from(start + part).unwrap_or_default();
                    i32::from(party.get(row, column))
                });

                (kind > 0).then(|| Weapon {
                    name: self.named(Table::Weapon, kind),
                    strength,
                    range,
                    reaches: reaches == 1,
                })
            })
            .collect()
    }

    // How the enemy decides

    fn tactics(&self) -> BattleCard {
        let kind = number(self.now, KIND);
        let kinds = self.variable("Kind", KIND, |kind| {
            match kind {
                20001 => "flees",
                20004 => "Panfilov",
                192 => "sends fighters, and dodges a full gauge",
                20000.. => "does nothing",
                0 => "never makes a plan",
                _ => "makes plans",
            }
            .to_owned()
        });
        let mut card = BattleCard {
            title: "Tactics".to_owned(),
            facts: vec![
                kinds,
                self.variable("Decides in", NEXT_DECISION, |_| "steps".to_owned()),
            ],
            ..BattleCard::default()
        };
        if matches!(kind, 0 | 192 | 20000..) {
            return card;
        }

        let cases = |weight: i32| match weight {
            ..=0 => "never".to_owned(),
            1 | 2 => format!("in {weight} of 3 cases"),
            _ => "always".to_owned(),
        };
        card.facts.extend([
            self.variable("Plan", PLAN, |plan| self.plan_name(plan)),
            self.variable("Wants distance", WANTED_DISTANCE, |distance| {
                match distance {
                    0 => "as close as it can",
                    LENGTH.. => "as far away as it can",
                    _ => "",
                }
                .to_owned()
            }),
            self.variable("Dodges barrages", DODGE_WEIGHT, cases),
            self.variable("Fires at fighters", ANTI_AIR_WEIGHT, cases),
        ]);
        card.meters = vec![Meter {
            fact: self.variable("Patience", PATIENCE_LEFT, |_| String::new()),
            limit: PATIENCE,
        }];
        card.waits = waits(self.now);
        card.odds = odds(self.now);
        card
    }

    fn plan_name(&self, plan: i32) -> String {
        const PLANS: [&str; 8] = [
            "none yet",
            "barrage",
            "normal fire",
            "fighters",
            "dodge",
            "anti-air fire",
            "special",
            "melee",
        ];

        let name = named(&PLANS, plan);
        match (plan, planned_skill(self.now)) {
            (6, Some(skill)) => format!("{name}: {}", skill_name(skill)),
            _ => name,
        }
    }

    // Melee

    fn melee(&self, side: &Side) -> BattleCard {
        let MeleeSide {
            crew,
            order,
            action,
            gauge,
            leaders,
        } = side.melee;
        let mut facts = vec![
            self.variable("Crew", crew, |_| String::new()),
            self.variable("Does", action, melee_order),
            self.variable("Ordered", order, melee_order),
        ];

        for (name, [person, stars]) in ["Leader", "Second"].into_iter().zip(leaders) {
            if number(self.now, person) <= 0 {
                continue;
            }
            facts.push(self.variable(name, person, |person| self.named(Table::Character, person)));
            facts.push(self.variable("… can still act", stars, |_| "times".to_owned()));
        }

        BattleCard {
            title: "Melee".to_owned(),
            meters: vec![Meter {
                fact: self.variable("Special gauge", gauge, |_| String::new()),
                limit: number(self.now, MELEE_LIMIT),
            }],
            facts,
            ..BattleCard::default()
        }
    }

    /// Says how the enemy fights in a melee, if there can be one.
    fn melee_tactics(&self) -> Option<BattleCard> {
        let is_melee = number(self.now, MODE) == 1;
        if number(self.now, CANNOT_BOARD) != 0 && !is_melee {
            return None;
        }

        let routines = ROUTINES.map(|(name, id)| self.variable(name, id, melee_routine));
        let mut facts = Vec::from(routines);
        facts.push(self.variable("Avoids", AVOIDED, |order| match order {
            0 => "nothing".to_owned(),
            _ => melee_order(order),
        }));

        Some(BattleCard {
            title: "Tactics in a melee".to_owned(),
            facts,
            ..BattleCard::default()
        })
    }
}

const FIGHTER_STATES: [&str; 8] = [
    "on board",
    "launching",
    "on their way",
    "in a dogfight",
    "attacking ships",
    "returning",
    "landing",
    "none to launch",
];

/// Says what the view from close by is about, if that is known.
fn event(game: &Game) -> Option<String> {
    const KIND: u16 = 760;
    const ACTOR: u16 = 618;
    const FIRE_KIND: u16 = 895;

    let is_enemy = number(game, ACTOR) >= 5;
    let actor = if is_enemy { ENEMY.title } else { PLAYER.title };
    let text = match (number(game, KIND), number(game, FIRE_KIND)) {
        (0, 1) => format!("{actor} fires a barrage"),
        (0, _) => format!("{actor} fires"),
        (1, _) => format!("The shots of {} arrive", actor.to_lowercase()),
        (3, _) => "A ship sinks".to_owned(),
        (4, _) => format!("{actor} tries to leave"),
        (5, _) => format!("{actor} uses a special"),
        _ => return None,
    };
    Some(text)
}

/// Returns the value of a script variable.
fn number(game: &Game, id: u16) -> i32 {
    let variable = game.script.variables.get(usize::from(id));
    variable.map_or(0, |variable| variable.value.into())
}

/// Returns the column that a constant stands for.
fn column_of(game: &Game, constant: u16) -> usize {
    usize::try_from(number(game, constant)).unwrap_or_default()
}

fn cell(game: &Game, ship: usize, column: u16) -> i32 {
    let row = i32::try_from(ship).unwrap_or_default();
    let party = game.world.table(Table::Party);
    party.get(row, number(game, column)).into()
}

fn told(value: i32, tell: impl Fn(i32) -> String) -> Worth {
    Worth {
        value: Some(value),
        text: tell(value),
    }
}

fn named(names: &[&str], value: i32) -> String {
    let index = usize::try_from(value).ok();
    let name = index.and_then(|index| names.get(index));
    name.copied().unwrap_or_default().to_owned()
}

fn command_name(command: i32) -> String {
    match command {
        ..=0 => "nothing".to_owned(),
        _ => named(&COMMANDS, command - 1),
    }
}

fn melee_order(order: i32) -> String {
    named(
        &[
            "nothing",
            "Leader",
            "Slash",
            "Shoot",
            "Retreat",
            "special attack: Commander",
            "special attack: Death Blow",
            "special attack: Marksman",
        ],
        order,
    )
}

fn melee_routine(routine: i32) -> String {
    named(
        &[
            "one of all orders, at random",
            "what beats the player's order",
            "the same as the player",
            "what loses to the player's order",
            "Leader, Shoot, Slash in turn",
            "anything, at random",
            "Leader, Slash, Shoot in turn",
            "often its special attack",
            "often a retreat",
            "anything, at random and without a pause",
        ],
        routine,
    )
}

/// Says what a skill does as a special command. Each has five levels.
fn skill_name(skill: i32) -> String {
    const FIRST: i32 = 71;
    const EFFECTS: [&str; 16] = [
        "",
        "ends the other side's specials",
        "repairs ships",
        "repairs ships, more",
        "Last Roar",
        "brings a lost ship back",
        "more critical hits",
        "better aim",
        "better evasion",
        "stronger armour",
        "stronger fighters",
        "hits all rows like the front row",
        "",
        "",
        "",
        "special shot",
    ];

    if skill < FIRST {
        return String::new();
    }
    named(&EFFECTS, (skill - FIRST) / 5)
}

fn distance(game: &Game) -> i32 {
    LENGTH - number(game, PLAYER.place) - number(game, ENEMY.place)
}

fn field(game: &Game) -> Field {
    let position = |side: &Side| {
        let from_left = |place: i32| {
            if side.first == 0 {
                place
            } else {
                LENGTH - place
            }
        };
        let is_out = matches!(number(game, side.fighters), 1..=6);
        Position {
            place: from_left(number(game, side.place)),
            radar: number(game, side.radar),
            fighters: is_out.then(|| from_left(number(game, side.fighter_place))),
        }
    };

    Field {
        length: LENGTH,
        fleets: [&PLAYER, &ENEMY].map(position),
    }
}

/// Returns the skill of the special command that the enemy plans.
fn planned_skill(game: &Game) -> Option<i32> {
    let special = usize::try_from(number(game, STAGE) - 7).ok()?;
    let column = SKILLS.get(special)?;
    Some(cell(game, ENEMY.first, *column))
}

fn skill_part(game: &Game, skill: i32, column: u16) -> i32 {
    let skills = game.world.table(Table::Skill);
    skills.get(skill, number(game, column)).into()
}

/// Lists what the enemy waits for before it does what it plans.
fn waits(game: &Game) -> Vec<Wait> {
    let gauge = number(game, ENEMY.gauge[0]);
    let stage = number(game, STAGE);
    let wait = |text: &str, holds: bool| Wait {
        text: text.to_owned(),
        holds,
    };
    let power = |needed: i32| wait(&format!("A gauge of {needed}"), gauge >= needed);
    let reach = wait(
        "Enough of its weapons reach, as of its last decision",
        number(game, REACHES) == 1,
    );

    match number(game, PLAN) {
        1 => vec![power(6000), reach],
        2 if stage == 1 => vec![power(6000), reach],
        2 => vec![power(3000), reach],
        3 => vec![power(3001)],
        4 => match stage {
            0 => vec![power(3000)],
            1 => vec![wait(
                "The player's last command is a barrage, melee, or anti-air fire",
                number(game, PLAYER_ACTED) < 10,
            )],
            _ => vec![power(6000)],
        },
        5 => vec![
            power(3000),
            wait(
                "An anti-air weapon reaches, as of its last decision",
                number(game, REACHES) == 1,
            ),
        ],
        6 => {
            let Some(skill) = planned_skill(game) else {
                return Vec::new();
            };

            let cost = skill_part(game, skill, COST) * 100;
            let mut waits = vec![power(cost + 1)];
            match skill {
                76..=80 => waits.push(wait(
                    "One of the player's specials goes on",
                    PLAYER.effects.iter().any(|id| number(game, *id) != 0),
                )),
                81..=90 => {
                    let is_damaged = |ship| {
                        let [now, most] = HEALTH.map(|column| cell(game, ship, column));
                        cell(game, ship, SITUATION) == 1 && now != most
                    };
                    let mut fleet = ENEMY.first..ENEMY.first + FLEET_SIZE;
                    waits.push(wait("One of its ships is damaged", fleet.any(is_damaged)));
                }
                96..=100 => {
                    let mut fleet = ENEMY.first..ENEMY.first + FLEET_SIZE;
                    let is_lost = |ship| cell(game, ship, SITUATION) == 2;
                    waits.push(wait("One of its ships is lost", fleet.any(is_lost)));
                }
                146 => waits.push(reach),
                _ => {}
            }
            waits
        }
        7 => vec![
            power(6000),
            wait(
                "The fleets are close enough for a melee",
                distance(game) < MELEE_RANGE,
            ),
        ],
        _ => Vec::new(),
    }
}

/// Works out how likely each plan is, as the script does it when the enemy makes one.
fn odds(game: &Game) -> Vec<Odds> {
    const WEIGHTS: [(&str, u16); 5] = [
        ("Barrage", 1059),
        ("Normal fire", 1060),
        ("Fighters", 1061),
        ("Special", 1652),
        ("Melee", 1662),
    ];

    let is_set = |id: u16| number(game, id) == 1;
    let has_special = SKILLS.iter().any(|column| {
        let skill = cell(game, ENEMY.first, *column);
        skill_part(game, skill, SKILL_KIND) >= 2
    });
    let [boards, waits] = MELEE_CHANCES.map(|id| number(game, id));

    let no_guns = (!is_set(HAS_GUNS)).then_some("no weapons for it");
    let obstacles = [
        no_guns,
        no_guns,
        (number(game, ENEMY.fighters) != 0).then_some("none on board"),
        (!has_special).then_some("none known"),
        (boards < waits).then_some("too few people"),
    ];
    let fire = if is_set(FIRES_MORE) { 2 } else { 0 };
    let launch = if is_set(LAUNCHES_MORE) { 2 } else { 0 };
    let extra = [fire, fire, launch, 0, 0];

    let weights: [i32; 5] = std::array::from_fn(|plan| match obstacles[plan] {
        Some(_) => 0,
        None => number(game, WEIGHTS[plan].1) + extra[plan],
    });
    let total: i32 = weights.iter().sum();
    let mut start = 0;

    (0..WEIGHTS.len())
        .map(|plan| {
            let share = start..start + weights[plan];
            start = share.end;
            Odds {
                plan: WEIGHTS[plan].0,
                weight: weights[plan],
                // The script takes a random number below 100, and what is left of it by the total.
                percent: (0..100)
                    .filter(|random| total > 0 && share.contains(&(random % total)))
                    .count(),
                obstacle: obstacles[plan],
            }
        })
        .collect()
}
