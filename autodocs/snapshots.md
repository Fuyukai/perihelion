# Our save states

The menu "States" keeps nine moments of the game, and F4 and F9 save and load the first of them ("Quick"). They work in every scene, also
in the middle of a battle or a film, on the desktop and in both browser pages. (States of melonDS are something else, see
[save-states.md](save-states.md), and cannot be loaded.)

## What is in one

`Snapshot` (`crates/debugger/src/snapshot.rs`) has two copies of the whole `Game` and says which screen is next:

- `start`, the game at the start of the current record of the history. The history begins anew with it after loading.
- `shown`, the game as it is on the screens, any number of passes later.

`Game` and everything in it derive `Serialize` and `Deserialize`. Long arrays need `#[serde(with = ...)]` from `arrays.rs`.

| Part of the file | Contents |
|---|---|
| 8 bytes | `PERISTAT` |
| 1 byte | `FORMAT` |
| MessagePack | `Heading`: the scene and the time played, for the menu, and `GameData::fingerprint` of the ROM |
| MessagePack in zlib | `Snapshot`, with the names of the fields |

A file has 8 to 22 KB, and takes about 8 ms to write or to read. Tables are written as their differences from those in the ROM (`Game::pack`), which are mostly
zeros.

## What is not in one

- **The card**: Loading a state never changes the saves of the game. `Game::unpack` puts the current card in, and the list of saves looks at it again.
- **Options and cheats**: They stay as they are.
- **Sound**: Music that already plays goes on, and other music starts from its beginning. The sound of a film starts from its beginning too, so it
  is late after loading in the middle of one. Voices and effects end.
- **Pictures that later ones depend on**: The title screen can lack its glints for a few frames after loading.

## Other versions

Since fields have names, a file is refused if a field or variant that it needs is missing, and other changes do not matter. `FORMAT` only
has to change if an old file could still be read, but the game would go on in a wrong way, such as after a number got another meaning.
Players are told to save in the game as well.

## Where they are

- On the desktop, beside the file with the saves: `perihelion.sav.state0` (Quick) to `.state8`. `--headless` writes none.
- With `--browser`, in the same files. `GET /states` gives all of them in one piece, each after its length, and `PUT /state/N` keeps one.
  One request for each made the server hang in three of eight tries.
- On the page without a debugger, in IndexedDB, as `state/0` to `state/8`. "Download saves" does not include them.

## How it was checked

`tools/digest/src/bin/states.rs` writes states at eight moments of every scene and of six battles, loads them in another session,
and plays both on for 1,500 frames with the same input. Run it after changes to the state of a scene:

```text
cd autodocs/tools/digest && cargo run --release --bin states ROM SAVE
```

On 2026-12-30 there were no differences in 276 states. The other moments were left out, as the start of one battle is contrived and ends in an endless script. Also tried on 2026-12-30: saving, loading, loading after a restart, loading while paused, and a damaged file
in the window; saving and loading in Chromium on both pages, after a reload on the one without a debugger.
