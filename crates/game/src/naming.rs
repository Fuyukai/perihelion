use serde::{Deserialize, Serialize};

use crate::{
    Button, Face, GameData, Input, World,
    button::hit_small,
    dock::BLANK,
    input::Typed,
    sounds::{Reply, Sounds},
    world::SHIP_NAME_LENGTH,
};

/// Parts of the screen that the player can touch, by their numbers.
const ACCEPT: u8 = 1;
const BACK: u8 = 2;
const CLEAR: u8 = 3;
const FLIP: u8 = 4;
const ERASE: u8 = 9;
const SPACE: u8 = 10;
const FIRST_KEY: u8 = 11;
const LAST_KEY: u8 = 49;
/// Passes for which a button keeps its look at least, unless it is pressed.
pub(crate) const STEADY: u32 = 2;

/// Passes for which a key is lit after the one in which the player presses it.
const GLOW: u32 = 10;

/// What the player did while entering a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NamingWish {
    Accept,
    Back,
    Clear,
    Flip,
}

/// The keyboard with which the player names a ship.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Naming {
    /// The name so far, as character numbers.
    pub name: [u8; SHIP_NAME_LENGTH],
    /// Number of characters that the player has entered.
    pub length: usize,
    /// The button that accepts the name.
    pub accept: Button,
    /// The button that goes back.
    pub back: Button,
    /// The button that clears the name.
    pub clear: Button,
    /// The button that turns the page on the upper screen.
    pub flip: Button,
    /// The key that is still lit, by its number, and the passes since the player pressed it.
    pub key: Option<(usize, u32)>,
    /// Where the next character goes, unless there is no room for one.
    pub cursor: Option<Cursor>,
}

/// The sign for where the next character goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    /// Number of characters before it.
    pub place: usize,
    /// Pictures of the lower screen since it appeared.
    pub age: u32,
}

impl Default for Naming {
    fn default() -> Self {
        let button = Button {
            face: Face::Ready,
            age: 0,
        };

        Self {
            name: [BLANK; SHIP_NAME_LENGTH],
            length: 0,
            accept: button,
            back: button,
            clear: button,
            flip: button,
            key: None,
            cursor: None,
        }
    }
}

impl Naming {
    /// Shows the keyboard as if the player had not touched it.
    pub(crate) fn release(&mut self) {
        *self = Self {
            name: self.name,
            length: self.length,
            ..Self::default()
        };
    }

    /// Removes everything that the player has entered.
    pub(crate) const fn erase_all(&mut self) {
        self.name = [BLANK; SHIP_NAME_LENGTH];
        self.length = 0;
    }

    /// Returns the lowest number of two digits that is not the name of a ship, as a name.
    pub(crate) fn free_number(world: &World) -> Option<[u8; SHIP_NAME_LENGTH]> {
        let numbers = (0..10).flat_map(|tens| (0..10).map(move |ones| [tens, ones]));
        let mut names = numbers.map(|[tens, ones]| {
            let mut name = [BLANK; SHIP_NAME_LENGTH];
            name[0] = tens;
            name[1] = ones;
            name
        });
        names.find(|name| !world.has_ship_named(name))
    }

    /// Tells whether a ship can have the name.
    pub(crate) fn is_valid(&self, world: &World) -> bool {
        let entered = &self.name[..self.length];
        entered.iter().any(|code| *code != BLANK) && !world.has_ship_named(&self.name)
    }

    /// Lets the buttons go on by one pass.
    pub(crate) fn wait(&mut self) {
        for button in [
            &mut self.accept,
            &mut self.back,
            &mut self.clear,
            &mut self.flip,
        ] {
            button.wait();
        }
        self.key = self
            .key
            .map(|(number, age)| (number, age + 1))
            .filter(|(_, age)| *age <= GLOW);
    }

    /// Lets the cursor go on by one picture of the lower screen.
    pub(crate) fn blink(&mut self) {
        let age = self.cursor.map_or(0, |cursor| cursor.age + 1);
        self.cursor = (self.length < SHIP_NAME_LENGTH).then_some(Cursor {
            place: self.length,
            age,
        });
    }

    /// Takes in what the player touches or types, and returns what they want.
    ///
    /// Some buttons only work once the screen `is_ready`, and none of them do unless it
    /// `is_open`.
    pub(crate) fn listen(
        &mut self,
        data: &GameData,
        world: &World,
        input: Input,
        [is_open, is_ready]: [bool; 2],
        sounds: &mut Sounds,
    ) -> Option<NamingWish> {
        let tap = input.tap.filter(|_| is_open);
        let typed = input.typed.filter(|_| is_open).and_then(key_for);
        let touched = typed
            .or_else(|| tap.map(|tap| hit_small(data, "NL000", tap)))
            .unwrap_or_default();
        let is_valid = self.is_valid(world);
        let wish = match touched {
            ACCEPT if is_ready && is_valid => {
                self.accept.press();
                Some(NamingWish::Accept)
            }
            BACK if is_ready => {
                self.back.press();
                Some(NamingWish::Back)
            }
            CLEAR => {
                self.clear.press();
                Some(NamingWish::Clear)
            }
            FLIP => {
                self.flip.press();
                Some(NamingWish::Flip)
            }
            _ => None,
        };
        match touched {
            _ if wish.is_some() => sounds.reply(match wish {
                Some(NamingWish::Flip) => Reply::Return,
                _ => Reply::Press,
            }),
            ERASE => {
                self.press(touched);
                if self.length > 0 {
                    self.length -= 1;
                    self.name[self.length] = BLANK;
                    sounds.reply(Reply::Return);
                }
            }
            SPACE..=LAST_KEY if self.length < SHIP_NAME_LENGTH => {
                self.press(touched);
                self.name[self.length] = character(touched);
                self.length += 1;
                sounds.reply(Reply::Press);
            }
            _ => {}
        }

        if is_valid {
            self.accept.turn(Face::Ready, STEADY);
        } else {
            self.accept = Button {
                face: Face::Off,
                age: 0,
            };
        }
        wish
    }

    const fn press(&mut self, number: u8) {
        self.key = Some((number as usize, 0));
    }
}

/// Returns the part of the screen that does the same as a key of a real keyboard.
fn key_for(typed: Typed) -> Option<u8> {
    const KEYS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-.=";

    let character = match typed {
        Typed::Accept => return Some(ACCEPT),
        Typed::Erase => return Some(ERASE),
        Typed::Character(' ') => return Some(SPACE),
        Typed::Character(character) => character.to_ascii_uppercase(),
    };
    (FIRST_KEY..)
        .zip(KEYS.chars())
        .find_map(|(number, key)| (key == character).then_some(number))
}

/// Returns the character on a key.
const fn character(number: u8) -> u8 {
    /// Letters and digits, after which the signs have other numbers.
    const COMMON: u8 = 36;
    const FIRST_SIGN: u8 = 64;

    if number < FIRST_KEY {
        return BLANK;
    }
    let position = number - FIRST_KEY;
    if position < COMMON {
        position
    } else {
        position - COMMON + FIRST_SIGN
    }
}
