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
    (
        "fleeing-fleets",
        include_str!("../fixes/fleeing-fleets.txt"),
    ),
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
    ("nadja-lab", include_str!("../fixes/nadja-lab.txt")),
    ("phyllis", include_str!("../fixes/phyllis.txt")),
    ("prison-leave", include_str!("../fixes/prison-leave.txt")),
    ("relief-fund", include_str!("../fixes/relief-fund.txt")),
    ("sparring", include_str!("../fixes/sparring.txt")),
    (
        "subpremi-training",
        include_str!("../fixes/subpremi-training.txt"),
    ),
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
    ("withdrawal", include_str!("../fixes/withdrawal.txt")),
    ("yellow-hints", include_str!("../fixes/yellow-hints.txt")),
];

/// Fixes that make the game harder or easier, by the names of their files.
const BALANCE_FIXES: &[(&str, &str)] = &[
    ("artillery", include_str!("../fixes/balance/artillery.txt")),
    (
        "carrier-launch",
        include_str!("../fixes/balance/carrier-launch.txt"),
    ),
    ("dogfight", include_str!("../fixes/balance/dogfight.txt")),
    (
        "enemy-crew",
        include_str!("../fixes/balance/enemy-crew.txt"),
    ),
    (
        "enemy-distance",
        include_str!("../fixes/balance/enemy-distance.txt"),
    ),
    (
        "enemy-melee",
        include_str!("../fixes/balance/enemy-melee.txt"),
    ),
    (
        "enemy-return",
        include_str!("../fixes/balance/enemy-return.txt"),
    ),
    (
        "enemy-special",
        include_str!("../fixes/balance/enemy-special.txt"),
    ),
    (
        "flagship-bonus",
        include_str!("../fixes/balance/flagship-bonus.txt"),
    ),
    (
        "maintenance",
        include_str!("../fixes/balance/maintenance.txt"),
    ),
    ("relaunch", include_str!("../fixes/balance/relaunch.txt")),
    (
        "voyage-crew",
        include_str!("../fixes/balance/voyage-crew.txt"),
    ),
];

/// Reads the fixes that leave the balance of the game alone.
pub fn fixes() -> Result<Vec<Fix>, Mistake> {
    read(FIXES)
}

/// Reads the fixes for battles and voyages that change how hard the game is.
pub fn balance_fixes() -> Result<Vec<Fix>, Mistake> {
    read(BALANCE_FIXES)
}

fn read(files: &[(&str, &str)]) -> Result<Vec<Fix>, Mistake> {
    files
        .iter()
        .map(|(name, text)| Fix::read(name, text))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_fixes_can_be_read() {
        super::fixes().unwrap();
        super::balance_fixes().unwrap();
    }
}
