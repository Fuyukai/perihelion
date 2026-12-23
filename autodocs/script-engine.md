# Script engine

`/data/Event/SpaceShip.scx` holds 15,295 segments in 945 groups. The shipped
header `SpaceShip.h` names all 2,096 script variables.

## Execution

A segment runs its commands, then one of these, checked in this order: special
scene exit, jump to a group, scene exit, return, call a group. If none applies,
or after a return, it takes the first branch whose condition holds. The *last*
unconditional branch is the fallback. With no branch, the script stops until the
scene runs it again.

- A return without a caller continues at segment 0.
- Returning does not run the caller's commands again, only its branches.
- Negative operands are literals: `-(n + 1)`.
- Commands that read a random variable (kind `0x20`) refresh it. Conditions do
  not, and see the last value.
- The generator is `seed * 0x5D588B65 + 0x269EC3`. The Ghidra comment on
  `IS_Rand` gives an increment of 1, which is wrong.
- The command scanner works on bytes. The glyph for "i" contains `[`, so text can
  hide the command that follows it. We reproduce this.

These rules cover commands that run outside of displayed text. The dialogue
scene has two more interpreters, for layout and for timed reveal, in which the
same command numbers can mean different things. They are not implemented.

## Battle AI

The enemy's decisions are made by scripts, starting at group `0x131`.

## Comparison with the original

`perihelion-tool run-all` and `tools/script_oracle.py` run every group from the
memory of a save state, with a limit of 2,000 segments, and print a digest of all
variables, tables, scene parameters, ship records, and the random seed. On
2026-12-23 all 945 groups matched on all seven save states.

Limits of that result:

- The runs reached 6,050 of the 15,295 segments.
- About two thirds of the runs ended at the limit.
- These native effects were dropped on both sides, so they are untested: sound,
  area loading, enemy setup, ship resets, and unlock updates.
- Commands 26 and 57 (table writes) and 62 (music) were never reached.
