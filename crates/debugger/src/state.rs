//! What the page shows of the state of the game.

mod battle;

use std::collections::BTreeMap;

use perihelion_game::{DataTable, Game, SHIP_COUNT, Ship, credits};
use perihelion_script::{Operand, Table, Variable, VariableKind, table_behind};
use serde::{Deserialize, Serialize};

use crate::{
    Session, Target,
    quest::{CHAPTERS, Quest},
    source::{Blueprint, KINDS},
    view::{Describer, Link},
};

/// Entries of a list that the page gets at once.
const LIMIT: usize = 150;

/// Start of the names of variables in which scripts work something out.
pub(crate) const SCRATCH: &str = "VT_";

/// The posts on the flagship, in the order in which the game keeps them.
const POSTS: [(&str, &[&str]); 11] = [
    (
        "Bridge",
        &[
            "Captain",
            "First Officer",
            "Lead Operator",
            "Assistant Operator",
        ],
    ),
    (
        "Navigation",
        &["Chief Navigator", "Helmsman", "Chart Officer"],
    ),
    (
        "Fire control",
        &[
            "Artillery Chief",
            "Artillery Officer",
            "Handler",
            "Radar Chief",
            "Radar Operator",
        ],
    ),
    (
        "Engine",
        &["Chief Engineer", "Assistant Engineer", "Chief Responder"],
    ),
    (
        "Maintenance",
        &["Chief Mechanic", "Mechanic", "Assistant Mechanic"],
    ),
    (
        "Research",
        &["Chief Scientist", "Research Assistant", "Researcher"],
    ),
    (
        "Fighters",
        &[
            "Commander",
            "Squad 1 Chief",
            "Squad 2 Chief",
            "Squad 3 Chief",
        ],
    ),
    ("Sick bay", &["Chief Physician", "ICU Head", "Nurse"]),
    (
        "Management",
        &["Chief Accountant", "Accountant", "Supply Officer"],
    ),
    ("Galley", &["Head Chef", "Server"]),
    ("Security", &["Security Chief", "Security Officer"]),
];

/// Returns the name of a post by its number.
pub fn post_name(post: usize) -> &'static str {
    let mut names = POSTS.iter().flat_map(|(_, names)| *names);
    names.nth(post).copied().unwrap_or("nobody")
}

/// A question about the state of the game.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Question {
    /// Which part of it to show.
    part: Part,
    /// What to compare it with.
    since: Since,
    /// What the names of variables, rows, or columns have to contain.
    find: String,
    /// Number of the table to show.
    table: usize,
    /// Number of the kind of blueprints or quests to show.
    kind: usize,
    /// The row to show in full.
    row: usize,
    /// The column to show for every row.
    column: Option<usize>,
}

/// A part of the state.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Part {
    #[default]
    Changes,
    Player,
    Battle,
    Variables,
    Tables,
    Blueprints,
    Quests,
}

/// An earlier moment.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Since {
    /// Right before the step that is shown.
    #[default]
    Step,
    /// When the scene was entered.
    Scene,
    /// When the game started.
    Start,
    /// Before any step.
    Moment(usize),
}

/// A part of the state of the game, compared with an earlier moment.
#[derive(Debug, Serialize)]
pub struct State {
    /// The moment that it is compared with.
    since: Link,
    #[serde(flatten)]
    body: Body,
}

#[derive(Debug, Serialize)]
#[serde(tag = "part", rename_all = "snake_case")]
enum Body {
    Changes {
        groups: Vec<Group>,
    },
    Player {
        cards: Vec<Card>,
    },
    Battle {
        /// What is going on.
        lead: String,
        field: Option<battle::Field>,
        facts: Vec<Fact>,
        /// The player's fleet and the enemy's, while there is a battle.
        fleets: Vec<battle::Fleet>,
    },
    Variables {
        variables: Vec<Known>,
        total: usize,
    },
    Blueprints {
        kinds: Vec<&'static str>,
        kind: usize,
        blueprints: Vec<Blueprint>,
    },
    Quests {
        kinds: Vec<&'static str>,
        kind: usize,
        quests: Vec<Quest>,
    },
    Tables {
        tables: Vec<String>,
        table: usize,
        row: usize,
        rows: Vec<RowEntry>,
        /// The column whose value the rows show.
        column: Option<String>,
        title: String,
        cells: Vec<Cell>,
    },
}

/// Things of one kind that changed.
#[derive(Debug, Serialize)]
struct Group {
    title: &'static str,
    total: usize,
    facts: Vec<Fact>,
}

/// What belongs together, such as everything about a ship.
#[derive(Debug, Serialize)]
struct Card {
    title: String,
    subtitle: String,
    facts: Vec<Fact>,
}

/// A number, and what it stands for if that is known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Worth {
    value: Option<i32>,
    text: String,
}

/// Something with a value, and the one it had before if that was different.
#[derive(Debug, Serialize)]
struct Fact {
    name: String,
    now: Worth,
    was: Option<Worth>,
    /// What to change to give it another value, if that is possible.
    target: Option<Target>,
}

impl Fact {
    /// Lets the value be changed.
    fn at(self, target: Target) -> Self {
        Self {
            target: Some(target),
            ..self
        }
    }
}

/// A script variable, and where it was set.
#[derive(Debug, Serialize)]
struct Known {
    id: u16,
    kind: &'static str,
    #[serde(flatten)]
    fact: Fact,
    source: Link,
}

/// A row in the list of rows.
#[derive(Debug, Serialize)]
struct RowEntry {
    row: usize,
    name: String,
    changed: bool,
    /// Its value in the chosen column.
    value: Option<Worth>,
}

/// A cell of the chosen row.
#[derive(Debug, Serialize)]
struct Cell {
    column: usize,
    #[serde(flatten)]
    fact: Fact,
}

impl State {
    /// Answers a question about a session's current moment.
    ///
    /// Like the rest of the page, this shows the game as it is after the step.
    pub fn new(session: &Session, question: &Question) -> Self {
        let describer = Describer::new(session);
        let (at, text) = match question.since {
            Since::Step => (session.position, "before this step".to_owned()),
            Since::Scene => {
                let record = &session.history.records()[session.position];
                let text = format!("when {} {} began", record.visit + 1, record.scene);
                (session.visit_start(record.visit), text)
            }
            Since::Start => (0, "when the game started".to_owned()),
            Since::Moment(at) => {
                let at = at.min(session.history.now());
                let record = &session.history.records()[at];
                let text = format!("at the mark in {} {}", record.visit + 1, record.scene);
                (at, text)
            }
        };
        let then = if at == session.position {
            describer.before.clone()
        } else {
            session.history.game_at(&session.data, at)
        };

        let teller = Teller {
            describer: &describer,
            now: &describer.after,
            then: &then,
            find: question.find.trim().to_lowercase(),
        };
        Self {
            since: Link { at: Some(at), text },
            body: match question.part {
                Part::Changes => teller.changes(),
                Part::Player => teller.player(),
                Part::Battle => teller.battle(),
                Part::Variables => teller.variables(),
                Part::Tables => teller.tables(question),
                Part::Blueprints => teller.blueprints(question.kind),
                Part::Quests => teller.quests(question.kind),
            },
        }
    }
}

/// Puts the state into words.
pub(crate) struct Teller<'moment, 'session> {
    describer: &'moment Describer<'session>,
    now: &'moment Game,
    then: &'moment Game,
    /// What names have to contain, in small letters.
    find: String,
}

impl<'moment, 'session> Teller<'moment, 'session> {
    /// Describes a moment by itself.
    pub(crate) const fn new(describer: &'moment Describer<'session>) -> Self {
        Self {
            describer,
            now: &describer.after,
            then: &describer.before,
            find: String::new(),
        }
    }

    fn matches(&self, name: &str) -> bool {
        name.to_lowercase().contains(&self.find)
    }

    // Names

    /// Says what a value stands for, in something that holds rows of a table.
    fn worth(&self, value: i32, table: Option<Table>) -> Worth {
        let phrasing = &self.describer.session.phrasing;
        let name = table.and_then(|table| phrasing.row(table, value));

        Worth {
            value: Some(value),
            text: name.unwrap_or_default().to_owned(),
        }
    }

    /// Says what a value of a variable stands for, or of the column that a constant stands for.
    fn meaning(&self, value: i32, variable: Option<u16>, table: Option<Table>) -> Worth {
        let annotations = &self.describer.session.phrasing.annotations;
        let name = variable.and_then(|variable| annotations.value(variable, value));
        let Some(name) = name else {
            return self.worth(value, table);
        };

        Worth {
            value: Some(value),
            text: name.to_owned(),
        }
    }

    /// Tells whether a variable was asked for, by one of its names or by what is known about it.
    fn is_wanted(&self, name: &str, variable: Option<u16>) -> bool {
        let session = self.describer.session;
        let note = variable.and_then(|variable| session.note(variable));
        self.matches(name) || note.is_some_and(|note| self.matches(&note))
    }

    /// Returns the name of what a row describes, or its number.
    fn named(&self, table: Table, row: i32) -> String {
        let phrasing = &self.describer.session.phrasing;
        let name = phrasing.row(table, row);
        name.map_or_else(|| format!("{table:?} {row}"), str::to_owned)
    }

    /// Returns the name of a number that can be changed.
    pub(crate) fn target_name(&self, target: Target) -> String {
        match target {
            Target::Variable { id } => {
                let phrasing = &self.describer.session.phrasing;
                phrasing.operand(Operand::Variable(id))
            }
            Target::Cell { table, row, column } => {
                let table = Table::ALL[table.min(Table::ALL.len() - 1)];
                let place = self.place_name(table, row.into());
                format!("{place} · {}", self.column_name(table, column.into()))
            }
            Target::Post { post } => post_name(post).to_owned(),
            Target::Credits => "Credits".to_owned(),
        }
    }

    /// Returns the number of a row in a table, with its name if there is one.
    fn place_name(&self, table: Table, row: usize) -> String {
        let name = self.row_name(table, row);
        if name.is_empty() {
            return format!("{table:?} {row}");
        }
        format!("{table:?} {row} ({name})")
    }

    fn column_name(&self, table: Table, column: usize) -> String {
        let phrasing = &self.describer.session.phrasing;
        self.column_variable(table, column).map_or_else(
            || format!("column {column}"),
            |id| phrasing.operand(Operand::Variable(id)),
        )
    }

    /// Returns the constant that stands for a column.
    fn column_variable(&self, table: Table, column: usize) -> Option<u16> {
        let columns = &self.describer.session.phrasing.columns;
        columns.variable(table, i32::try_from(column).ok()?)
    }

    /// Returns the name of a row of a table, if there is one.
    ///
    /// The rows of the party are ships, and what they are changes.
    fn row_name(&self, table: Table, row: usize) -> String {
        const PLAYER: usize = 5;
        const FIRST_MUSTERED: usize = 10;

        let number = i32::try_from(row).unwrap_or(i32::MAX);
        if table != Table::Party {
            let phrasing = &self.describer.session.phrasing;
            return phrasing.row(table, number).unwrap_or_default().to_owned();
        }

        let kind = i32::from(self.now.world.table(table).get(number, 0));
        if kind == 0 {
            return String::new();
        }
        let side = match row {
            ..PLAYER => "ally",
            PLAYER..FIRST_MUSTERED => "enemy",
            _ => "own ship",
        };
        format!("{}, {side}", self.named(Table::Ship, kind))
    }

    // The player

    fn player(&self) -> Body {
        let mut cards = vec![self.progress()];
        cards.extend(self.ships());
        cards.extend(self.crew());

        for card in &mut cards {
            if !self.matches(&card.title) && !self.matches(&card.subtitle) {
                card.facts.retain(|fact| {
                    self.matches(&fact.name)
                        || self.matches(&fact.now.text)
                        || fact.was.as_ref().is_some_and(|was| self.matches(&was.text))
                });
            }
        }
        cards.retain(|card| !card.facts.is_empty());

        Body::Player { cards }
    }

    fn progress(&self) -> Card {
        let names = &self.describer.session.phrasing.variables;
        let games = [self.now, self.then];
        let id = |name: &str| names.find(name).unwrap_or_default();
        let value = |game: &Game, name: &str| {
            let id = id(name);
            let variable = game.script.variables.get(usize::from(id));
            variable.map_or(0, |variable| i32::from(variable.value))
        };
        let place = games.map(|game| {
            let place = value(game, "PS_SMAP_N");
            self.worth(place, Some(Table::MapS))
        });
        let credits = games.map(|game| self.worth(credits(&game.script), None));
        let fame = games.map(|game| self.worth(value(game, "PC_FAP"), None));
        let seconds = self.now.world.played.seconds();
        let [hours, minutes] = [seconds / 3600, seconds / 60 % 60];
        // Time always goes by, so it does not count as a change.
        let played = Fact {
            name: "Time played".to_owned(),
            now: words(format!("{hours}:{minutes:02}:{:02}", seconds % 60)),
            was: None,
            target: None,
        };
        let route = games.map(|game| {
            let route = &game.world.route;
            let places = route.nodes.iter().take(route.length);
            let places: Vec<_> = places
                .map(|place| self.named(Table::MapS, *place))
                .collect();
            words(places.join(" → "))
        });

        Card {
            title: "Progress".to_owned(),
            subtitle: String::new(),
            facts: vec![
                compared("Place", place).at(Target::Variable {
                    id: id("PS_SMAP_N"),
                }),
                compared("Route", route),
                compared("Credits", credits).at(Target::Credits),
                compared("Fame", fame).at(Target::Variable { id: id("PC_FAP") }),
                played,
            ],
        }
    }

    fn ships(&self) -> Vec<Card> {
        let data = &self.describer.session.data;

        (0..SHIP_COUNT)
            .filter_map(|record| {
                let [now, then] = [self.now, self.then].map(|game| game.world.ship(data, record));
                let ship = now.as_ref().or(then.as_ref())?;
                let name = ship.name.clone();
                let name = name.unwrap_or_else(|| self.named(Table::Ship, ship.kind));

                Some(Card {
                    title: format!("{name}, ship {}", record + 1),
                    subtitle: match (&now, &then) {
                        (None, _) => "gone".to_owned(),
                        (_, None) => "new".to_owned(),
                        _ => String::new(),
                    },
                    facts: self.fitting([now.as_ref(), then.as_ref()]),
                })
            })
            .collect()
    }

    /// Compares what a ship has with what it had.
    fn fitting(&self, ships: [Option<&Ship>; 2]) -> Vec<Fact> {
        let tell = |name: &str, tell: &dyn Fn(&Ship) -> String| {
            let texts = ships.map(|ship| words(ship.map(tell).unwrap_or_default()));
            compared(name, texts)
        };
        let list = |table: Table, rows: &[i32]| {
            let mut counts = BTreeMap::new();
            for row in rows.iter().filter(|row| **row > 0) {
                *counts.entry(*row).or_insert(0) += 1;
            }

            let names: Vec<_> = counts
                .into_iter()
                .map(|(row, count)| match count {
                    1 => self.named(table, row),
                    _ => format!("{} × {count}", self.named(table, row)),
                })
                .collect();
            names.join(", ")
        };

        vec![
            tell("Type", &|ship| self.named(Table::Ship, ship.kind)),
            tell("Fleet", &formation),
            tell("Weapons", &|ship| list(Table::Weapon, &ship.weapons)),
            tell("Fighters", &|ship| match ship.fighters {
                ..=0 => String::new(),
                kind => format!("{} × {}", self.named(Table::Cv, kind), ship.fighter_count),
            }),
            tell("Modules", &|ship| list(Table::Module, &ship.modules)),
        ]
    }

    fn crew(&self) -> Vec<Card> {
        let people = self.now.world.crew.iter().zip(&self.then.world.crew);
        let mut people = people.enumerate();

        POSTS
            .iter()
            .map(|(title, posts)| Card {
                title: (*title).to_owned(),
                subtitle: String::new(),
                facts: posts
                    .iter()
                    .zip(people.by_ref())
                    .map(|(name, (post, (now, was)))| {
                        let people = [*now, *was].map(|person| match person {
                            ..=0 => words(String::new()),
                            _ => self.worth(person, Some(Table::Character)),
                        });
                        compared(name, people).at(Target::Post { post })
                    })
                    .collect(),
            })
            .collect()
    }

    // Variables

    /// Lists the variables that scripts can change and whose name was asked for.
    fn matching(&self) -> impl Iterator<Item = (u16, String, [Variable; 2])> {
        let pairs = self.now.script.variables.iter();
        let phrasing = &self.describer.session.phrasing;
        (0..)
            .zip(pairs.zip(&self.then.script.variables))
            .filter(|(_, (now, _))| now.kind != VariableKind::Constant)
            .map(|(id, (now, was))| (id, phrasing.operand(Operand::Variable(id)), [*now, *was]))
            .filter(|(id, name, _)| self.is_wanted(name, Some(*id)) || self.find == id.to_string())
    }

    fn variables(&self) -> Body {
        let mut found: Vec<_> = self.matching().collect();
        found.sort_by(|left, right| left.1.cmp(&right.1));
        let total = found.len();

        let variables = found
            .into_iter()
            .take(LIMIT)
            .map(|(id, name, values)| Known {
                id,
                kind: match values[0].kind {
                    VariableKind::Number => "number",
                    VariableKind::Flag => "flag",
                    VariableKind::Raw => "any number",
                    VariableKind::Constant => "constant",
                    VariableKind::Random => "random",
                },
                source: self.describer.source(id),
                fact: self.variable_fact(id, name, values),
            })
            .collect();

        Body::Variables { variables, total }
    }

    fn variable_fact(&self, id: u16, name: String, values: [Variable; 2]) -> Fact {
        let table = self.original_name(id).and_then(table_behind);
        let values = values.map(|variable| self.meaning(variable.value.into(), Some(id), table));
        let target = Target::Variable { id };
        Fact {
            target: target.read(self.now).map(|_| target),
            ..compared(&name, values)
        }
    }

    /// Returns the developers' name for a variable, which says what it is for.
    fn original_name(&self, id: u16) -> Option<&str> {
        self.describer.session.phrasing.variables.get(id)
    }

    // Blueprints

    fn blueprints(&self, kind: usize) -> Body {
        let kind = kind.min(KINDS.len() - 1);
        let (_, table) = KINDS[kind];
        let mut blueprints = self.describer.session.blueprints(table, self.now);
        blueprints.retain(|blueprint| self.matches(&blueprint.name));

        Body::Blueprints {
            kinds: KINDS.map(|(name, _)| name).to_vec(),
            kind,
            blueprints,
        }
    }

    // Quests

    /// Shows the quests of one kind, or all of them for the first kind.
    fn quests(&self, kind: usize) -> Body {
        let kind = kind.min(CHAPTERS.len());
        let names = CHAPTERS.iter().map(|chapter| chapter.kind.as_str());
        let shown = match kind {
            0 => &CHAPTERS[..],
            _ => &CHAPTERS[kind - 1..kind],
        };

        Body::Quests {
            kinds: ["All"].into_iter().chain(names).collect(),
            kind,
            quests: shown
                .iter()
                .flat_map(|chapter| &chapter.quests)
                .filter(|quest| quest.texts().any(|text| self.matches(text)))
                .map(|quest| self.describer.session.quest(quest, self.now))
                .collect(),
        }
    }

    // Tables

    fn tables(&self, question: &Question) -> Body {
        let number = question.table.min(Table::ALL.len() - 1);
        let table = Table::ALL[number];
        let [now, was] = [self.now, self.then].map(|game| game.world.table(table));

        let rows: Vec<_> = (0..now.rows())
            .map(|row| (row, self.row_name(table, row)))
            .collect();
        let found: Vec<_> = rows
            .iter()
            .filter(|(row, name)| self.matches(name) || self.find == row.to_string())
            .cloned()
            .collect();
        let columns = (0..now.columns()).map(|column| (column, self.column_name(table, column)));
        let columns: Vec<_> = columns.collect();
        let fields: Vec<_> = columns
            .iter()
            .filter(|(column, name)| self.is_wanted(name, self.column_variable(table, *column)))
            .cloned()
            .collect();
        // A search is for rows or for columns, and leaves the others alone.
        let (rows, fields) = match (found.is_empty(), fields.is_empty()) {
            (false, true) => (found, columns),
            (true, false) => (rows, fields),
            _ => (found, fields),
        };

        let row = if rows.iter().any(|(row, _)| *row == question.row) {
            question.row
        } else {
            rows.first().map_or(0, |(row, _)| *row)
        };
        let column = question.column.filter(|column| *column < now.columns());
        let name = self.row_name(table, row);

        Body::Tables {
            tables: Table::ALL.map(|table| format!("{table:?}")).to_vec(),
            table: number,
            row,
            rows: rows
                .into_iter()
                .map(|(row, name)| RowEntry {
                    row,
                    name,
                    changed: now.row(row) != was.row(row),
                    value: column.map(|column| self.cell(table, now, [row, column])),
                })
                .collect(),
            column: column.map(|column| self.column_name(table, column)),
            title: if name.is_empty() {
                format!("{table:?} {row}")
            } else {
                format!("{table:?} {row}: {name}")
            },
            cells: fields
                .into_iter()
                .map(|(column, name)| Cell {
                    column,
                    fact: compared(
                        &name,
                        [now, was].map(|cells| self.cell(table, cells, [row, column])),
                    )
                    .at(cell_target(table, [row, column])),
                })
                .collect(),
        }
    }

    fn cell(&self, table: Table, cells: &DataTable, [row, column]: [usize; 2]) -> Worth {
        let value = cells.row(row).and_then(|cells| cells.get(column));
        let variable = self.column_variable(table, column);
        let behind = variable.and_then(|id| table_behind(self.original_name(id)?));
        self.meaning(value.copied().unwrap_or_default().into(), variable, behind)
    }

    // Changes

    fn changes(&self) -> Body {
        let mut own = Vec::new();
        if let Body::Player { cards } = self.player() {
            for card in cards {
                let changed = card.facts.into_iter().filter(|fact| fact.was.is_some());
                own.extend(changed.map(|fact| Fact {
                    name: format!("{} · {}", card.title, fact.name),
                    ..fact
                }));
            }
        }

        let changed = self
            .matching()
            .filter(|(_, _, [now, was])| now.value != was.value);
        let (scratch, variables): (Vec<_>, Vec<_>) = changed.partition(|(id, ..)| {
            let name = self.original_name(*id);
            name.is_some_and(|name| name.starts_with(SCRATCH))
        });
        let [scratch, variables] = [scratch, variables].map(|changed| {
            let facts = changed.into_iter();
            facts
                .map(|(id, name, values)| self.variable_fact(id, name, values))
                .collect()
        });

        let groups = [
            ("The player", own),
            ("Script variables", variables),
            ("Tables", self.changed_cells()),
            ("Working variables of scripts", scratch),
        ];
        let groups = groups.into_iter().filter(|(_, facts)| !facts.is_empty());

        Body::Changes {
            groups: groups
                .map(|(title, mut facts)| {
                    let total = facts.len();
                    facts.truncate(LIMIT);
                    Group {
                        title,
                        total,
                        facts,
                    }
                })
                .collect(),
        }
    }

    fn changed_cells(&self) -> Vec<Fact> {
        let mut facts = Vec::new();

        for table in Table::ALL {
            let [now, was] = [self.now, self.then].map(|game| game.world.table(table));
            if std::ptr::eq(now, was) {
                continue;
            }

            for row in (0..now.rows()).filter(|row| now.row(*row) != was.row(*row)) {
                let place = self.place_name(table, row);
                facts.extend(
                    (0..now.columns())
                        .map(|column| {
                            let values =
                                [now, was].map(|cells| self.cell(table, cells, [row, column]));
                            let name = self.column_name(table, column);
                            compared(&format!("{place} · {name}"), values)
                                .at(cell_target(table, [row, column]))
                        })
                        .filter(|fact| fact.was.is_some() && self.matches(&fact.name)),
                );
            }
        }

        facts
    }
}

/// Returns what to change for a cell of a table.
fn cell_target(table: Table, [row, column]: [usize; 2]) -> Target {
    let short = |number: usize| u16::try_from(number).unwrap_or(u16::MAX);

    Target::Cell {
        table: table as usize,
        row: short(row),
        column: short(column),
    }
}

/// Returns a value that is no number.
const fn words(text: String) -> Worth {
    Worth { value: None, text }
}

/// Compares a value with the one from before.
fn compared(name: &str, [now, was]: [Worth; 2]) -> Fact {
    Fact {
        name: name.to_owned(),
        was: (now != was).then_some(was),
        now,
        target: None,
    }
}

/// Says where a ship is in the formation.
fn formation(ship: &Ship) -> String {
    const DEPTHS: [&str; 3] = ["back", "centre", "front"];

    let depth = usize::try_from(ship.place % 3).unwrap_or_default();
    let line = ship.place / 3 + 1;
    match ship.order {
        0 => "not in the fleet".to_owned(),
        1 => format!("flagship, {} of line {line}", DEPTHS[depth]),
        order => format!("number {order}, {} of line {line}", DEPTHS[depth]),
    }
}
