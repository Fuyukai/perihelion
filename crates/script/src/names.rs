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
