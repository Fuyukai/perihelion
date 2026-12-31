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
    ("dodge-scenes", include_str!("../fixes/dodge-scenes.txt")),
    (
        "enr-headquarters",
        include_str!("../fixes/enr-headquarters.txt"),
    ),
    ("fame", include_str!("../fixes/fame.txt")),
    ("fame-display", include_str!("../fixes/fame-display.txt")),
    ("first-place", include_str!("../fixes/first-place.txt")),
    ("fourth-pilot", include_str!("../fixes/fourth-pilot.txt")),
    ("guild-franny", include_str!("../fixes/guild-franny.txt")),
    ("lari-prison", include_str!("../fixes/lari-prison.txt")),
    (
        "linus-homecoming",
        include_str!("../fixes/linus-homecoming.txt"),
    ),
    (
        "medic-donation",
        include_str!("../fixes/medic-donation.txt"),
    ),
    ("phyllis", include_str!("../fixes/phyllis.txt")),
    ("prison-leave", include_str!("../fixes/prison-leave.txt")),
    ("relief-fund", include_str!("../fixes/relief-fund.txt")),
    ("sparring", include_str!("../fixes/sparring.txt")),
    ("taverns", include_str!("../fixes/taverns.txt")),
    ("training-fee", include_str!("../fixes/training-fee.txt")),
    (
        "transport-mission",
        include_str!("../fixes/transport-mission.txt"),
    ),
    ("tsahih-plans", include_str!("../fixes/tsahih-plans.txt")),
    (
        "voyage-earnings",
        include_str!("../fixes/voyage-earnings.txt"),
    ),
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
