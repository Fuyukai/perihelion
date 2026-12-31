# The source of the scripts

`perihelion-tool` turns the game's script file, `/data/Event/SpaceShip.scx`, into text files that
can be read, annotated, and changed, and turns those into a script file again:

```
perihelion-tool --rom ROM decompile DIRECTORY [--replace]
perihelion-tool --rom ROM compile DIRECTORY [--output FILE]
perihelion-tool --rom ROM rename DIRECTORY NAME [NEW] [--value N]
perihelion-tool --rom ROM boolean DIRECTORY NAME [--remove]
perihelion-tool --rom ROM describe DIRECTORY NAME [ABOUT]
perihelion-tool --rom ROM comment DIRECTORY SCRIPT LINE [TEXT] [--expect LINE]
perihelion-tool --rom ROM label DIRECTORY SCRIPT SEGMENT [LABEL]
perihelion-tool --rom ROM label-exits DIRECTORY
perihelion-tool --rom ROM tidy DIRECTORY
perihelion-tool --rom ROM batch DIRECTORY [FILE]
perihelion-tool --rom ROM edit DIRECTORY [--address 127.0.0.1:7271]
```

`compile` says whether the result is the file of the game, or where the first difference is. The commands that change the
source warn of a difference, too. Renaming a value by hand in `variables.txt` causes one where scripts still use its
earlier name, above all if that name is now another value's: use `rename --value` or the editor for that.
`decompile` compiles what it wrote before it writes any file, and fails if a byte differs.

The files are extracted game data. They belong into a repository of their own, without a remote:
`script-source/` in this directory, which git ignores here.

## Files

- `scripts/KIND/NAME-NUMBER.txt`: one script each. Only the number in the file's first line counts;
  files can be renamed and moved inside of `scripts/`.
- `variables.txt`: number, kind, name, and first value of each variable. See below.
- `cutscenes.txt`, `characters.txt`, `sounds.txt`, `music.txt`: the developers' notes.

`//` starts a comment anywhere. The compiler ignores comments, empty lines, and indentation.

## Many changes at once

Every command reads and checks the whole source, which takes most of its time. `batch .` does that once for a list of
changes, from a file or the standard input:

```
# One command on each line, without the directory. Later ones go by the names that earlier ones gave.
rename ISB_HOLD BLUEPRINT
rename BLUEPRINT Owned --value 2
describe BLUEPRINT "Whether a blueprint can be bought, or is owned already."
label 0x0d7 9 leave_for_text
```

If a command fails, the error names its line and no file changes. A `comment` moves the lines below it, which matters for
the numbers in later ones; `--expect` notices.

## Names

Own names replace those of the developers everywhere in the source. An entry of `variables.txt` can say:

```
// Whether a blueprint can be bought, or is owned already.
418  constant BLUEPRINT = 32 was ISB_HOLD
     1 = InStock
     2 = Owned
```

- `was` keeps the developers' name, which the script file contains. Labels have full-width letters there;
  the source has normal ones. `VB_COM_SP` mixes both, so its exact label is in quotes.
- The comment right above is the description. The lines below name values, and scripts can use those names wherever
  a value is compared with the variable or written to it. For a constant that is a column, that means the cells.
- Names start with a capital letter. No two variables share one, and no value is called like a variable.
- `rename . ISB_HOLD BLUEPRINT` and `rename . BLUEPRINT Owned --value 2` change `variables.txt`, all scripts, and the names
  in comments. After changes to `variables.txt` by hand, `tidy .` does the same for the scripts: they may still use the
  developers' names and plain numbers. Both refuse to write anything if the script file would differ.
- `rename . BLUEPRINT --value 2` takes the name of a value away. `describe . BLUEPRINT "Text"` writes the description, and
  removes it without a text.
- `boolean . PB_AGG_HB` says that a variable is only true or false. `--remove` takes that back. See below.
- A description that starts with `Guess:` is a draft that nobody has confirmed. Only the editor gives this a meaning.

### Booleans

A line `boolean` below a variable, or below a constant that is a column, takes the place of names for 0 and 1:

```
285  number   MELEE_ONLY = 0 was PS_HB_SITU
     boolean
```

| Script file | Source |
|---|---|
| `== 1`, `== 0` | `if MELEE_ONLY {`, `if !MELEE_ONLY {` |
| `!= 1`, `!= 0` | `MELEE_ONLY != true`, `MELEE_ONLY != false`, as these are other tests in the script file |
| `= 1`, `= 0` | `MELEE_ONLY = true`, `Party[0][COLUMN] = false` |

- This is only a notation, and changes nothing about what the variable can hold. Other values can still have names.
- The command also drops the names that 0 and 1 had, and changes the scripts that use them. Without such names, writing the line by
  hand and running `tidy` does the same.
- The mark is not the kind `flag`, which is a part of the script file and which no variable has.

The debugger shows names, descriptions, values, and comments from `--scripts DIRECTORY` (or `PERIHELION_SCRIPTS`), and without it
from `script-source` in the current directory. It reads them when it starts.

## Comments

The debugger shows comments from the scripts in its program view, above the line that they are about: the next one for
a comment on its own line, and the same one for a comment at the end of a line. A comment on `} else {` or `loop {` is
about the first segment inside. What the decompiler itself writes at the ends of lines is left out (`comments.rs` writes
the scripts again to know it), so a comment there with exactly such a text is not shown.

Comments between the title of a script, its first line, and `script` say what the whole script is for. The debugger shows
them above its first segment. `describe . 0x0d7 "Text"` writes them, and removes them without a text.

`comment . 0x0d7 8 "Text"` writes a comment above line 8 of a script, in place of the one that stands there. Without a
text it removes that one. `--expect` has the line as the caller knows it: if the file has changed since, nothing is written.

Comments and descriptions can name places in other scripts by numbers: `0x26c +22` is a segment, and `0x26c` a whole script.
The editor shows the titles of those scripts instead, as links, and marks segments that do not exist. In the debugger,
segments are links. Numbers of segments do not change, unlike labels.

## Labels

`label . 0x0d7 9 leave_for_text` names segment 9 of a script: it starts with `+9 leave_for_text:` then, and jumps say
`go to leave_for_text`. Without a label, the command takes the old one away. A label belongs to its script and starts with a
small letter, unlike names of variables and values. The number stays, as the script file needs it. Jumps can go by number
or label in the source; `tidy` writes the label wherever there is one. The debugger shows labels, too,
except for segments that only end the script: it repeats those in place of the jumps.

`label-exits .` labels all segments that jumps lead to and that do nothing but return or leave for a scene:
`return_to_caller`, `leave_for_text`, `leave_for_spaceport_view_11`, with `_2` and so on if a script has several. Labels that
are there stay. It drops the decompiler's note beside those jumps, which says the same.

Under NAVI and GAME, routes have [meanings of their own](script-engine.md#routes), so labels there are `leave_for_text` for 3 in
a cruise check, or `leave_for_victory`. Before 2026-12-26, the decompiler named scenes there that the game does not go to.
`label-exits` corrects such labels and notes.

`leave for 0` ends the script and leads nowhere. Its note says what goes on: `stay in this scene`, `battle goes on`, or
`voyage goes on`. `label-exits` also writes such notes beside routes that have none. The label is still `leave_for_0`.

## The editor

`edit .` serves a page at `http://127.0.0.1:7271/` to read the scripts and to annotate them. It only reads files. Every
change runs one of the commands above, which the page shows with what it printed, so anything it does can be typed or
put into a script as well. It loads again when files have changed meanwhile, unless something is not saved.

- Left: variables, the most used first, or scripts by their folders. The filter finds guesses, and variables without an own
  name. Files can move to other folders inside of `scripts/`, as `compile` only goes by the numbers in them. The list and
  the chains go by the folders.
- Middle: a script. Click a name to see its notes, a `call` or `go to` to follow it (Back returns), and
  a line's number to write a comment above it. The buttons beside the line under the pointer do that and write labels.
- Right: a variable's name, description, and values, with how often scripts set or check each, and all its uses.
  "Only true or false" makes it a boolean.
  "Confirm" removes `Guess:` from the description, and saves other changes with it.
- **Chain** lists the scripts that call each other around the open one, within its folder. `↓` is the way on, which comes at
  the end of the script before it, `↳` is a branch, and `·` is a script of another folder. Where one variable chooses
  between the scripts, such as `FORCED_EVENT`, the list says which values each one tests for, and a number in the search
  finds the test for it.
- **+ description** beside the title says what a script is for. The lists show and search it, and a filter finds scripts without one.
- **Copy link** beside a segment copies its place for a comment.
- The title of the page names the open script, so the history of the browser does too.
- `→` behind a value, as in `FORCED_EVENT = 82`, leads to the one place that tests for it. If several do, the folder with the most
  tests of the variable counts. There is none for 0, for scratch variables (`VT_`), and where it is not clear. In the
  panel of a variable, "set" and "checked" lead to the first of those places.
- **unfold** behind a `call` shows the called script below it, and **unfold chain** does so for all scripts of the
  folder that follow, once each. Comments and labels can be written there, too.
  Each one stands in a box of its own colour, with a line at its end that says which script goes on.
- Scripts that were cut into several, because one has room for 32 segments only, are one page: each part follows
  the one before it, below a bar with its title. The files stay apart. The bar has the description, leads to the call, and
  hides the part (with Shift, all parts). **goes on below** behind the call leads to the next part. A script is the next part if
  its caller exits right after the call, or has only exits left, and its title goes on: `X` and `X 2`, `Ch.6-1` and `Ch.6-2`,
  `Module 3-2` and `Module 4`, but not `Ch.6` and `Ch.7`. Where that is wrong, **set apart** in the bar and **join** behind a
  call (under the pointer) say otherwise. The browser remembers those two, not the files.
- **Text** searches everything: what the player reads, commands, comments, and the files beside the scripts. The filter narrows
  it to one of the first three. Words are found as they stand, in capitals or not, also where a sentence or a comment goes on in
  the next line. Between slashes, they are a pattern: `/vladykin.s (forces|men)/`. Colours and `▼` do not count as text.
- Saving several changes runs them as one `batch`, so either all of them are made or none.
- Arrows left of the line numbers lead from each `go to` to the segment it names. Jumps to the same segment share one.
  Those of the line under the pointer light up, and a click on an arrow goes to its end.
- The arrow beside an `if`, `else`, or `loop` collapses it. With Shift, everything inside follows. **collapse** does
  it for the whole page, except around unfolded scripts. Going to a line opens what it is in.

The page is `crates/tool/src/edit.html`, and `edit.rs` serves it. The page reads the notation on its own, but only to show it.

The colours, and the notes on what a command does, are in `crates/script/src/highlighting.html`. The debugger shows scripts with the same
ones, so a change there shows in both. It has the notation of the listings as well, and each page draws the names itself, because they lead
to different places. `HIGHLIGHTING_PLACE` in a page is where it goes.

## Notation

| Source | Meaning |
|---|---|
| `+5:` | Segment 5 of the script starts. Every number up to the last one has to be there once |
| `+5 [21]:` | The places of its branches in the record, if they are not the usual ones. Branches with tests come first, then the last one. The game does not care which places are free |
| `if A == 1 or B == 2 {` | Two branches that lead to the same place. `\|\|` and `&&` join comparisons inside of one branch, of which there can be three |
| `if A {`, `if !A {` | `A == 1` and `A == 0`, if `A` is a boolean |
| `unless A == 1 {` | The test leads past the block. `if A != 1` would be another test in the script file |
| `check A == 1` | A test that leads where the segment goes anyway |
| `loop {`, `break`, `continue` | As usual |
| `+5 end:` | The same, with a label of the reader's |
| `go to +5`, `go to end`, `stop` | Goes on at a segment, by number or label; ends the script until the scene runs it again |
| `call 0x0e7`, `return`, `leave for 8` | Runs another script first; ends this one; leaves for a scene |
| `ignored …` | Something in the record that the game does not look at |
| `Yuri (0, 89):` | Who speaks: the place of the portrait (2 for none) and the character. The name is only for readers |
| `> text` | A line of text. `▼` waits for the player, `\` at the end leaves out the new line, `␣` is a space at the end |
| `* text` | An option of the `choose` before it |
| `{colour 2}`, `{A}` | Codes and values inside of text |
| `;` | The end of a part that the game loads on its own |
| `event 7: …`, `code "…"` | Commands without a notation of their own. The scripts have no such event, and four such codes: `c,8` twice, which does nothing, and a colour twice, with a [word in place of its number](original-bugs.md#two-hints-are-not-highlighted) |
| `A = (B + 1) / 5` | Several commands in a row that compute one variable. The variable holds every result on the way, so only one side of an operator can be a computation, and `A` itself can only stand where it is computed first |
| `A = (B / 10) * 10`, `A = (B - C) + 1` | Every step rounds down, and sums and differences stay between 0 and 32767. Brackets show where that can matter, also where usual rules would not need them |
| `A = (B) * C` | `A = B` and `A *= C` in the script file. `A = B * C` is one command there, with the same result |
| `no-op A, B, 0, 0` | Event 37. All three interpreters of the original skip it without reading its values. It looks like a leftover to watch variables. The game can [print them](debugger.md) |
| `Post[n]` | Who holds a post on the flagship |
| `OwnShip[n]` | The type of the ship in one of the player's ten places. Writing 0 removes it, and writing a type puts a new one there |
| `OwnShip[n]: order 1, place 5` | Its number in the fleet, and its place in the formation |
| `show hit of weapon A on Party[B]`, `start battle event …` | Event 38, by the kind of effect. See [battle.md](battle.md#orders-for-effects) |
| `battle effect A, B, C, 0` | Event 38 where the kind is only known when the script runs, or is not one of the constants |
| `A = is place 14 ahead` | Whether a place is still to come on the route |
| `…, unused 1`, `…, selector 0` | A value that the original does not read; an unusual way to write the same |

The editor explains commands when the pointer rests on them. `tidy .` replaces earlier spellings, such as `event 37:` and
`write native`, which are still understood (`EARLIER` in `notation.rs`). It also joins computations that go over several lines,
unless a comment stands between them or more than one has a comment. A plain number at the start keeps its own line.
`arithmetic.rs` writes and reads them.

A segment goes on at what stands after it, so moving a segment changes where others lead.

## How it works

The crate is `crates/decomp`. `file.rs` holds the contents of a script file without its layout, which
can be derived: texts and conditions follow each other in the order of their use, and the last
segment is an empty one that marks the end. `notation.rs` has one list of commands for both
directions. `variables.rs` reads and writes `variables.txt`, and `rename.rs` respells the scripts,
`annotate.rs` writes descriptions and comments, and `jumps.rs` has the labels. `writer.rs` puts the segments into blocks with `structure` of the script crate, and
`resolve.rs` finds the branches from the blocks again.

The number at 0x28 of the header is always written as 0x7e, as its purpose is unknown.

## How it was checked

- The file of the game comes back byte for byte, all 5,676,921 of them.
- So do 24 variants of it in which 5%, 30%, or all of the branches lead to random segments
  (`tools/source_variants.py`).
- Renaming variables and values, `ISB_HOLD` in 40 files among them, leaves the script file as it is.
- With all 2,096 variables marked as booleans, and with the marks removed again, it is the same as well.
- With a comment above each of the 177,764 lines, the debugger showed all of them. Those above text stood above the
  same text or its speaker, except for 2 beside a line that a script leaves open.

Changed scripts run in the original as well: see [script-fixes.md](script-fixes.md#how-they-were-checked).
