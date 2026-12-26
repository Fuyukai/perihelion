# The next phase: a debugger that explains the story

Planned on 2026-12-25. All six steps were done on 2026-12-26. It builds on the notes in `perihelion-docs/reveng/script-research`.

## What it is for

The game is so complicated that its side content is close to impossible to get without a walkthrough. The
debugger should show what there is, how to get it, and what each choice changes later. The owner knows the game
very well and wants to understand everything in it, more than its developers did.

- Nothing is hidden as a spoiler.
- Quests are only one example. Side content of every kind counts, and above all what unlocks the blueprints of ships.

## Steps

1. **Index** in `crates/script`: where each variable is written, tested, and read, and what calls each group. Table
   cells whose row is computed are marked as unknown.
2. **Links in the page**: a variable shows "Set by" and "Checked by", and a group shows "Called from". Each entry
   opens the listing at that segment.
3. **Consequences**: each option of a choice shows what only it changes, and where that is checked later. The position
   in the story (`PS_CN_EV_STEP` and the like) is listed apart, because it would drown the rest.
4. **Why not**: a branch that failed links to the writes that could have made it hold.
5. **Quests and other side content**: a file in this repository with names, stages, and objectives. It starts with Katida, the
   debts, the two deliveries, and CL-665, and goes on to blueprints. Every place that it names is checked against the ROM.
6. **Readable source**, read-only, beside the present listing, with the same segment numbers.

Later:

- A page that works as one file without a server. It needs a way to pick the ROM, saves in the browser's storage, and the names built in.
- A compiler for scripts, and the computer inside the script engine.

## What is known

Counted with `crates/script` in a program that was not kept:

- The inventory in the research notes is right, and so are the 4 writes and 19 tests of Katida's score, in 14 groups.
- Of 954 choices, 210 have options that write different variables which scripts test somewhere. This only followed
  each option up to the next branch. It found two of the three choices that count for Katida. The flower shop checks the
  money between the choice and the purchase, so the index has to follow branches.
- `SF_SENSOU_SYOU`, the choice between Kalymnos and Nova Nacio, is written once and tested 51 times in 27 groups.
- Of 671 variables that last and are both written and tested, 476 are only ever set to fixed numbers, so all their values can be listed.
- 1,083 of 4,986 table commands have a computed row.
- 5 groups have loops with several entries: 382, 711, 722, 782, and 879. Of the 634 groups without loops, 318 share
  endings between branches, so readable source needs some labels.
- 89 groups are not entered by any call or jump, and 629 segments in 30 groups cannot be reached from the first of their
  group. The program may enter them.
- Scripts set 8 `SF_` variables and never use them: `SF_YOUDOU_MISS`, `SF_W_ELITTO`, `SF_TAIKYAKU1`,
  `SF_CO_OMUS_SIR`, `SF_SEKKE_JY`, `SF_TEST_MOVIE`, `SF_C_MERIERUERA`, and `SF_SP_STER`. The program may use them.

Scripts lead to blueprints in two ways, always with a fixed row, apart from script `0x1d4`, which clears the stock:

- Events write 2 to the `HOLD` column, which hands the blueprint over. `ENTRANCE` is mostly written with it.
- The scripts that fill the shops write 1, which puts it in stock. For ships they are `0x280`, `0x235`, `0x143`, `0x361`,
  `0x23b`, `0x163`, `0x398`, and `0x3a0`.

The tab Blueprints is made from this. See [debugger.md](debugger.md#where-blueprints-come-from).

The quests are in `crates/debugger/quests.json`. See [debugger.md](debugger.md#quests).

That something is missed for good is hard to prove from scripts alone. Say so only where the evidence is complete, and
"unknown" otherwise.

## Checks

- The index agrees with a text search of all listings, for every variable. Done, with [tools/index_check.py](tools/index_check.py).
- Every group as a program does the same as its listing. Done, with [tools/source_check.py](tools/source_check.py).
- All three choices that count for Katida are found, at segments 2941, 10040, 10064, and 10079. Done.
- Playing the choices at the hotel, the hospital, and the flower shop gives 3 or 2 at segment 15035. One of these runs is
  recorded in melonDS as well.
