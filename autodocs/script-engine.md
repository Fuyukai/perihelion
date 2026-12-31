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
- In the original, the stack holds 127 callers. A call with a full stack still happens, but its caller is not noted, so a
  later return goes to an older one. Ours has no limit. Leaving a scene empties the stack. Seven sets of scripts call each other in circles and can fill
  it, see [original-bugs.md](original-bugs.md#too-many-talks-with-a-bartender-lock-up-the-game).
- No segment of the original uses the jump to a group, but the interpreter supports it, and [our fixes](script-fixes.md) use it. It leaves the stack alone, so it can replace a
  call that has no branches after it, or whose target never returns.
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
same command numbers can mean different things. See [dialogue.md](dialogue.md).
`TextPart` parses their source.

## Dialogue

Displayed characters are two-byte glyphs led by `0x80`. Everything else in the
file is a bracketed code, so text and codes never mix.

| Code | Meaning |
|---|---|
| `\n` / `\r` / `\z` | New line / wait for the player, then a new page / end of a separately loaded part |
| `\c,0,N` `\c,1,N` | Show a portrait in slot 0 or 1, and make it the speaker |
| `\c,2,N` / `\c,3,N` | Change the speaker only / hide a portrait |
| `\c,4` / `\c,5` | Hide both portraits / clear the speaker |
| `\y,COUNT,VAR` … `\x` | Choices, each ended by `\x`; the selection goes to `VAR` |
| `\b,K,N` | Cutscene `N`; `K` below 2 selects the second layer, odd `K` does not wait |
| `\e,0,V` | Pause |
| `\e,8,_,V` | Shake the screen for 32 frames with strength `V` |
| `\e,9` `\e,10` `\e,58` | Insert a number, the ship name, or a character name |
| `\e,37` | Nothing. All three interpreters go to their default case without reading the four values (jump tables at `0x020349b0`, `0x02035ad0`, `0x02036b08`) |
| `\e,32,V` | Show the dialogue window if `V` is 1 (`0x027e00b4`) |
| `\e,59` / `\e,60` | Cutscene from three event scene numbers / from the player's ship |

- `VAR` receives the index of the selected choice, counted before choices that are
  not offered are left out.
- `\x` can carry a condition for its choice. No script uses this.
- `N` in `\c` is a row of the character labels. Its value divided by 100 is the
  nameplate, and the remainder is the portrait.
- Nameplates are pictures (`TA000BG1.bgd`). The text table at `0x02065744` has
  other strings at 148 and above. Those plates have the same tiles as an earlier
  one, which is how `SpeakerNames` resolves them.

## Labels

After the last string come the developers' Japanese labels: groups (0x20 bytes
each), then 0x40-byte label and value pairs for variables, 1,000 cutscenes,
169 characters, 77 sound effects (`\s`), and 34 pieces of music (`\m`). Sounds
played by `\v` go up to 116 and have no labels.

## Routes

`IS_XXX_SetNextRendererID @02032930` maps route numbers to scenes, as
`Destination::from_route` does.

Three scenes run a script to learn something else, and read its route themselves. `RouteReaders` in
`perihelion-script` finds the scripts that this concerns by following calls. No other script calls any of them.

| Scene | Script | 1 | 2 | 3 |
|---|---|---|---|---|
| NAVI | `0x171` | arrival at the next place | ENCOUNTER | TEXT |
| GAME | `0x137` | victory | defeat | draw |
| RESULT | `0x0f8` | ignored | | |

0 means that the voyage or the battle goes on.

## Battle AI

The enemy's decisions are made by scripts, starting at group `0x131`. So are all other rules of a
battle. [battle.md](battle.md) compares them with the original step by step, and
[battle-ai.md](battle-ai.md) tells how the enemy decides.

## Comparison with the original

`perihelion-tool run-all` and `tools/script_oracle.py` run every group from the
memory of a save state, with a limit of 2,000 segments, and print a digest of all
variables, tables, scene parameters, ship records, and the random seed. On
2026-12-23 all 945 groups matched on all seven save states.

Limits of that result:

- The runs reached 6,050 of the 15,295 segments.
- About two thirds of the runs ended at the limit.
- These native effects were dropped on both sides, so they are untested there: sound,
  area loading, enemy setup, ship resets, and unlock updates.
- Commands 26 and 57 (table writes) and 62 (music) were never reached.

Scenes are linked only by the route and by variables such as `PS_CN_EV_STEP`. See
[scenes.md](scenes.md). Save states 4, 2, and 6 are paused in TEXT at segments 7994,
5195, and 5201. A run from New Game to MAP3 passes all three, at the same call depth
and through the same first two callers.
