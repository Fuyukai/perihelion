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
