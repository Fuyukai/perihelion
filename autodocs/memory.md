# How the original uses its memory

Infinite Space has a heap of 2,984 KiB, and half of it is gone before any scene loads. Four blocks take 1,504 KiB:
a list of 26,588 files, the branches of the whole story, and a text buffer that is at least 98% waste.

Measured on 2026-12-30, in the US version. [tools/heap.py](tools/heap.py) prints the figures for any save state.

## The heap

There is one main heap, from `0x020f6000` to `0x023e0000`, run by the allocator of Nintendo's SDK. This was read from
the code of `OS_AllocFromHeap` (`0x02041ea0`), `OS_FreeToHeap` (`0x02041f44`), and the functions that set it up:

- The word at `0x020e6b78` points to the heap information (`0x020f5fe0`): current heap, number of heaps, start, end,
  and descriptors, a word each. A descriptor has the size, the first free block, and the first used block.
- A block starts with a header of 32 bytes: previous, next, and size, which includes the header. Sizes are rounded up
  to 32. A remainder below 64 bytes stays with the block.
- The first free block that is large enough is used. Freed blocks are joined with free neighbours.

In all 14 save states, the free and used blocks together cover the heap exactly.

## How much is free

| Scene | Source | Free (KiB) | Largest free block (KiB) |
|---|---|---|---|
| Title menu | 1 state | 949 | 921 |
| Dialogue | 4 states | 879 to 895 | 861 |
| Dialogue with a 3D scene | melonDS | 531 | 531 |
| Space port | 6 states | 649 to 775 | 594 to 772 |
| Star map | 2 states | 388 and 673 | 388 and 657 |
| Voyage | 1 state | 396 | 396 |
| Battle, one ship on each side | melonDS | 287 | 287 |

- The states are those in [save-states.md](save-states.md). The star map with 388 KiB is the endgame, with five ships.
- The rows from melonDS continue from state 4 of the first table there, without the battle tutorial. Memory was read every 30 frames,
  so shorter peaks can be missing.
- There is little fragmentation: at most 82 KiB are free outside the largest block.

## The four large blocks

They are at the same addresses in every state. Addresses are those of the contents, after the header.

| Address | Size (KiB) | Contents |
|---|---|---|
| `0x020f6020` | 523 | Tables of all files on the cartridge |
| `0x0228b8c0` | 440 | Characters of the dialogue |
| `0x02202240` | 418 | All segments of the script |
| `0x0226ab60` | 123 | All conditions of the script |

### The file tables

This is the first allocation after the start. It holds the two tables of the ROM's file system, identical to the
ROM: 212,704 bytes with the start and end of each file, then 322,834 bytes of names. The usual purpose of loading them is to open files without
reading the tables from the cartridge each time.

They are this large because there are 26,588 files. 16,975 are in `/data/Cg/Scene` alone.

### The characters

The buffer has 10,240 records of 44 bytes, one for each character or control of a text. It is allocated once, and
never cleared. The scene uses it from the start for each text.

At most the first 7.3 KiB had been written in any state, about 170 characters. The rest still holds pieces of `SpaceShip.scx`,
left from loading the script during the start. A longer text would have replaced them, so this covers everything shown
since the console was turned on, not just the text on screen.

**181 records, 7.8 KiB, would be enough for the shipped script.** The largest of its 57,183 pages needs 180, and one more
is needed because the text of hidden choices is written to the next record and then dropped. 256 records would take
11 KiB, leave room to spare, and free 429 KiB.

- The layout (`0x020372f8`) starts at the first record for each page, and makes one record for each character and each
  code. It does not check the size of the buffer. Nothing else calls it than the loader of dialogue (`0x02033d58`).
- [tools/page_sizes.py](tools/page_sizes.py) counts this for every page. It assumes 15 characters for each inserted
  name or number, the most that fits, and that every choice is shown. Its way of counting gave the original's own count
  in all 14 save states.
- The four largest pages with text were also run in melonDS, and needed 180, 172, 171, and 170 records, as computed:
  segments 9543, 7313, 10571, and 1865.
- One page without text needs 170 records too, for its codes alone: the first of segment 8738.

The size probably comes from the buffer for the text of a page, at `0x020de718`. That has 10,240 bytes, and the list
has 10,240 records, one for each byte. But a character takes two bytes, so 5,120 records would do for any page
without insertions. The longest page has 3,301 bytes.

### The segments and conditions

Both are copied from `SpaceShip.scx`. Commands and text, most of the file's 5.4 MiB, are loaded only when a segment
runs. See [script-engine.md](script-engine.md) for what segments and conditions do.

**Conditions**: 7,873 records of 16 bytes, with room for three comparisons each.

- Only 3,471 are distinct. Sharing the equal ones would reduce 123 KiB to 54. Segments refer to conditions by
  number, so the format allows this already. As shipped, every condition is used by exactly one branch.
- In 5,817 (74%), the operands of the second and third comparison are all zero.

**Segments**: 15,295 records of 28 bytes, all distinct, but with much unused space.

- Each has room for the numbers of four conditions, 8 bytes. 9,592 segments (63%) have no condition, and none has
  four, so the fourth takes 30 KiB for nothing.
- Each has 4 bytes for the address of its commands once loaded, 60 KiB in total, although few are loaded at a time.
- The last two bytes are always zero, another 30 KiB. This is probably padding: the fields end after 26 bytes, and the
  address makes the compiler round the size up to a multiple of 4.

## Still open

- Battles between large fleets were not measured. In state 7 of `save-1`, right before the last chapter, old data reaches to
  53 KiB below the end of the heap. So the heap was probably almost full at some point, but the scene is not known.
- The smaller blocks were not identified.
