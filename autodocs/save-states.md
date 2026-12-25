# Save states

melonDS 1.1 writes state version 13.0. A state is a list of named sections, each
with a 16-byte header, and can be read without running the emulator. It holds
main memory, both tightly coupled memories, the memory of the card (`NDCS`), video memory with its bank mapping,
and the state of the 3D hardware, including matrices. It does not hold the final
image, so screenshots have to be taken by running the state in
[tools/melon](tools/melon/README.md).

The active scene is the word at `0x020DBA40`. It matched all seven reference
states:

| State | Scene |
|---|---|
| 1 | SPACEPORT |
| 2 | TEST, after RESULT |
| 3 | TITMENU |
| 4 | TEST, before ENCOUNTER |
| 5 | NAVI |
| 6 | TEST, a different segment from 2 and 4 |
| 7 | MAP3 |

## Later states

`save-1` in `perihelion-docs` has states of version 7.1, from a development build of early 2021. melonDS 1.1
refuses them, and changing the number is not enough: many sections have another layout.
[tools/upgrade_state.py](tools/upgrade_state.py) converts them, with any state of version 13.0 from the same game
as a template:

    upgrade_state.py TEMPLATE OLD NEW

The results are in `save-1/version-13`. All seven run for 660 frames, and all but the last have been used with touches.

| State | Scene | Place, and what it offers |
|---|---|---|
| 1 | SPACEPORT | Popash: Tavern, Module Co. |
| 2 | SPACEPORT | Jardeno: Edit Crew, Edit Fleet, Status, Ranking |
| 3 | SPACEPORT | "??? Sector", with nothing but Depart, which leads to MAP3 |
| 4 | SPACEPORT | Ketrzyn: Tavern |
| 5 | MAP3 | Annon, area 5. Endgame, five ships in the fleet |
| 7 | SPACEPORT | Hydrus: CTA, Shipyard, Remodeling, Battle Sim. Right before the last chapter, five ships in the fleet |
| 8 | TEXT | the start of the story |

- The first three frames can show a broken 3D picture. Compare from the fourth on.
- Until 2026-12-25 the converter left a limit of 0 for polygons of a single dot, where a DS has `0xffffff`.
  A few pixels at the edges of models then differed. States from before that have to be converted again.
- The clock has the time of the template, and the wireless hardware is not converted.
- The ARM7 waited in the BIOS, whose code differs between the original and the free one. The converter finishes that
  call, so the states should not depend on which BIOS runs. In state 3 the ARM7 was busy, and the call to finish is
  that of its idle thread, whose registers are in memory.
