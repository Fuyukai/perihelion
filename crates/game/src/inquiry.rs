use crate::{
    GameData,
    button::hit,
    sounds::{Reply, Sounds},
};

/// A question that slides over the lower screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inquiry<Question> {
    /// What it asks.
    pub question: Question,
    /// Whether the player can say no. Otherwise it only tells them something.
    pub is_open: bool,
    /// What the player said.
    pub answer: Option<bool>,
    /// Passes since it is on its way out.
    pub leaving: Option<u32>,
    /// How far it is to the right of its place on the screen.
    pub offset: i32,
    /// Whether any of it shows.
    pub is_visible: bool,
    /// How far it is from its place.
    pub slide: f32,
}

impl<Question> Inquiry<Question> {
    /// Creates a question that is still beside the screen.
    pub(crate) const fn new(question: Question, is_open: bool) -> Self {
        const AWAY: f32 = 256.0;

        Self {
            question,
            is_open,
            answer: None,
            leaving: None,
            offset: 0,
            is_visible: false,
            slide: AWAY,
        }
    }

    /// Lets the question appear, and returns what the player says once it is there.
    ///
    /// The buttons for both answers are in a layer of a file with the parts of the screen.
    pub(crate) fn ask(
        &mut self,
        data: &GameData,
        (hit_map, layer): (&str, usize),
        point: Option<[i32; 2]>,
        sounds: &mut Sounds,
    ) -> Option<bool> {
        const SHARE: f32 = 0.1;
        const YES: u8 = 1;
        const NO: u8 = 2;

        self.slide -= SHARE * self.slide;
        self.offset = self.slide as i32;
        self.is_visible = true;
        if self.offset != 0 {
            return None;
        }

        let says_yes = match point.map(|point| hit(data, hit_map, layer, point)) {
            Some(YES) => true,
            Some(NO) => false,
            _ => return None,
        };
        sounds.reply(if says_yes {
            Reply::Choose
        } else {
            Reply::Press
        });
        self.answer = Some(says_yes);
        self.slide = 1.0;
        self.answer
    }

    /// Lets the question disappear, and returns the answer once it has.
    pub(crate) fn dismiss(&mut self) -> Option<bool> {
        const AWAY: f32 = 255.0;
        const SHARE: f32 = 0.25;

        if self.slide >= AWAY {
            self.is_visible = false;
            return self.answer;
        }

        self.slide = (self.slide + SHARE * self.slide).min(AWAY);
        let offset = self.slide as i32;
        let goes_left = self.is_open && self.answer == Some(true);
        self.offset = if goes_left { -offset } else { offset };
        self.leaving = Some(self.leaving.map_or(0, |passes| passes + 1));
        None
    }

    /// Tells whether it waits for an answer.
    pub(crate) fn is_still(&self) -> bool {
        self.answer.is_none() && self.slide < 1.0
    }
}
