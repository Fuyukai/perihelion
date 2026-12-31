# Planned fixes in the scripts

Bugs that have to be fixed in the scripts themselves, so that the fix works in the port, and in a patched ROM on an
emulator or a real DS. Nothing here is done. It waits for the system for patching scripts. See
[script-source.md](script-source.md) for how scripts are compiled.

## Two hints that should be yellow

[The bug](original-bugs.md#two-hints-are-not-highlighted): the colour is the word `”黄”` instead of a number. In the source of
the scripts, this is `code "f,00000,2,\x81h\x89\xa9\x81h"`, and has to become `{colour 2}` in the text after it. Both places
already end with `{colour 0}`.

| Script | Text |
|---|---|
| Tavern on Driutesk, `0x237` +15 | "Now remember, these pirates usually show up …" |
| Tutorial, `0x1f5` | "Now, let's practice using the Forward command …" |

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
