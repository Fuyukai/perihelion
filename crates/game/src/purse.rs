use perihelion_script::ScriptState;

/// Variables with the player's money, and the unit of the first.
const HIGH: usize = 824;
const LOW: usize = 825;
const UNIT: i32 = 10_000;
const LIMIT: i32 = 99_999_999;

/// Returns the player's money.
pub(crate) fn credits(script: &ScriptState) -> i32 {
    let value = |id: usize| i32::from(script.variables[id].value);
    limit(value(HIGH) * UNIT + value(LOW))
}

/// Changes how much money the player has.
pub(crate) fn set_credits(script: &mut ScriptState, credits: i32) {
    script.set(HIGH, credits / UNIT);
    script.set(LOW, credits % UNIT);
}

/// Returns the closest amount that the player can have.
pub(crate) fn limit(credits: i32) -> i32 {
    credits.clamp(0, LIMIT)
}
