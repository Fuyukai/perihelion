use std::collections::HashMap;

/// The developers' names for script variables, as shipped in the ROM.
#[derive(Debug, Clone, Default)]
pub struct VariableNames {
    names: HashMap<u16, String>,
}

impl VariableNames {
    /// Parses the C header that accompanies the script file.
    pub fn parse(header: &[u8]) -> Self {
        let names = String::from_utf8_lossy(header)
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                if words.next()? != "#define" {
                    return None;
                }

                let name = words.next()?.to_owned();
                Some((words.next()?.parse().ok()?, name))
            })
            .collect();

        Self { names }
    }

    /// Returns the name of a variable.
    pub fn get(&self, id: u16) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }

    /// Finds the variable with a given name.
    pub fn find(&self, name: &str) -> Option<u16> {
        self.names
            .iter()
            .find(|(_, candidate)| *candidate == name)
            .map(|(id, _)| *id)
    }
}

const NAME_TABLE: u32 = 0x0206_5744;
const NAME_COUNT: u32 = 157;

/// The names shown on nameplates in dialogue.
#[derive(Debug, Clone, Default)]
pub struct SpeakerNames {
    names: Vec<String>,
}

impl SpeakerNames {
    /// Reads the names from the game's program.
    ///
    /// `read` returns the program's bytes from an address onwards.
    pub fn read<'program>(read: impl Fn(u32) -> Option<&'program [u8]>) -> Option<Self> {
        let names = (0..NAME_COUNT)
            .map(|id| {
                let pointer = read(NAME_TABLE + id * 4)?.first_chunk()?;
                let name = read(u32::from_le_bytes(*pointer))?;
                Some(
                    name.iter()
                        .take_while(|code| **code != 0)
                        .map(|code| name_character(*code))
                        .collect(),
                )
            })
            .collect::<Option<_>>()?;

        Some(Self { names })
    }

    /// Returns the name on a nameplate.
    pub fn get(&self, nameplate: u16) -> Option<&str> {
        self.names
            .get(usize::from(original_nameplate(nameplate)))
            .map(String::as_str)
    }
}

/// Finds the first nameplate with the same picture.
///
/// Characters with several outfits have a nameplate for each, but the name
/// table only holds their first one.
const fn original_nameplate(nameplate: u16) -> u16 {
    match nameplate {
        153..=156 => 1,
        148 | 160 => 2,
        166 => 3,
        159 => 5,
        150 => 12,
        161 => 13,
        163 => 15,
        157 | 158 => 25,
        131 => 29,
        151 | 152 => 31,
        164 | 165 | 167 => 34,
        149 => 46,
        162 => 51,
        168 => 89,
        _ => nameplate,
    }
}

const fn name_character(code: u8) -> char {
    match code {
        0..=9 => (b'0' + code) as char,
        10..=35 => (b'A' + code - 10) as char,
        36..=61 => (b'a' + code - 36) as char,
        0x40 => ' ',
        _ => char::REPLACEMENT_CHARACTER,
    }
}
