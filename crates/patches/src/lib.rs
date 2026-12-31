//! Fixes for bugs in the game's scripts.
//!
//! Each fix is a text file in `fixes/`, whose format `autodocs/script-fixes.md` describes. They change the script
//! file itself, so the port and the original behave the same with them.

mod fix;
mod patcher;

pub use fix::{Fix, Mistake};
pub use patcher::{Patcher, Problem};

/// All fixes, by the names of their files.
const FIXES: &[(&str, &str)] = &[
    (
        "enr-headquarters",
        include_str!("../fixes/enr-headquarters.txt"),
    ),
    ("lari-prison", include_str!("../fixes/lari-prison.txt")),
    ("taverns", include_str!("../fixes/taverns.txt")),
    ("yellow-hints", include_str!("../fixes/yellow-hints.txt")),
];

/// Reads all fixes.
pub fn fixes() -> Result<Vec<Fix>, Mistake> {
    FIXES
        .iter()
        .map(|(name, text)| Fix::read(name, text))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_fixes_can_be_read() {
        super::fixes().unwrap();
    }
}
