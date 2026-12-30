use std::fmt::{self, Display, Formatter};

use perihelion_script::ScriptState;
use serde::{Deserialize, Serialize};

use crate::{Button, Buttons, Choice, Face, GameData, Input, World, button::hit, sounds::Reply};

/// What the help is about, in its own order, and how many articles there are about each.
const TOPICS: [(&str, usize); 14] = [
    ("Char Skills", 15),
    ("Spec Skills", 31),
    ("Wpn Skills", 10),
    ("Module Type", 43),
    ("FTR Skills", 11),
    ("Ship Types", 7),
    ("Ship Skills", 18),
    ("Ship Bldg", 11),
    ("AS Battle", 13),
    ("AA Bat/Ftr", 6),
    ("Melee", 9),
    ("Spaceports", 13),
    ("Normal Nav", 5),
    ("PlanetEvnts", 6),
];
const ROW_HEIGHT: i32 = 24;
/// How many rows of a list are in view.
const IN_VIEW: i32 = 5;
/// How visible the list is at most.
const FULL: i32 = 31;
/// How many rows there are on the plane with the articles.
const ROW_COUNT: usize = 8;

/// An article in the help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Article {
    /// What it is about, by position.
    pub topic: usize,
    /// Its position among those about the same.
    pub position: usize,
}

impl Article {
    /// Finds an article by its number among all of them.
    fn from_number(number: usize) -> Option<Self> {
        let mut position = number;
        for (topic, (_, count)) in TOPICS.into_iter().enumerate() {
            if position < count {
                return Some(Self { topic, position });
            }
            position -= count;
        }

        None
    }

    /// Returns its number among all articles.
    pub fn number(self) -> usize {
        let before = TOPICS[..self.topic].iter();
        before.map(|(_, count)| count).sum::<usize>() + self.position
    }

    /// Returns the script group with its text, and where in the group it starts.
    pub fn script(self) -> (u16, usize) {
        /// Each group has the same number of articles, after a segment of its own.
        const GROUPS: [u16; 7] = [0x23f, 0x24e, 0x2f0, 0x26c, 0x28e, 0x2ba, 0xe4];
        const GROUP_SIZE: usize = 30;

        let number = self.number();
        (GROUPS[number / GROUP_SIZE], number % GROUP_SIZE + 1)
    }

    /// Tells whether the player may read it already.
    fn is_known(self, data: &GameData, script: &ScriptState) -> bool {
        let variable = data.variables.find(&format!("PS_HG_{}", self.number() + 1));
        variable.is_some_and(|id| script.variables[usize::from(id)].value != 0)
    }
}

impl Display for Article {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", TOPICS[self.topic].0, self.position + 1)
    }
}

/// A list that moves by whole rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpList {
    /// The first row in view, once the list has stopped.
    pub first: i32,
    /// How far the list has moved.
    pub position: i32,
}

impl HelpList {
    const fn is_still(self) -> bool {
        (self.first * ROW_HEIGHT - self.position) >> 1 == 0
    }

    /// Moves the list closer to its first row, of a number of rows.
    fn scroll(&mut self, count: usize) {
        self.first = self.first.clamp(0, last_first(count));
        self.position += (self.first * ROW_HEIGHT - self.position) >> 1;
    }

    /// Returns how far below the top of the screen a row is, if it is in view.
    fn height(self, row: i32) -> Option<i32> {
        const TOP: i32 = 32;
        const VISIBLE: std::ops::Range<i32> = 8..176;

        let height = TOP + row * ROW_HEIGHT - self.position;
        VISIBLE.contains(&height).then_some(height)
    }
}

/// Returns the last row that can be the first in view.
fn last_first(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX) - IN_VIEW
}

/// Where the player was in the help.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpPlace {
    /// The topic about which the player has read something.
    pub topic: usize,
    /// The list of topics.
    pub topics: HelpList,
    /// The list of articles.
    pub articles: HelpList,
    /// Whether the help opens there.
    pub is_kept: bool,
}

/// What the lower screen does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HelpStage {
    /// It lists the topics, or hides them once one is chosen.
    Topics,
    /// It is about to list the articles.
    Opening,
    /// It lists the articles.
    Articles,
    /// It hides the articles.
    Closing,
    /// The player has chosen an article.
    Done,
}

/// How something in a list looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HelpLook {
    /// The player can choose it.
    Ready,
    /// The player has chosen it.
    Chosen,
    /// The player does not know it yet.
    Unknown,
}

/// The name of a topic in front of everything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpSign {
    /// Its position.
    pub topic: usize,
    /// How it looks.
    pub look: HelpLook,
    /// Where it is.
    pub at: [i32; 2],
    /// Passes of the lower screen since it was put there.
    pub age: u32,
}

/// The name of an article.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpLabel {
    /// The article.
    pub article: Article,
    /// How it looks.
    pub look: HelpLook,
    /// Passes since it began to look like that.
    pub age: u32,
}

/// A name that the original is about to write, and the row for it.
///
/// It cannot be changed before it is written completely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Draft {
    label: HelpLabel,
    row: usize,
}

impl Draft {
    const fn is_done(&self) -> bool {
        let duration = match self.label.look {
            HelpLook::Chosen => 12,
            HelpLook::Ready | HelpLook::Unknown => 2,
        };
        self.label.age >= duration
    }
}

/// The buttons on the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpButtons {
    /// Moves the list up by a row.
    pub up: Button,
    /// Moves the list down by a row.
    pub down: Button,
    /// Leaves the help.
    pub exit: Button,
    /// Goes back to the topics.
    pub back: Button,
}

/// The help (HELPG).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpScreen {
    /// What the lower screen does.
    pub stage: HelpStage,
    /// Whether the player knows an article about each topic.
    pub topics: Vec<bool>,
    /// The chosen topic.
    pub topic: Option<usize>,
    /// Whether the player knows each of the articles about it.
    pub articles: Vec<bool>,
    /// The list of topics.
    pub topic_list: HelpList,
    /// The list of articles.
    pub article_list: HelpList,
    /// How visible the names of topics are, up to 31.
    pub fade: i32,
    /// The topics in view.
    pub signs: Vec<HelpSign>,
    /// What stands in each row of the plane with the articles.
    pub rows: [Option<HelpLabel>; ROW_COUNT],
    drafts: Vec<Option<Draft>>,
    /// The buttons.
    pub buttons: HelpButtons,
    /// Passes so far.
    pub passes: u32,
    /// Passes for which the player holds a direction key.
    key_age: u32,
}

impl HelpScreen {
    /// Opens the help, at the topics or where the player has left it for an article.
    pub(crate) fn open(data: &GameData, world: &World, script: &ScriptState) -> Self {
        let button = Button {
            face: Face::Ready,
            age: u32::MAX,
        };
        let topics = (0..TOPICS.len()).map(|topic| known(data, script, topic).contains(&true));
        let place = Some(world.help).filter(|place| place.is_kept);

        Self {
            stage: match place {
                Some(_) => HelpStage::Opening,
                None => HelpStage::Topics,
            },
            topics: topics.collect(),
            topic: place.map(|place| place.topic),
            articles: Vec::new(),
            topic_list: place.unwrap_or_default().topics,
            article_list: place.unwrap_or_default().articles,
            fade: FULL,
            signs: Vec::new(),
            rows: [None; ROW_COUNT],
            drafts: Vec::new(),
            buttons: HelpButtons {
                up: button,
                down: button,
                exit: button,
                back: button,
            },
            passes: 0,
            key_age: 0,
        }
    }

    /// Returns where the player is.
    pub(crate) fn place(&self) -> HelpPlace {
        HelpPlace {
            topic: self.topic.unwrap_or_default(),
            topics: self.topic_list,
            articles: self.article_list,
            is_kept: false,
        }
    }

    /// Tells whether nothing changes any more until the player does something.
    pub(crate) fn is_still(&self) -> bool {
        match self.stage {
            HelpStage::Topics => {
                self.topic.is_none() && self.fade == FULL && self.topic_list.is_still()
            }
            HelpStage::Articles => self.fade == FULL && self.article_list.is_still(),
            HelpStage::Opening | HelpStage::Closing => false,
            HelpStage::Done => true,
        }
    }

    /// Lists what the player can do.
    pub(crate) fn choices(data: &GameData, script: &ScriptState) -> Vec<Choice> {
        let articles = (0..).map_while(Article::from_number);
        let known = articles.filter(|article| article.is_known(data, script));
        known.map(Choice::Explain).chain([Choice::Back]).collect()
    }

    /// Goes to an article.
    pub(crate) fn turn_to(&mut self, article: Article) {
        if self.topic != Some(article.topic) {
            self.topic = Some(article.topic);
            self.article_list = HelpList::default();
        }
    }

    /// Goes through one pass of the main loop, and returns what the player does, and how that
    /// sounds.
    ///
    /// The lower screen only reacts to touches while `is_open`.
    pub(crate) fn pass(
        &mut self,
        data: &GameData,
        script: &ScriptState,
        input: Input,
        is_open: bool,
        lower: bool,
    ) -> (Option<Choice>, Option<Reply>) {
        const ROWS: std::ops::RangeInclusive<u8> = 1..=5;
        const HEADER: u8 = 30;

        self.passes += 1;
        for sign in &mut self.signs {
            sign.age += u32::from(lower);
        }
        for draft in self.drafts.iter_mut().flatten() {
            draft.label.age += 1;
        }

        let tap = input.tap.filter(|_| is_open);
        let touched = tap.map_or(0, |tap| hit(data, "H000", 0, tap));
        let row = Some(touched).filter(|number| ROWS.contains(number));
        let row = row.map(|number| i32::from(number - ROWS.start()));

        let rows = input.wheel.rows + self.key_rows(input.held);
        self.turn(rows);
        let (mut choice, mut reply) = self.press(touched);
        if self.stage == HelpStage::Opening {
            self.stage = HelpStage::Articles;
            self.articles = known(data, script, self.topic.unwrap_or_default());
            self.drafts = vec![None; self.articles.len()];
        }

        match self.stage {
            HelpStage::Topics => reply = self.list_topics(row).or(reply),
            HelpStage::Articles => {
                let is_header = touched == HEADER;
                if let Some(article) = self.list_articles(row, is_header) {
                    self.stage = HelpStage::Done;
                    choice = Some(Choice::Explain(article));
                    reply = Some(Reply::Press);
                }
                if is_header {
                    self.stage = HelpStage::Closing;
                    reply = Some(Reply::Return);
                }
            }
            HelpStage::Closing => self.hide_articles(),
            HelpStage::Opening | HelpStage::Done => {}
        }
        self.write();

        (choice, reply)
    }

    /// Returns by how many rows the direction keys move the list just now. They do nothing in the
    /// original.
    fn key_rows(&mut self, held: Buttons) -> i32 {
        const BEFORE_REPEAT: u32 = 24;
        const REPEAT: u32 = 6;

        let way = i32::from(held.any(Buttons::DOWN)) - i32::from(held.any(Buttons::UP));
        if way == 0 {
            self.key_age = 0;
            return 0;
        }

        let age = self.key_age;
        self.key_age += 1;
        if age == 0 || age >= BEFORE_REPEAT && age.is_multiple_of(REPEAT) {
            way
        } else {
            0
        }
    }

    /// Moves the list that shows by some rows.
    fn turn(&mut self, rows: i32) {
        let (list, count) = match self.stage {
            HelpStage::Topics => (&mut self.topic_list, self.topics.len()),
            HelpStage::Articles => (&mut self.article_list, self.articles.len()),
            HelpStage::Opening | HelpStage::Closing | HelpStage::Done => return,
        };

        list.first = (list.first + rows).clamp(0, last_first(count));
    }

    /// Presses the buttons.
    fn press(&mut self, touched: u8) -> (Option<Choice>, Option<Reply>) {
        const UP: u8 = 10;
        const DOWN: u8 = 20;
        const EXIT: u8 = 40;
        const BACK: u8 = 60;
        const STEADY: u32 = 5;
        const STEADY_BACK: u32 = 2;

        let (list, count) = match self.stage {
            HelpStage::Topics => (&mut self.topic_list, self.topics.len()),
            _ => (&mut self.article_list, self.articles.len()),
        };
        let mut choice = None;
        let mut reply = None;

        for (button, number, can_move, step) in [
            (&mut self.buttons.up, UP, list.first > 0, -1),
            (
                &mut self.buttons.down,
                DOWN,
                list.first < last_first(count),
                1,
            ),
        ] {
            match (touched == number, can_move) {
                (true, true) => {
                    button.press();
                    list.first += step;
                    reply = Some(Reply::Choose);
                }
                (true, false) => button.wait(),
                (false, true) => button.show(Face::Ready, STEADY),
                (false, false) => button.show(Face::Off, STEADY),
            }
        }

        if touched == EXIT {
            self.buttons.exit.press();
            choice = Some(Choice::Back);
            reply = Some(Reply::Decide);
        } else {
            self.buttons.exit.show(Face::Ready, STEADY);
        }

        let back = &mut self.buttons.back;
        match (self.stage, touched) {
            (HelpStage::Articles, BACK) => {
                back.press();
                self.stage = HelpStage::Closing;
                reply = Some(Reply::Return);
            }
            (HelpStage::Articles, _) => back.show(Face::Ready, STEADY_BACK),
            _ => back.show(Face::Off, STEADY_BACK),
        }

        (choice, reply)
    }

    /// Lists the topics, of which the player can choose one in a row.
    fn list_topics(&mut self, touched: Option<i32>) -> Option<Reply> {
        const COLUMN: i32 = 136;

        self.topic_list.scroll(self.topics.len());
        let touched = touched.map(|row| self.topic_list.first + row);
        let mut reply = None;
        self.signs.clear();

        for ((topic, is_known), row) in self.topics.iter().enumerate().zip(0..) {
            let Some(height) = self.topic_list.height(row).filter(|height| *height > 8) else {
                continue;
            };

            let is_chosen = *is_known && touched == Some(row) && self.topic.is_none();
            let look = match (is_chosen, is_known) {
                (true, _) => HelpLook::Chosen,
                (_, true) => HelpLook::Ready,
                (_, false) => HelpLook::Unknown,
            };
            if is_chosen {
                self.topic = Some(topic);
                reply = Some(Reply::Press);
            }
            self.signs.push(HelpSign {
                topic,
                look,
                at: [COLUMN, height],
                age: 0,
            });
        }

        if self.topic.is_none() {
            self.fade = (self.fade + 1).min(FULL);
            return reply;
        }
        self.fade = (self.fade - 1).max(0);
        if self.fade == 0 {
            self.article_list = HelpList::default();
            self.stage = HelpStage::Opening;
        }

        reply
    }

    /// Lists the articles, and returns the one that the player chooses in a row.
    fn list_articles(&mut self, touched: Option<i32>, is_header: bool) -> Option<Article> {
        const HEADER: [i32; 2] = [8, 32];

        self.fade = (self.fade + 1).min(FULL);
        self.article_list.scroll(self.articles.len());

        let topic = self.topic.unwrap_or_default();
        self.signs = vec![HelpSign {
            topic,
            look: if is_header {
                HelpLook::Chosen
            } else {
                HelpLook::Ready
            },
            at: HEADER,
            age: 0,
        }];

        let list = self.article_list;
        let touched = touched.map(|row| list.first + row);
        let mut chosen = None;
        for ((position, is_known), row) in self.articles.iter().enumerate().zip(0..) {
            let draft = &mut self.drafts[position];
            if list.height(row).is_none() {
                *draft = None;
                continue;
            }

            let article = Article { topic, position };
            let look = match (is_known, touched == Some(row)) {
                (true, true) => HelpLook::Chosen,
                (true, false) => HelpLook::Ready,
                (false, _) => HelpLook::Unknown,
            };
            if look == HelpLook::Chosen {
                chosen = Some(article);
            }
            if look == HelpLook::Chosen || draft.is_none_or(|draft| draft.is_done()) {
                let place = usize::try_from(row + 1 - list.position / ROW_HEIGHT);
                *draft = Some(Draft {
                    label: HelpLabel {
                        article,
                        look,
                        age: 0,
                    },
                    row: place.unwrap_or_default(),
                });
            }
        }

        chosen
    }

    /// Hides the articles, and then goes back to the topics.
    fn hide_articles(&mut self) {
        self.fade = (self.fade - 1).max(0);
        if self.fade == 0 {
            self.stage = HelpStage::Topics;
            self.topic = None;
            self.rows = [None; ROW_COUNT];
            self.drafts.clear();
        }
    }

    /// Writes the names of articles into their rows.
    fn write(&mut self) {
        for draft in self
            .drafts
            .iter()
            .flatten()
            .filter(|draft| !draft.is_done())
        {
            if let Some(row) = self.rows.get_mut(draft.row) {
                *row = Some(draft.label);
            }
        }
    }
}

/// Tells for each article about a topic whether the player may read it already.
fn known(data: &GameData, script: &ScriptState, topic: usize) -> Vec<bool> {
    let positions = 0..TOPICS[topic].1;
    positions
        .map(|position| Article { topic, position }.is_known(data, script))
        .collect()
}
