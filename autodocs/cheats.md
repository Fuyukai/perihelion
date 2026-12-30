# Cheats

Typing `PERIHELION` in the game puts a menu "Cheats" next to the options, on the desktop and in both browser pages. Typing it again
hides the menu and ends the cheats that are on. The help under "Keys" does not mention it. It does not work while a ship
is being named or a camera is flown, and it is not remembered after the program ends.

None of the letters is a button of the game, so typing the word does nothing else (`Password` in `crates/window`).

## How it works

Cheats are changes by hand, like those in the debugger (`cheat.rs` in `crates/debugger`, with the `Edit`s of `edit.rs`). They are
part of the history, so going back and playing again gives the same game, and the debugger shows them as changes. Unlike there, the scene
goes on where it is, and the sounds do not stop: `Session::cheat` changes the game that is shown and the history alike,
before each pass.

`Cheats` are compared with the game before each pass, which only changes what differs. A `Gift` is given once, and only
in the middle of a game. Gifts never lower a number. What was given stays in saves.

| Cheat | What it changes |
|---|---|
| Invincible fleet | `PARTY_HP` and `PARTY_CREW` are kept at their maximum in GAME and NAVI, and `PB_HB_PCREW` (786) in a melee |
| One hit sinks | While the player's ships fire (`IB_EV_BT_FIRE`), the target has a durability of 1. After a miss it keeps that |
| Full command gauge | `PB_PCMD_GAUGE` (1036) is kept at `VB_PCMD_LIMIT` (1720) |
| No fatigue | `IPT_TIREDNESS` is kept at 0 in GAME and NAVI |
| Fast training | During a battle, everybody in the crew has 30,000 experience. The script after it (`0x0f8`) turns that into levels for those with a post: from level 10 to 25 in one battle |
| No random battles | `PS_CN_FRAME` (1175) is kept at 0, so `0x188` never runs. Battles of the story are elsewhere |
| Most money | 99,999,999 G |
| Most fame | 32,767, in 823 and its copy 1772 |
| Design points | 30,000 in `PC_SCI_TEC` (390). `0x1a2` offers an improvement at the next space port |
| All blueprints | See below |

## A blow that destroys a ship

One volley can take more than a ship has, and then its durability is 0 before anything can be repaired. The script only looks for
destroyed ships later, so the cheat has time to undo it:

- After shots, `0x242` starts the explosion if `VB_OT_FG` (1922), the product of what the ships that were hit have left, is 0. It is set to 1.
- Fighters (`0x1ab`) start the explosion themselves, in the same step. The battle is put back to its usual mode before that begins.
  Otherwise `0x2ac` would look for a destroyed ship, find none, and destroy row 10.

A battle that the story wants the player to lose may never end with this cheat.

## Which blueprints

Everything with a price, except for ships at 9,999, which stands for "not for sale", and three ships that no
script ever sells: 151 (Eudora T), 152 (Borodino Loc), and 158 (Daphne ZA). The first two have no deck plan in the ROM
(`D151.tex`, `D152.tex`), so their modules cannot be shown. Weapons get 1 (in stock) and not 2, as the game's own command for unlocking
everything does (`WorldHost::update_unlocks`).

## Money

SPACEPORT, SHIPMENU, and PLAN note the money when they open, and the last two pay from that. `Game::set_credits` changes
the note as well. Otherwise a gift would be gone after buying something.

## How it was checked

On 2026-12-30, with saves from `save-1` in `perihelion-docs`, and a `Session` that was played with and without cheats:

- Battles against enemies 1, 26, 171, and 190. Without orders, the fleet lost to 1 and 171, and with the first cheat it was still
  complete after 40,000 passes. The same held with ships that every hit destroys, against guns and against fighters.
- In the middle of these battles, the variables and the ships were the same in the game that was shown and in the one from the history.
- A melee without orders was lost, and with the cheat it had not been after 20,000 passes.
- 60 voyages where every check meets an enemy: 60 battles without the cheat, and none with it.
- Every ship from "All blueprints" was bought, and the editors for its modules, weapons, and fighters were drawn.
- Money and blueprints were taken in the window, at a space port. In Chromium, the exported page showed the menu.
- Without cheats, [tools/digest](tools/digest/compare.sh) found no differences in any scene.

Improving the flagship with the points, and playing a battle with cheats in the window, were not tried.
