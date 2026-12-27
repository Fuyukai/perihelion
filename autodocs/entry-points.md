# Scripts that the program starts

Most scripts are called by other scripts. These are the ones that the compiled code of the original starts itself. Nearly
all have ＭＥＰ in their Japanese title, for "main entry point".

"Confirmed" here means read from the code of the original: every call of the function that looks up a group, `0x02033c18`,
in the main program and all eleven overlays, and the scene table at `0x02064f18`, which gives the scene.

## How a script starts

The program looks up the group (`0x02033c18`, which returns the number unchanged), turns it into a segment
(`0x02033d10`), stores that as the next one (`0x01ff85dc` with `0x4d`), and runs the interpreter (`0x01ff864c`).
To find these places in Ghidra, look for references to `0x02033c18`, not for the number of the group. Overlays share their
addresses, so each must be loaded on its own. Some numbers are calculated, such as `0x1d8 - 1`.

## By scene

The address is that of the look-up.

| Scene | Overlay | Group | Address | When |
|---|---|---|---|---|
| GAME | 0 | `0x137` Battle | `0x020f09cc` | in every pass of the upper screen, sometimes more than once |
| | | `0x1d0` Pre-results check | `0x020f53f0` | the countdown after the end of the battle is over |
| ENCOUNTER | 4 | `0x155` Encounter | `0x020ed234` | on entry |
| | | `0x189` After retreat | `0x020ed848` | Escape |
| RESULT | 4 | `0xf8` Battle results | `0x020ee830` | on entry |
| | | `0x1b0` Post-battle check | `0x020f0008` | Exit |
| MAP3 | 2 | `0x1a5` Small map selection check | `0x020edfa0` | a destination is confirmed |
| MAP4 | 2 | `0x1b4` Large map selection check | `0x020f28ec` | a star system is confirmed |
| NAVI | 2 | `0x171` Movement | `0x020f06f4` | on every 16th pass of a voyage, or every 4th |
| | | `0x1a2` Arrival check | `0x020f07a8` | `0x171` ended with route 1 |
| | | `0x1d7` Dialogue scene | `0x020f08e0` | `0x171` ended with route 3. Only stored; TEXT runs it |
| TEXT | 5 | `0x1d7` Dialogue scene | `0x020ecda4` | on entry, if `0x020dba7c` names no other segment |
| | | `0x16a` Calculate PT stats | `0x020ee1f0` | on leaving, if variable 927 is set |
| TITMENU | 5 | `0x1d6` Initialization | `0x020f15b0` | New Game |
| | | `0x36` EX initialization | `0x020f15f8` | Extra Mode |
| LOGO4 | 5 | `0x1d7` Dialogue scene | `0x020f1c70` | on leaving. Only stored; TEXT runs it |
| DEBUGMENU | 5 | `0x000` | `0x020ee358` | on entry. Only stored, probably as a harmless start |
| SPACEPORT | 6 | `0x129` Docking check | `0x020ef178` | on entry |
| | | `0x1cb` Check saving allowed | `0x020f0330` | Depart, first |
| | | `0x1a4` Departure check | `0x020efc04` | Depart, after that |
| | | `0x1ce` Construction yard | `0x020f0494` | the choice in the port |
| | | `0x1cf` Refit yard | `0x020f04d8` | the choice in the port |
| | | `0x1d1` Elevator, descent | `0x020f057c` | the way down |
| | | `0x1d2` Elevator, ascent | `0x020f0e6c` | the way up |
| | | `0x20d` Status | `0x020f091c` | the choice in the port |
| | | `0x258` Rankings | `0x020f0984` | the choice in the port |
| | | `0x162` Tavern | `0x020f0d94` | the choice in the port |
| | | `0x1d3` Blueprint | `0x020f0dd8` | the choice in the port |
| | | `0x1c2` Special event | `0x020f0e30` | the choice in the port |
| | | `0x16a` Calculate PT stats | `0x020f1d7c` | on leaving for any scene |
| PLAN | 6 | `0x1d4` Blueprint, exit | `0x020eee60` | Buy or Back |
| SAVE | 6 | `0x48` Set PT stats | `0x020f1fd0` | on entry, for each ship |
| | | `0x61` Save screen, exit | `0x020f2530`, `0x020f36a4` | leaving the list for saving |
| | | `0x21d` Load screen, exit | `0x020f2560`, `0x020f36d4` | leaving the list for loading |
| (any) | main | `0x1d6` Initialization | `0x02049b00` | loading the save of a finished game |
| SHIPMENU | 8 | `0x48` Set PT stats | `0x020ed178`, `0x020ed8c8`, `0x020ee110` | on entry for each ship, and again when ships change |
| | | `0x1cc` Shipyard, exit | `0x020ed7d0`, `0x020ed9e8`, `0x020f145c` | leaving the yard |
| FORMATION | 10 | `0x48` Set PT stats | `0x020ed0bc` | on entry, for each ship |
| | | `0x2e6` Fleet formation, exit | `0x020f0834` | Done or Back |
| HELPG | 1 | `0x254` Help G, exit | `0x020eda30` | Back |
| RANKING | 1 | `0x344` Ranking check | `0x020f0db0` | on entry |
| | | `0x391` Rankings, exit | `0x020f130c` | Back |

The other scenes start none. For what the scripts of each scene decide, see [scenes.md](scenes.md).

## Through a list of texts

HELPG and LIBRARY hold lists of groups, and store the segment of the chosen text in `0x020dba7c`. TEXT then starts there
instead of at `0x1d7`. No script calls these groups. Their titles have ＭＥＰ too.

| Scene | Address | Groups |
|---|---|---|
| HELPG | `0x020edf7c` | articles: `0x23f`, `0x24e`, `0x2f0`, `0x26c`, `0x28e`, `0x2ba`, `0xe4` |
| LIBRARY | `0x020f006c` | ships: `0x3ab`, `0xec`, `0x3aa`, `0x3ac`, `0x3a2`, `0x34a`, `0x3a7` |
| | | fighters: `0x1f3` |
| | | people: `0x2a9`, `0x2b4`, `0x298`, `0x16c`, `0x2cc` |
| | | places: `0x34d` |

## Where the title and the code disagree

- `0x9a`, Calculate fatigue, has MEP in its title, but only the script `0x171` calls it.
- `0x1ac`, Debug, has it too, but neither the program nor a script starts it. It only stops.
- `0x000` is the only group without it that the program names. DEBUGMENU needs some segment to start from, and 0 is
  the first group. It is a conversation in a tavern.
