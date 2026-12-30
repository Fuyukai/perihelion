use perihelion_script::Table;
use serde::{Deserialize, Serialize};

use crate::arrays::long;
use crate::{
    Button, Buttons, Choice, Face, GameData, Input, Inquiry, POST_COUNT, Wheel, World,
    button::hit,
    inquiry::Answers,
    naming::STEADY,
    scroller::{Scroller, Track},
    sorting::sort,
    sounds::{Reply, Sounds},
};

/// The file that says where the buttons are, and the part of it with the answers to a question.
const HIT_MAP: &str = "A000";
const ANSWERS: Answers = Answers {
    file: HIT_MAP,
    layer: 1,
    yes: 1,
};
/// Where the list is on the screen.
const TOP: i32 = 32;
const BOTTOM: i32 = 0x80;
const ROW_HEIGHT: i32 = 24;
/// Rows that the list has at least, and that fit on the screen.
const FEWEST_ROWS: usize = 4;
/// The most people that the list can have.
const MOST_PEOPLE: usize = 0x94;
/// The post of the player, which nobody else can have.
const CAPTAIN: usize = 0;
/// How many values the list can be sorted by, besides the names.
const VALUE_COUNT: usize = 11;
/// Numbers of the variables with the columns of these values, and of the order of the names.
const VALUES: [usize; VALUE_COUNT] = [330, 429, 340, 335, 331, 339, 326, 306, 322, 317, 313];
const NAME_ORDER: usize = 310;
/// Position of the level among the values, and the highest one.
const LEVEL: usize = 5;
const HIGHEST_LEVEL: i32 = 99;

/// What a post is for, and the value of a person that matters in it.
const DUTIES: [Duty; POST_COUNT] = {
    const FIELDS: [usize; POST_COUNT] = [
        0, 0, 1, 1, 2, 2, 2, 3, 3, 3, 1, 1, 4, 4, 4, 4, 4, 4, 5, 5, 5, 6, 6, 6, 6, 7, 7, 7, 8, 8,
        8, 8, 8, 9, 9,
    ];

    let mut duties = [Duty { field: 0, value: 0 }; POST_COUNT];
    let mut post = 0;
    while post < POST_COUNT {
        let field = FIELDS[post];
        // The level is among the values, but no post needs it.
        let value = if field < LEVEL { field } else { field + 1 };
        duties[post] = Duty { field, value };
        post += 1;
    }
    duties
};

/// What somebody with a post does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Duty {
    /// The field that they work in, of which there are ten.
    pub field: usize,
    /// Position of the value that matters for it.
    pub value: usize,
}

/// Somebody who can have a post.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub struct Candidate {
    /// The row in the table of characters.
    pub person: i32,
    /// Number of the picture of them.
    pub portrait: i32,
    pub sex: i32,
    pub years: i32,
    pub class: i32,
    pub team: i32,
    /// Their special skills, where zero stands for none.
    pub skills: [i32; 3],
    /// What they are good at, and their level among that.
    pub values: [i32; VALUE_COUNT],
    /// The experience that they need for the next level.
    pub needed: i32,
}

impl Candidate {
    /// Reads what the tables say about somebody, if they are among the player's people.
    fn read(data: &GameData, world: &World, person: i32) -> Option<Self> {
        const HAS_JOINED: usize = 307;
        const CURVE: usize = 1533;
        const EXPERIENCE: usize = 336;

        let cell = |column: usize| world.cell(data, Table::Character, person, column);
        if cell(HAS_JOINED) != 1 {
            return None;
        }

        let mut values = VALUES.map(cell);
        values[LEVEL] += 1;
        let next = i32::from(world.table(Table::Exp).get(cell(CURVE), values[LEVEL]));

        Some(Self {
            person,
            portrait: portrait(data, world, person),
            sex: cell(324),
            years: cell(321),
            class: cell(312),
            team: cell(318),
            skills: [304, 308, 309].map(cell),
            values,
            needed: if values[LEVEL] == HIGHEST_LEVEL {
                0
            } else {
                next - cell(EXPERIENCE)
            },
        })
    }
}

fn portrait(data: &GameData, world: &World, person: i32) -> i32 {
    const PORTRAIT: usize = 315;

    world.cell(data, Table::Character, person, PORTRAIT)
}

/// What the scene asks the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrewQuestion {
    /// Whether to accept who has which post.
    Accept,
    /// Whether to take everybody's post away.
    ClearAll,
    /// Whether to leave everything as it was.
    Abandon,
}

/// The buttons on the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names say everything")]
pub struct CrewButtons {
    pub assign: Button,
    /// Moves the chart to the next group of posts.
    pub jump: Button,
    pub sort: Button,
    pub clear_all: Button,
    pub clear: Button,
    pub back: Button,
    pub done: Button,
}

impl CrewButtons {
    const NEW: Self = {
        let button = Button {
            face: Face::Ready,
            age: STEADY,
        };

        Self {
            assign: button,
            jump: button,
            sort: button,
            clear_all: button,
            clear: button,
            back: button,
            done: button,
        }
    };

    /// Moves on by one step, and lets the buttons show what they can do.
    fn settle(&mut self, can_assign: bool, can_jump: bool) {
        let face = |works: bool| if works { Face::Ready } else { Face::Off };

        for (button, face) in [
            (&mut self.assign, face(can_assign)),
            (&mut self.jump, face(can_jump)),
            (&mut self.sort, Face::Ready),
            (&mut self.clear_all, Face::Ready),
            (&mut self.clear, Face::Ready),
            (&mut self.back, Face::Ready),
            (&mut self.done, Face::Ready),
        ] {
            button.show(face, STEADY);
        }
    }
}

/// The menu with everything that the list can be sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortMenu {
    /// Whether it is open.
    pub is_open: bool,
    /// Passes since it was opened or closed, if it ever was.
    pub age: Option<u32>,
}

/// What the screens show of all this, which is how everything was at the end of the pass before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewLabels {
    /// The buttons.
    pub buttons: CrewButtons,
    /// The menu.
    pub menu: SortMenu,
    /// Position of the value that the list is sorted by, unless that is the name.
    pub key: Option<usize>,
    /// What the upper screen says about somebody.
    pub profile: Option<Profile>,
}

/// A row of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewRow {
    /// Who is in it, unless the row is empty.
    pub person: Option<i32>,
    /// The position of the value that the list is sorted by, and the value, unless that is the name.
    pub value: Option<(usize, i32)>,
    /// Whether the player has chosen it.
    pub is_selected: bool,
    /// Whether the person has a post.
    pub is_assigned: bool,
}

/// The chart of all posts, which is higher than the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostChart {
    /// How far it has moved.
    pub position: i32,
    /// Where it moves to.
    pub target: i32,
    /// Height at which the player holds the knob.
    held_at: Option<i32>,
    /// Where the lower screen showed it last.
    shown: i32,
}

impl PostChart {
    /// How far it can move, and how far its knob can.
    const LENGTH: i32 = 0x41f;
    const SPAN: i32 = 0x68;

    /// Returns how far the knob is from the upper end of its bar.
    pub const fn knob(&self) -> i32 {
        self.position * Self::SPAN / Self::LENGTH
    }

    /// Tells whether the player holds the knob.
    pub const fn is_dragged(&self) -> bool {
        self.held_at.is_some()
    }

    /// Tells whether the player turns the wheel over the chart, and not over the list.
    fn is_under(wheel: Wheel) -> bool {
        const RIGHT: i32 = 0x8e;

        wheel.at[0] < RIGHT
    }

    /// Moves the chart as the player drags its knob, touches the bar, or turns the wheel.
    fn scroll(&mut self, input: Input) {
        const BAR_TOP: i32 = 0x28;
        const BAR_BOTTOM: i32 = 0xa8;
        const GRIP: i32 = 24;
        const KNOB_CENTRE: i32 = 12;
        const SLACK: i32 = 2;

        let on_bar =
            |[x, y]: &[i32; 2]| (5..0x14).contains(x) && (BAR_TOP + 1..BAR_BOTTOM).contains(y);

        match (self.held_at, input.touch) {
            (Some(last), Some([_, y])) => {
                self.pull(y - last);
                self.held_at = Some(y);
            }
            (Some(_), None) => self.held_at = None,
            (None, touch) => {
                if let Some([_, y]) = touch.filter(on_bar) {
                    let knob = BAR_TOP + self.knob();
                    let is_on_knob = |[_, tap]: [i32; 2]| (1..GRIP).contains(&(tap - knob));
                    if input.tap.is_some_and(is_on_knob) {
                        self.held_at = Some(y);
                    } else {
                        self.pull(y - knob - KNOB_CENTRE);
                    }
                }
            }
        }

        if Self::is_under(input.wheel) {
            self.target += input.wheel.rows * ROW_HEIGHT;
        }
        self.target = self.target.clamp(-SLACK, Self::LENGTH + SLACK);
        self.position += (self.target - self.position) >> 1;
        self.position = self.position.clamp(0, Self::LENGTH);
    }

    /// Moves the target as far as the knob moves.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn pull(&mut self, distance: i32) {
        let distance = (distance * Self::LENGTH) as f32 / Self::SPAN as f32;
        self.target = (self.target as f32 + distance) as i32;
    }
}

/// What there is to say about somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Who that is, unless the chosen post is empty.
    pub candidate: Option<Candidate>,
    /// The post that they have.
    pub post: Option<usize>,
    /// What the chosen post is for.
    pub duty: Duty,
}

/// How good somebody else would be in the chosen post.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comparison {
    /// What the post is for.
    pub duty: Duty,
    /// The value of the person who has the post.
    pub current: i32,
    /// The value of the chosen person.
    pub offered: i32,
}

/// Whom the upper screen describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Subject {
    /// The chosen person in the list.
    Selected,
    /// Whoever has the chosen post.
    Holder,
}

/// The screen on which the player gives people their posts (CHREDIT).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrewEditor {
    /// The player's people, in the order of the list.
    pub people: Vec<Candidate>,
    /// Position of the value that the list is sorted by, unless that is the name.
    pub key: Option<usize>,
    /// Position of the chosen person.
    pub selected: usize,
    /// The same as of the last time that the player could choose one.
    offered: Option<usize>,
    /// The rows that are in view.
    pub rows: Vec<CrewRow>,
    /// How far the list has moved.
    pub scroller: Scroller,
    /// The chosen post.
    pub post: usize,
    /// How far the chart has moved.
    pub chart: PostChart,
    /// The group of posts to which the chart jumped last.
    pub group: usize,
    /// Whom the upper screen describes.
    pub subject: Subject,
    /// Position of the person who has the chosen post, as of when the player chose it.
    holder: Option<usize>,
    /// What there is to say about them.
    pub profile: Option<Profile>,
    /// Number of the large picture on the upper screen, once there is one.
    pub portrait: Option<i32>,
    /// Pictures of the upper screen until the large picture changes, if it is going to.
    pub countdown: u32,
    /// How the chosen person compares with whoever has the post.
    pub comparison: Option<Comparison>,
    /// Numbers of the pictures on the chart.
    #[serde(with = "long")]
    pub faces: [Option<i32>; POST_COUNT],
    /// Steps of the light around each post so far, which only moves while the post is chosen.
    #[serde(with = "long")]
    pub glow: [u32; POST_COUNT],
    /// The menu with everything that the list can be sorted by.
    pub menu: SortMenu,
    /// What the screens show of all this.
    pub labels: CrewLabels,
    /// The buttons.
    pub buttons: CrewButtons,
    /// A question to the player.
    pub inquiry: Option<Inquiry<CrewQuestion>>,
    /// Passes so far.
    pub passes: u32,
    /// Who had which post at first.
    #[serde(with = "long")]
    backup: [i32; POST_COUNT],
    /// Whether the player has accepted the changes.
    is_accepted: bool,
}

impl CrewEditor {
    /// Opens the scene.
    pub(crate) fn open(data: &GameData, world: &World) -> Self {
        let buttons = CrewButtons::NEW;
        let menu = SortMenu {
            is_open: false,
            age: None,
        };
        let people = read_people(data, world, None);
        let hidden = people.len().saturating_sub(FEWEST_ROWS);
        let track = Track {
            length: i32::try_from(hidden).unwrap_or_default() * ROW_HEIGHT,
            span: 72,
            grip: 24,
            top: TOP,
            bottom: BOTTOM,
            step: 2,
            row: ROW_HEIGHT,
        };

        Self {
            people,
            key: None,
            selected: 0,
            offered: None,
            rows: Vec::new(),
            scroller: Scroller::new(track, 0),
            post: CAPTAIN + 1,
            chart: PostChart::default(),
            group: 0,
            subject: Subject::Selected,
            holder: None,
            profile: None,
            portrait: None,
            countdown: 1,
            comparison: None,
            faces: [None; POST_COUNT],
            glow: [0; POST_COUNT],
            menu,
            labels: CrewLabels {
                buttons,
                menu,
                key: None,
                profile: None,
            },
            buttons,
            inquiry: None,
            passes: 0,
            backup: world.crew,
            is_accepted: false,
        }
    }

    /// Gives everybody back the post that they had, unless the player has accepted the changes.
    pub(crate) const fn close(&self, world: &mut World) {
        if !self.is_accepted {
            world.crew = self.backup;
        }
    }

    /// Notes that the player accepts the changes.
    pub(crate) const fn accept(&mut self) {
        self.is_accepted = true;
    }

    /// Tells whether nothing changes until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        self.inquiry.is_none_or(|inquiry| inquiry.is_still())
    }

    /// Lists what the player can do, and with the chosen post only.
    pub(crate) fn choices(&self, world: &World) -> Vec<Choice> {
        let people = self.people.iter().map(|candidate| candidate.person);
        let assignments = people
            .filter(|person| ![world.crew[CAPTAIN], world.crew[self.post]].contains(person))
            .filter_map(|person| Some(Choice::Assign(u16::try_from(person).ok()?, self.post)));

        let mut choices: Vec<_> = assignments.collect();
        choices.extend((CAPTAIN + 1..POST_COUNT).filter_map(|post| {
            self.position(world.crew[post])?;
            Some(Choice::Relieve(post))
        }));
        choices.extend([Choice::Clear, Choice::Done, Choice::Back]);
        choices
    }

    /// Returns where somebody is in the list.
    fn position(&self, person: i32) -> Option<usize> {
        self.people
            .iter()
            .position(|candidate| candidate.person == person)
    }

    /// Goes through one pass of the main loop, and returns what the player does, if it lasts.
    ///
    /// Buttons on the screen only work while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        world: &mut World,
        input: Input,
        is_open: bool,
        lower: bool,
    ) -> Option<Choice> {
        self.labels = CrewLabels {
            buttons: self.buttons,
            menu: self.menu,
            key: self.key,
            profile: self.profile,
        };
        self.passes += 1;
        self.menu.age = self.menu.age.map(|age| age + 1);

        let crew = world.crew;
        let tap = input.tap.filter(|_| is_open);
        self.choose_post(data, world, tap, input.widens_touch);
        if lower {
            self.comparison = Some(self.compare(world));
        }

        let mut touched = tap.map_or(0, |tap| hit(data, HIT_MAP, 0, tap));
        if input.pressed.any(Buttons::L.with(Buttons::R)) {
            touched = JUMP;
        }
        let mut choice = self.press(world, touched, input);

        if self.inquiry.is_none() {
            let has_replaced = matches!(choice, Some(Choice::Assign(..)));
            // Somebody who loses the post to somebody else seems to have it until the next pass.
            let is_assigned = |person: i32| {
                world.crew.contains(&person) || has_replaced && crew.contains(&person)
            };
            self.browse(input, is_assigned, &mut world.sounds);
            self.choose_key(touched, &mut world.sounds);
        } else {
            let touch = input.touch.filter(|_| is_open);
            choice = choice.or(self.ask(data, world, touch));
        }

        if self.inquiry.is_none() && !self.menu.is_open && !self.scroller.is_dragged() {
            self.chart.scroll(input);
        }

        if lower {
            self.chart.shown = self.chart.position;
            self.glow[self.post] += 1;
            self.faces = world
                .crew
                .map(|person| (person != 0).then(|| portrait(data, world, person)));
        } else {
            self.describe(world);
        }
        if self.key != self.labels.key {
            self.people = read_people(data, world, self.key);
        }
        choice
    }

    /// Lets the player choose a post on the chart, by its whole row if `is_wide`.
    fn choose_post(
        &mut self,
        data: &GameData,
        world: &mut World,
        tap: Option<[i32; 2]>,
        is_wide: bool,
    ) {
        const TOP: i32 = 0x25;
        const BOTTOM: i32 = 0xa4;

        let is_idle = self.inquiry.is_none() && !self.menu.is_open;
        let Some([x, y]) = tap.filter(|[_, y]| is_idle && (TOP..BOTTOM).contains(y)) else {
            return;
        };
        let point = [x, y - 0x20 + self.chart.shown];
        let find = if is_wide { post_in_row } else { post_at };
        let Some(post) = find(data, point) else {
            return;
        };
        if post == self.post && self.subject == Subject::Holder {
            return;
        }

        world.sounds.reply(Reply::Press);
        self.countdown = 1;
        self.subject = Subject::Holder;
        self.post = post;
        match world.crew[post] {
            0 => self.holder = None,
            person => self.holder = self.position(person).or(self.holder),
        }
    }

    fn compare(&self, world: &World) -> Comparison {
        let duty = DUTIES[self.post];
        let value = |position: Option<usize>| {
            let candidate = position.and_then(|position| self.people.get(position));
            candidate.map_or(0, |candidate| candidate.values[duty.value])
        };

        Comparison {
            duty,
            current: value(self.position(world.crew[self.post])),
            offered: value(self.offered),
        }
    }

    /// Lets the player use the buttons, and returns what that does to the crew.
    fn press(&mut self, world: &mut World, touched: u8, input: Input) -> Option<Choice> {
        const ASSIGN: u8 = 1;
        const SORT: u8 = 3;
        const CLEAR_ALL: u8 = 4;
        const CLEAR: u8 = 5;
        const BACK: u8 = 6;
        const DONE: u8 = 7;

        let selected = self.people.get(self.selected);
        let selected = selected
            .map(|candidate| candidate.person)
            .filter(|person| *person != world.crew[CAPTAIN]);
        self.buttons.settle(selected.is_some(), !self.menu.is_open);
        if self.inquiry.is_some() {
            return None;
        }

        match touched {
            ASSIGN => {
                let person = selected?;
                self.buttons.assign.press();
                self.assign(world, person, self.post);
                world.sounds.reply(Reply::Choose);
                return Some(Choice::Assign(u16::try_from(person).ok()?, self.post));
            }
            JUMP if !self.menu.is_open => {
                self.buttons.jump.press();
                self.jump(input.held.any(Buttons::L));
                world.sounds.reply(Reply::Return);
            }
            SORT => {
                self.buttons.sort.press();
                self.toggle_menu();
                world.sounds.reply(Reply::Press);
            }
            CLEAR_ALL => {
                self.buttons.clear_all.press();
                self.open_inquiry(CrewQuestion::ClearAll, &mut world.sounds);
            }
            CLEAR => {
                self.buttons.clear.press();
                if world.crew[self.post] == 0 {
                    return None;
                }
                world.sounds.reply(Reply::Press);
                self.position(world.crew[self.post])?;
                self.relieve(world, self.post);
                return Some(Choice::Relieve(self.post));
            }
            BACK => {
                self.buttons.back.press();
                self.open_inquiry(CrewQuestion::Abandon, &mut world.sounds);
            }
            DONE => {
                self.buttons.done.press();
                self.open_inquiry(CrewQuestion::Accept, &mut world.sounds);
            }
            _ => {}
        }
        None
    }

    fn open_inquiry(&mut self, question: CrewQuestion, sounds: &mut Sounds) {
        self.inquiry = Some(Inquiry::new(question, true));
        sounds.reply(Reply::Press);
    }

    /// Gives somebody a post, instead of the one that they have.
    pub(crate) fn assign(&mut self, world: &mut World, person: i32, post: usize) {
        if let Some(old) = world.crew.iter_mut().find(|holder| **holder == person) {
            *old = 0;
        }
        world.crew[post] = person;

        self.countdown = 1;
        self.subject = Subject::Selected;
        self.holder = None;
    }

    /// Takes the post away from whoever has it.
    pub(crate) const fn relieve(&mut self, world: &mut World, post: usize) {
        world.crew[post] = 0;
        self.countdown = 1;
        self.holder = None;
    }

    /// Takes everybody's post away, except for that of the captain.
    pub(crate) fn clear(&mut self, world: &mut World) {
        world.crew[CAPTAIN + 1..].fill(0);
        self.countdown = 1;
        self.holder = None;
    }

    /// Moves the chart to the next group of posts, or to the one before.
    const fn jump(&mut self, goes_back: bool) {
        const GROUPS: [i32; 9] = [0, 137, 249, 408, 521, 633, 745, 881, 992];

        let step = if goes_back { GROUPS.len() - 1 } else { 1 };
        self.group = (self.group + step) % GROUPS.len();
        self.chart.target = GROUPS[self.group];
    }

    /// Opens the menu for sorting the list, or closes it.
    const fn toggle_menu(&mut self) {
        self.menu = SortMenu {
            is_open: !self.menu.is_open,
            age: Some(0),
        };
        if self.menu.is_open {
            self.scroller.reset();
            self.subject = Subject::Selected;
            self.holder = None;
        }
        self.selected = 0;
        self.countdown = 1;
    }

    /// Lets the player look through the list, and choose somebody in it.
    fn browse(&mut self, input: Input, is_assigned: impl Fn(i32) -> bool, sounds: &mut Sounds) {
        let wheel = if PostChart::is_under(input.wheel) {
            Wheel::default()
        } else {
            input.wheel
        };
        self.scroller.scroll(Input {
            touch: input.touch.filter(|_| !self.chart.is_dragged()),
            wheel,
            ..input
        });
        self.rows = self.visible_rows(is_assigned);

        let row = input
            .tap
            .filter(|[x, y]| (0x99..0xe8).contains(x) && (TOP + 1..BOTTOM).contains(y))
            .and_then(|[_, y]| {
                usize::try_from((self.scroller.position - TOP + y) / ROW_HEIGHT).ok()
            })
            .filter(|row| *row < self.people.len());
        if let Some(row) = row
            && (row != self.selected || self.subject == Subject::Holder)
        {
            sounds.reply(Reply::Press);
            self.countdown = 1;
            self.subject = Subject::Selected;
            self.holder = None;
            self.selected = row;
        }
        self.offered = Some(self.selected);
    }

    fn visible_rows(&self, is_assigned: impl Fn(i32) -> bool) -> Vec<CrewRow> {
        let count = self.people.len().max(FEWEST_ROWS);
        let first = (self.scroller.position / ROW_HEIGHT) as usize;
        let visible = if self.scroller.is_fixed() {
            FEWEST_ROWS
        } else {
            FEWEST_ROWS + 1
        };

        (first..first + visible)
            .map(|row| row % count)
            .map(|row| {
                let candidate = self.people.get(row);
                CrewRow {
                    person: candidate.map(|candidate| candidate.person),
                    value: candidate
                        .zip(self.key)
                        .map(|(candidate, key)| (key, candidate.values[key])),
                    is_selected: row == self.selected,
                    is_assigned: candidate.is_some_and(|candidate| is_assigned(candidate.person)),
                }
            })
            .collect()
    }

    /// Lets the player choose what the list is sorted by, while the menu is open.
    fn choose_key(&mut self, touched: u8, sounds: &mut Sounds) {
        const FIRST_KEY: u8 = 10;

        let number = touched.checked_sub(FIRST_KEY).map(usize::from);
        let Some(number) = number.filter(|_| self.menu.is_open) else {
            return;
        };

        let key = number.checked_sub(1);
        if self.key != key {
            self.key = key;
            self.selected = 0;
            self.scroller.reset();
            sounds.reply(Reply::Press);
        }
        self.subject = Subject::Selected;
        self.holder = None;
        self.countdown = 2;
    }

    /// Lets a question appear or disappear, and returns what the player does with a yes.
    fn ask(
        &mut self,
        data: &GameData,
        world: &mut World,
        touch: Option<[i32; 2]>,
    ) -> Option<Choice> {
        let inquiry = self.inquiry.as_mut()?;
        if inquiry.answer.is_some() {
            if inquiry.dismiss().is_some() {
                self.inquiry = None;
            }
            return None;
        }

        let says_yes = inquiry.ask(data, ANSWERS, touch, &mut world.sounds)?;
        if !says_yes {
            return None;
        }
        Some(match inquiry.question {
            CrewQuestion::Accept => {
                self.accept();
                Choice::Done
            }
            CrewQuestion::ClearAll => {
                self.clear(world);
                Choice::Clear
            }
            CrewQuestion::Abandon => Choice::Back,
        })
    }

    /// Lets the upper screen describe somebody, and changes the large picture when it is time.
    fn describe(&mut self, world: &World) {
        let position = match self.subject {
            Subject::Selected => self.offered,
            Subject::Holder => self.holder,
        };
        let candidate = position
            .and_then(|position| self.people.get(position))
            .copied();
        let post = candidate.and_then(|candidate| {
            let mut holders = world.crew.iter();
            holders.position(|holder| *holder == candidate.person)
        });
        self.profile = Some(Profile {
            candidate,
            post,
            duty: DUTIES[self.post],
        });

        if self.countdown == 1 {
            self.portrait = Some(candidate.map_or(0, |candidate| candidate.portrait));
        }
        self.countdown = self.countdown.saturating_sub(1);
    }
}

/// The part of the screen that moves the chart.
const JUMP: u8 = 2;

/// Returns the post whose area on the chart has a point in it.
fn post_at(data: &GameData, point: [i32; 2]) -> Option<usize> {
    let part = hit(data, "ASCR000", 0, point);

    usize::from(part).checked_sub(1)
}

/// Returns the post whose row on the chart has a point in it.
///
/// A row starts above the area of its post, and has the picture of a person at its left.
fn post_in_row(data: &GameData, [x, y]: [i32; 2]) -> Option<usize> {
    /// Where rows start, to the right of the bar that scrolls the chart.
    const LEFT: i32 = 0x14;
    /// Where the areas of all posts have started.
    const AREA_LEFT: i32 = 0x38;
    /// How far an area is below the start of its row, which is also the gap between two areas.
    const LOWERED: i32 = 8;

    if x < LEFT {
        return None;
    }
    let x = x.max(AREA_LEFT);

    post_at(data, [x, y]).or_else(|| post_at(data, [x, y + LOWERED]))
}

/// Lists everybody whom the player has, in an order.
fn read_people(data: &GameData, world: &World, key: Option<usize>) -> Vec<Candidate> {
    /// Size of what the original sorts.
    const SIZE: usize = 8;

    let count = world.table(Table::Character).rows().min(MOST_PEOPLE);
    let rank = |person: i32| {
        let cell = |column: usize| world.cell(data, Table::Character, person, column);
        key.map_or_else(|| cell(NAME_ORDER), |key| -cell(VALUES[key]))
    };
    let mut people: Vec<_> = (0..)
        .take(count)
        .map(|person| (rank(person), person))
        .collect();
    sort::<SIZE, _>(&mut people);

    people
        .into_iter()
        .filter_map(|(_, person)| Candidate::read(data, world, person))
        .collect()
}
