# Automatic documentation

| Document | Contents |
|---|---|
| [next.md](next.md) | Where to continue, and what is open |
| [script-engine.md](script-engine.md) | How scripts work, and how our interpreter was checked |
| [scenes.md](scenes.md) | Which scenes run, how they start their scripts, and what is missing |
| [debugger.md](debugger.md) | How the debugger keeps history and answers the page |
| [save-states.md](save-states.md) | Reading melonDS save states as reference data |
| [tools/drive_page.py](tools/drive_page.py) | Tries the debugger page in a browser |
| [tools/melon](tools/melon/README.md) | Runs the original in melonDS from a script: screenshots, memory, traces |
| [tools/script_oracle.py](tools/script_oracle.py) | Runs the original interpreter for comparison |

## Crates

| Crate | Purpose |
|---|---|
| `app` | The program, `perihelion` |
| `debugger` | History of the running game, and the web page |
| `game` | Tables, ships, scenes, and the shared router |
| `rom` | Finds files in the ROM |
| `script` | Script file, commands, interpreter, and listings |
| `savestate` | Emulated memory from melonDS save states |
| `tool` | Command-line access to scripts, and comparison with the original |
