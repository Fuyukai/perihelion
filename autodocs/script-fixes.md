# Fixes in the scripts

Bugs that have to be fixed in the scripts themselves, so that the fix works in the port, and in a patched ROM on an
emulator or a real DS.

| Fix | State |
|---|---|
| [Two hints that should be yellow](original-bugs.md#two-hints-are-not-highlighted) | Done, `yellow-hints.txt` |
| [Scripts that call each other in circles](#scripts-that-call-each-other-in-circles) | Planned. Needs edits for calls and jumps |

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
- Fixes contain no text of the game, so they can be published.
- All changes refer to the original, so several fixes can change the same segment. Only the same code cannot be changed twice.
- Segments are never added, removed, or moved, since saves, save states, and notes go by their numbers.
- A fix that does not fit is left out as a whole.

`Patcher` changes the bytes of the script file, and corrects the places of all that comes after. It does not use the compiler, whose tables of
Japanese letters would make the game for browsers larger. Both give the same bytes, see below.

**In the port**, `Start::data` applies them while loading, on the desktop and in browsers. The option "Fix script bugs"
(`Settings::fixes_scripts`) is on by default, and counts from the next start. If a fix does not fit, the terminal says so and the
game goes on without it. This also happens with a ROM that is patched already. Save states work with and without fixes, as
`GameData::fingerprint` goes by the ROM. `GameData::load` has no fixes, so all comparisons with the original go without them.

**In a ROM**: `perihelion-tool --rom ROM patch OUTPUT` fails if any fix does not fit. The file stays at its place in the ROM. It could grow
until the next file starts, and `Rom::with_file` fails beyond that.

Not known: whether the European version has the same scripts. Only the USA version has been tried.

## How they were checked

On 2026-12-31, for the hints:

- The script file in the patched ROM is, byte for byte, what `compile` makes from a copy of the source with the same changes.
- The patched ROM starts in melonDS. Both hints are yellow, all other text and its colours are as before, and the scripts go on.
  A save state from the original ROM may still have parts of the old script in memory, so start the patched one from the beginning.
- `perihelion-tool --rom PATCHED dialogue` matched that recording of the tutorial (segment 7998) on all 3,282 passes. With the original ROM, 228 differ.

## Scripts that call each other in circles

[The bug](original-bugs.md#too-many-talks-with-a-bartender-lock-up-the-game): each round leaves entries on the stack of
callers, which holds 127. The port has no such limit, so this only matters for a patched ROM. The owner's plan of 2026-12-28 is to use the jump to a group, which replaces the current
script instead of adding an entry. No segment of the original uses it, but its interpreter supports it.

How it works, read at `0x01ff8910` and not yet tried with a changed script: bit `0x04` of the byte at `0x19` of a
segment's record asks for a jump, and the group is the signed 16-bit number at `0x10`. For a call, the group is at
`0x12`.

A jump can replace a call that has no branches after it, or whose target never returns. In this table, `+6` is the
segment within the group.

| Circle | What to change |
|---|---|
| ENR headquarters | `0x02a` +8 and +12, `0x128` +6 and +27, `0x397` +8, `0x39a` +8: none has branches, so all can jump. This ends the lockup at the shop |
| Taverns on Chios and Volos | See below |
| Prison on Lari | `0x338` +12, which calls `0x338` itself, adds the entries. It has a branch after it, so first check that the inner one never has to return there |
| Tavern on Dodecanese | `0x2f8` +2, +8, +10, and +12 have no branches, and `0x2f8` never returns, so the calls to it can jump too. Harmless today |
| Asking about Ian and Minas | All six calls have no branches. Harmless today |
| East wing, and Faz Mati | Nothing needed |

### Chios and Volos

Jumps alone don't empty the stack there. `0x340` has to call `0x2f7`, since the bartenders of other places return, so
each talk would still leave one entry instead of four. From reading, that no longer locks up, because the entry leads
back to the menu.

A cleaner way, not tried either:

1. `0x2f7` +8 and +15 jump to the bartenders, `0x03c` and `0x38c`.
2. `0x03c` +6 and `0x38c` +6 return, instead of calling the tavern again. That leads back to the menu in `0x340`.
3. The same two segments no longer set `BARTENDER_RETURN`. Only the tavern clears it, so the next visit would
   otherwise skip its beginning.

### How to check a fix

Run the original in [tools/melon](tools/melon/README.md) with the patched ROM, and watch the number of entries at
`0x020ddea0`. The entries follow it, as segments of four bytes each. The next segment is the half word at `0x027e028e`.
Choices only react to touches, and only once the menu is complete.

- Chios, place 30: 31 talks with the bartender, then the friends. Again with Rhea. Volos is place 28.
- ENR headquarters: 63 trips to the second floor, then the first floor, with `LENNOX_GIFT` set.
- Prison: 130 returns to Yuri's cell, the talk that starts the escape, then the east cell block.
- After each, the number of entries should not have grown with the rounds.
