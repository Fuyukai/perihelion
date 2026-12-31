# Fixes in the scripts

Bugs that have to be fixed in the scripts themselves, so that the fix works in the port, and in a patched ROM on an
emulator or a real DS.

| Fix | State |
|---|---|
| [Two hints that should be yellow](original-bugs.md#two-hints-are-not-highlighted) | Done, `yellow-hints.txt` |
| [Scripts that call each other in circles](#scripts-that-call-each-other-in-circles) | Done, `enr-headquarters.txt`, `taverns.txt`, and `lari-prison.txt` |
| [The fourth pilot trains](original-bugs.md#selecting-the-fourth-pilot-trains-the-third) | Done, `fourth-pilot.txt` |
| [The fee for training on Noldau](original-bugs.md#noldau-will-train-you-for-your-last-few-credits) | Done, `training-fee.txt` |
| [The money for Marjeno's relief fund](original-bugs.md#marjenos-relief-fund-checks-your-mileage-instead-of-your-wallet) | Done, `relief-fund.txt` |
| [A donation of exactly 500 G](original-bugs.md#the-medic-organization-turns-down-exactly-500-g) | Done, `medic-donation.txt` |
| [The carry of voyage earnings](original-bugs.md#voyage-earnings-never-carry-into-the-ten-thousands) | Done, `voyage-earnings.txt` |
| [The prize for first place](original-bugs.md#first-place-marks-the-top-90-prize-as-collected) | Done, `first-place.txt` |
| [The Tsahih in the database](original-bugs.md#thomas-finds-one-ships-plans-and-the-database-learns-about-two-others) | Done, `tsahih-plans.txt` |
| [Linus's second scene](original-bugs.md#linus-has-a-homecoming-scene-you-can-never-see) | Done, `linus-homecoming.txt` |
| [Pirates that count as transports](original-bugs.md#chapter-2-pirates-can-count-as-chapter-7-transports) | Done, `transport-mission.txt` |
| [Fame as the text says](original-bugs.md#three-conversations-misreport-fame) | Done, `fame.txt` |
| [Semias's lesson](original-bugs.md#sparring-with-semias-teaches-you-nothing) | Done, `sparring.txt` |
| [Franny and the Acerenza guild](original-bugs.md#the-acerenza-guild-can-change-franny-porolos-crew-status) | Done, `guild-franny.txt` |
| [Phyllis French after more than seven lessons](original-bugs.md#one-extra-lesson-can-cost-you-phyllis-french) | Done, `phyllis.txt` |
| [The crew speaks while the fleet dodges](original-bugs.md#nobody-speaks-while-the-fleet-dodges-and-the-engineer-never-does) | Done, `dodge-scenes.txt` |
| [Leaving without a talk in the prison](original-bugs.md#leave-doesnt-always-leave) | Done, `prison-leave.txt` |
| [The Fame on the status screen](original-bugs.md#the-status-screen-shows-old-fame) | Done, `fame-display.txt`, and `fame.txt` for three places that it changes anyway |
| [Fleeing enemies that stop shooting](original-bugs.md#a-fleeing-enemy-stops-shooting-while-your-fighters-are-out) | Done, `fleeing-fleets.txt` |
| [Commands lost after a withdrawal](original-bugs.md#a-failed-withdrawal-can-take-away-your-opponents-commands) | Done, `withdrawal.txt` |
| [Nadja's lab](original-bugs.md#nadja-never-asks-you-to-stop-by-her-lab) | Done, `nadja-lab.txt` |
| [Torlo on Subpremi](original-bugs.md#paying-with-your-last-hundred-hides-torlo) | Done, `subpremi-training.txt` |

These change how hard the game is, so they have an option of their own, which is off by default:

| Fix | State |
|---|---|
| [Launching from every carrier](original-bugs.md#only-the-flagship-takes-time-to-launch-fighters) | Done, `balance/carrier-launch.txt` |
| [Damage in a dogfight](original-bugs.md#most-of-your-fighters-barely-get-hurt-in-a-dogfight) | Done, `balance/dogfight.txt` |
| [Crews on a voyage](original-bugs.md#on-a-voyage-the-flagships-crew-comes-back-at-once) | Done, `balance/voyage-crew.txt` |
| [The enemy fighters' way home](original-bugs.md#enemy-fighters-use-an-old-speed-on-the-way-home) | Done, `balance/enemy-return.txt` |
| [The bonus of a new flagship](original-bugs.md#a-new-flagship-leaves-port-with-the-old-ones-bonus) | Done, `balance/flagship-bonus.txt` |
| [The gunners' skill](original-bugs.md#your-artillery-officers-dont-help-you-hit) | Done, `balance/artillery.txt` |
| [Maintenance staff](original-bugs.md#maintenance-staff-count-twice) | Done, `balance/maintenance.txt` |
| [The enemy's crew](original-bugs.md#the-enemys-crew-adds-up-from-battle-to-battle) | Done, `balance/enemy-crew.txt` |
| [The enemy's distance](original-bugs.md#the-enemy-keeps-a-distance-that-has-nothing-to-do-with-its-weapons) | Done, `balance/enemy-distance.txt` |
| [The enemy's melee](original-bugs.md#the-enemy-asks-whether-you-may-start-a-melee) | Done, `balance/enemy-melee.txt` |
| [The enemy's special command](original-bugs.md#the-enemy-forgets-its-special-command) | Done, `balance/enemy-special.txt` |
| [Relaunching](original-bugs.md#a-squadron-that-was-wiped-out-relaunches-at-once) | Done, `balance/relaunch.txt` |

Where the text and the effect differ, the text counts. The owner decided this on 2026-12-31.

## How fixes work

`crates/patches` has one text file for each bug in `fixes/`, and a list of them in `lib.rs`:

```
Title, as the tool and messages show it

Why it is a bug.

0x237 +15 is f2ce47dd
- code "f,00000,2,\x81h\x89\xa9\x81h"
+ code "f,00000,2,2"
```

- The first line of a change names the segment, and its checksum in the original. Several versions of the game can follow each other:
  `is f2ce47dd or 0123abcd`. With a wrong one, `perihelion-tool patch` prints the right one.
- `-` is a code that the segment has exactly once, and the `+` lines after it take its place. They are written like `code "…"` in the
  [source of the scripts](script-source.md#notation), but without names of variables, which are private.
- `- call 0x2fd` is the call at the end of a segment. One line follows it: `+ call 0x22f` calls another script instead, `+ jump 0x03c` carries on
  there without coming back, and `+ return` goes back to the caller. The branches of the segment stay as they are.
- `- if 824 == -1 && 825 <= -501` is a condition of the segment, and one `+ if …` line follows it, with up to three comparisons. The numbers are
  those of the script file, as in codes: 824 is a variable, and `-501` stands for 500. In the USA version, no two segments share a condition.
- `- go +11` is the only way on from a segment, without a condition, and a line like `+ go +11 if 713 == -1 else +12` follows it. Another
  segment must have the same condition, since both then use one entry of the table: in the memory of the original, the variables begin
  right after it. No other fix can change that condition.
- `- go +7` and then `+ go +11` lets a branch lead elsewhere, and keeps its condition if it has one. The segment must have exactly one
  branch to the first place.
- Fixes contain no text of the game, so they can be published.
- All changes refer to the original, so several fixes can change the same segment. Only the same code, call, or condition cannot be changed twice.
- Segments are never added, removed, or moved, since saves, save states, and notes go by their numbers.
- A fix that does not fit is left out as a whole.

`Patcher` changes the bytes of the script file, and corrects the places of all that comes after. It does not use the compiler, whose tables of
Japanese letters would make the game for browsers larger. Both give the same bytes, see below.

**In the port**, `Start::data` applies them while loading, on the desktop and in browsers. The option "Fix script bugs"
(`Settings::fixes_scripts`) is on by default, and counts from the next start. If a fix does not fit, the terminal says so and the
game goes on without it. "Fix balance bugs" (`Settings::fixes_balance`) does the same for the files in `fixes/balance/`, on its own. This also happens with a ROM that is patched already. Save states work with and without fixes, as
`GameData::fingerprint` goes by the ROM. `GameData::load` has no fixes, so all comparisons with the original go without them.

**In a ROM**: `perihelion-tool --rom ROM patch OUTPUT` fails if any fix does not fit. `--balance` adds the fixes for balance. The script file has 135 bytes of room before the next
file, so `Rom::with_file` moves it behind all others, where the chip has 24 MB left. The table of files, the used size, and the checksum in the
header follow.

Not known: whether the European version has the same scripts. Only the USA version has been tried.

## How they were checked

On 2026-12-31, for the hints:

- The script file in the patched ROM is, byte for byte, what `compile` makes from a copy of the source with the same changes.
- The patched ROM starts in melonDS. Both hints are yellow, all other text and its colours are as before, and the scripts go on.
  A save state from the original ROM may still have parts of the old script in memory, so start the patched one from the beginning.
- `perihelion-tool --rom PATCHED dialogue` matched that recording of the tutorial (segment 7998) on all 3,282 passes. With the original ROM, 228 differ.

On 2026-12-31, for the circles, with [tools/circles.py](tools/circles.py), which plays the original program in melonDS:

| Rounds, then | Unchanged ROM | Patched ROM |
|---|---|---|
| 66 trips to the second or third floor of the ENR headquarters, the shop | Stuck, 127 entries | The shop opens, 0 entries |
| 33 talks with the bartender on Chios, friends or Rhea | Stuck, 127 entries | The menu responds, 5 entries at most |
| 33 talks with the bartender on Volos, friends | Stuck, 127 entries | The menu responds, 5 entries at most |
| 130 returns to Yuri's cell, the talk before the escape, the east cell block | Back before the talk | The story stays where it is, 2 entries at most |

- The menus after the first three rounds look the same with both ROMs, pixel for pixel. For the headquarters, that is the second floor.
- `perihelion-tool choices` prints the same consequences for all choices of the game with both ROMs.
- A recording of ten trips between the floors, with the patched ROM and from segment 799, matches the port on all 5,634 passes.
- Not tried: the way through the story to these places. The tool sets the chapter, the place, and the progress in memory.

On 2026-12-31, for the others, with [tools/fix_check.py](tools/fix_check.py), which runs single segments in the original interpreter:

- Each changed segment does what the fix says, from values on both sides of the limit where there is one. Nothing else in the variables and
  tables differs from the original ROM. The unchanged ROM shows each bug.
- In the listing of all scripts, only the lines meant to change differ.
- `run-all` and `tools/script_oracle.py` agree on all 945 groups with the patched ROM, from its title menu, within the limits that
  [script-engine.md](script-engine.md#comparison-with-the-original) names.
- Not tried: playing these scenes.
- The transport mission is over when four are destroyed *and* `SF_W_SYUUGEKI` is 4, which the first transport sets. This also helps saves
  that already have a wrong count. The other fixes do not repair old saves: a prize or a ship that was marked wrongly stays so.

On 2026-12-31, for [the long scene of dodging](#the-long-scene-of-dodging), in melonDS with a late save, a patched ROM from a fresh boot, and
fleet 171. The flagship had a durability of 2,500, Launch Scenes was on, and the enemy chose its attacks by itself:

| | Barrage | Dodge | Both |
|---|---|---|---|
| Unchanged ROM | Long, 1,586 passes | Short, 2,078 | 61 seconds |
| Both conditions for Launch Scenes turned around | Long, 1,586 | Long, 2,938 | 75 seconds |
| `dodge-scenes.txt` | Short, 1,006 | Long, 2,938 | 66 seconds |

- Most of the time of a dodge goes by until the last shot has missed. In the first battle of the game, the long scene took 1,075 frames instead of 136.
- Without a dodge, a strong barrage and strong normal fire still have their long scenes, and weak attacks their short ones.
- The port with the patched ROM matches both recordings, with and without a dodge, on all 6,246 and 6,988 passes: the camera, variables, tables, and random numbers.
- `tools/fix_check.py` shows the same choices, and the long barrage and the short dodge with `VB_VT_FG` at 1. After a special attack, the dodge stays short.
- `run-all` and `tools/script_oracle.py` agree on all 945 groups.
- Before the barrage was made short, the long scene asked for the lines `TYP136`, `YYC137`, and `CYE138` in the first battle, with characters 1, 3, 2, and 5. Voices `BX`, `CA`, `CY`, `GX`, `LX`, `MX`, and
  `TY` have a clip of the engineer for each of the ten scenes.

On 2026-12-31, for leaving in the prison and the Fame on the status screen:

- In melonDS, from a fresh boot with the patched ROM, each of the five menus goes back to the corridor after Leave, appears again on
  the next visit, and starts the talk after the first option. With the original ROM, Leave starts the talk. The tool sets the chapter and the
  progress in memory.
- In the original interpreter, all 35 segments leave `PC_FAP_DISP` equal to `PC_FAP`. With the original ROM, 33 of them do not. The other two
  are the bartender on Arenberg, who changed neither, and a visit to the elders whose loss was zero in the test.
- In the listing of all scripts, only the lines meant to change differ. `run-all` and `tools/script_oracle.py` agree on all 945 groups.
- Not tried: the status screen itself after one of these scenes.

On 2026-12-31, for the balance, with [tools/balance_check.py](tools/balance_check.py), which runs whole groups in the original interpreter:

| | Unchanged ROM | Patched ROM |
|---|---|---|
| Five carriers after one update of a launch | 16 fighters from the first ship, none counted for the others | 16 from each, as for the enemy |
| Durability lost by five ships in 40 rounds of a dogfight | 1,205, and 400 for each other ship | 1,292 each, as for the enemy |
| Orders of a fleeing fleet, with fighters out and anti-air fire on | Anti-air fire again | Normal fire |
| Full crews after a run on a voyage | Up to 7 more than there is room for | Unchanged |
| 100 people on each ship, after ten runs | 1,000 on the flagship | 110 on each ship |

- In melonDS, a late save met the carrier group of [battle.md](battle.md). Its only carrier is the third ship. With the patched ROM, the fighters
  leave in steps, fight, come back, land, and can leave again, three times in a row. With the original ROM the launch takes no time, and
  the ship never counts as launched. For flights that end well, the fighters were made stronger in memory.
- The port with the patched ROM follows a recording of that battle in all 2,628 steps, except for four orders that the test itself wrote.
- `run-all` and `tools/script_oracle.py` agree on all 945 groups. In the listing, only the lines meant to change differ.
- Not tried: a battle with a fleeing fleet, and a voyage with a damaged crew.

On 2026-12-31, for the enemy's way home and the flagship, with the same tool:

- With the slowest enemy carrier gone, fighters at 1,000 with a speed of 40 come to 960. With the unchanged ROM it was 988, by the old speed of 12.
- After a change of flagship, the bonus is right at the first departure (64), and not only after another visit (24, then 64).
- With the four ships of a late save, each in turn as flagship: one departure with the patched ROM leaves the whole table of ships
  exactly as two departures do with the original ROM. More departures change nothing.
- In melonDS, loading that save and departing gives the flagship 153 with the patched ROM, and 141 with the original.
- The end of the count left `VT_CAL_PT_NO_1` behind the last ship at first, which only `run-all` showed. Now the fix sets it back.
- `run-all` and `tools/script_oracle.py` agree on all 945 groups, from the title menu and from the star map.
- The port with the patched ROM follows another recording of the battle against the carrier group in all 3,593 steps, except for one
  order that the test itself wrote. That was before the last change of the bonus.
- Not tried: a battle in which the slowest enemy carrier sinks before its fighters return.

On 2026-12-31, for the ten bugs of [tools/bug_check.py](tools/bug_check.py), with that tool:

| | Unchanged ROM | Patched ROM |
|---|---|---|
| One side fires as the other withdraws, 12 times each way | The withdrawal replaces the shot. After those that fail, no order is obeyed | The shot ends, all orders are obeyed, and a second order to withdraw works |
| Nadja joins | No line about the lab | The line appears |
| Training on Subpremi with 10,099 or 10,000 G, Torlo aboard | Two people to choose from | Three |
| `IPT_CRE_GUN` with a gunner's skill of 10 and 90 | 0 and 0 | 5 and 45 |
| Maintenance with staff worth 0, 10, and 40 | 30, 50, 110 | 30, 40, 70 |
| The enemy's crew at the start of the sixth battle, 300 people | 1,800, and the last plan | 300, and an earlier plan |
| The enemy's distance, with weapons that reach 800 | 0, or 1,091 from your ships | 780 |
| The enemy wants a melee | If you may | If it may |
| Special command 7 after a timeout | Never given | Given in some of 20 tries, as for other plans |
| 20 new fighters, after a squadron was wiped out | Out after 1 update | After 10 |

- `run-all` and `tools/script_oracle.py` agree on all 945 groups, for both patched ROMs. Only the segments of the fixes differ in `export`.
- The gunner's script sets everything up for the script `0x0fb`, but calling that would count special skills twice. `0x08f` already adds them, by type
  of weapon. So the fix only adds the share of the skill.
- In melonDS, a late save met fleets 73, 114, 171, and 240, with a patched ROM from a fresh boot and with the original. The player only waited. With the original, the
  distance that the enemy wants is near 0 at the start and jumps, up to 29,980. With the patched ROM, fleet 114 wanted 1,780, 1,680, or 1,280 once its gauge was
  ready, and its weapons reach 1,800, 1,700, 1,300, and less. While it charges, it stays some hundreds farther away.
- A ship can shorten or lengthen the range of a weapon, so compare with the party table in memory, and not with the weapon.
- Fleets that want a melee do **not** come more often with all fixes. Against fleet 73, over 11,000 pictures and with four sets of random numbers, the original started
  one in 1 of 4 battles while the player waited, and the patched ROM in none. When the player kept moving forward, it was 4 of 4 with both. The old distances of 0 brought
  the enemy close by accident. From its own range, the way is mostly too long for its patience.
- Not tried: the talks on Subpremi and Ostrog, and the effects of gunners, maintenance, and withdrawals in a whole battle.

## Scripts that call each other in circles

[The bug](original-bugs.md#too-many-talks-with-a-bartender-lock-up-the-game): each round leaves entries on the stack of
callers, which holds 127. The port has no such limit, so this mostly matters for a patched ROM.

The fixes use the jump to a group, which replaces the current script instead of adding an entry. No segment of the original uses
it, but its interpreter supports it (`0x01ff8910`): bit `0x04` of the byte at `0x19` of a segment's record asks for a jump, and the
group is the signed 16-bit number at `0x10`. For a call, the group is at `0x12`. Bit `0x02` asks for a return.

A jump can replace a call that has no branches after it, or whose target never returns.

| Circle | Fix |
|---|---|
| ENR headquarters | `enr-headquarters.txt`. None of the six calls has branches, so all jump |
| Taverns on Chios and Volos | `taverns.txt`. The bartenders return to the menu instead of starting the tavern again. Only `0x2f7` calls them, and it has nothing to do after them, so it jumps. They no longer set `SF_SAKABAMODORI`, which only the tavern clears: the next visit would skip its beginning |
| Prison on Lari | `lari-prison.txt`. The call in `0x338` +12 comes from a menu that only appears once `PS_CN_EV_STEP` is 3 or more. From then on `0x338` never returns, so the branch after the call has no use |
| Tavern on Dodecanese, and asking about Ian and Minas | None, as a full stack does nothing there. `0x2f8` +2, +8, +10, and +12, and all six calls about Ian and Minas could jump |
| East wing, and Faz Mati | None needed |

From reading: a save state of the port from the middle of a talk with one of the two bartenders, made without the fixes, would get stuck at the
end of the talk with them: its stack leads back to `0x2f7`, which no longer has a call. Saves of the game itself are not affected.

## The long scene of dodging

[The bug](original-bugs.md#nobody-speaks-while-the-fleet-dodges-and-the-engineer-never-does). Every barrage has two scenes: the attack (group `0x059`), and
what it does (group `0x073`). `VB_GN_FG_CAN == 1` makes the first one long. If only the condition of the second one is corrected, both are long. So
`0x059` +14 takes the short barrage if the player dodges, and leaves a 2 in `VB_BT_EV_L_OR_S`. `0x073` +19 plays the long dodge if it finds that. All of `0x073`
sets the variable to 0 or 1 again, and nothing else reads it.

An enemy that dodges keeps its short scene, as its long one has no lines and is no longer. The player's long barrage has lines, and stays.

The camera of the long scene (file 7800 and the number of the ship) looks at the ship from three places, one for each speaker. Then it moves down and
away for 570 steps, 19 seconds, while each shot shows "Miss". That is in the file, and the original moves the same way. The short scene (file 8100) is only this last part.

## Left as they are

These bugs of the scripts in [original-bugs.md](original-bugs.md) have no fix, since it is unclear what was meant, or they do no harm:

- [Soneto's spare parts](original-bugs.md#sonetos-spare-parts-are-free-when-youre-broke), and two other payments, do not check the money. A refusal would need new dialogue.
- [Two fleets](original-bugs.md#two-fleets-have-a-retreat-scene-that-cannot-work) have a scene for a retreat that is forbidden. The owner sees it as cut content.
- [A missing number](original-bugs.md#a-missing-number-blocks-the-rest-of-a-pages-commands) in segments 53 and 54 has no effect that a player could notice.
- The harmless circles above.
- [Leaders hurt by their own special attack](original-bugs.md#a-special-attack-against-leader-hurts-your-own-leaders). The two sides may be swapped, but it may also be a risk that is meant.
