use eframe::egui::{Event, InputState, Key};

/// What has to be typed.
const LETTERS: [Key; 10] = [
    Key::P,
    Key::E,
    Key::R,
    Key::I,
    Key::H,
    Key::E,
    Key::L,
    Key::I,
    Key::O,
    Key::N,
];

/// A word that opens something hidden once the player types it.
#[derive(Debug, Default)]
pub struct Password {
    /// How many of its letters have been typed so far.
    typed: usize,
}

impl Password {
    /// Follows what the player types, and tells whether that has just completed the word.
    pub fn go_on(&mut self, input: &InputState) -> bool {
        let mut is_complete = false;
        for event in &input.events {
            if let Event::Key {
                key,
                pressed: true,
                repeat: false,
                ..
            } = event
            {
                is_complete |= self.take(*key);
            }
        }

        is_complete
    }

    /// Takes in the next letter.
    fn take(&mut self, key: Key) -> bool {
        if LETTERS[self.typed] != key {
            self.typed = 0;
        }
        if LETTERS[self.typed] == key {
            self.typed += 1;
        }

        let is_complete = self.typed == LETTERS.len();
        self.typed %= LETTERS.len();
        is_complete
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completes(word: &str) -> usize {
        let mut password = Password::default();
        let keys = word.chars().filter_map(|c| Key::from_name(&c.to_string()));
        keys.filter(|key| password.take(*key)).count()
    }

    #[test]
    fn opens_after_a_typo() {
        assert_eq!(completes("PERIHELION"), 1);
        assert_eq!(completes("PEPERIHELION"), 1);
        assert_eq!(completes("PERIHELIOPERIHELION"), 1);
        assert_eq!(completes("PERIHELIXON"), 0);
        assert_eq!(completes("PERIHELIONPERIHELION"), 2);
    }
}
