# Automatic documentation

| Document | Contents |
|---|---|
| [script-engine.md](script-engine.md) | How scripts work, and how our interpreter was checked |
| [save-states.md](save-states.md) | Reading melonDS save states as reference data |
| [tools/script_oracle.py](tools/script_oracle.py) | Runs the original interpreter for comparison |

## Crates

| Crate | Purpose |
|---|---|
| `rom` | Finds files in the ROM |
| `script` | Script file, commands, interpreter, and listings |
| `savestate` | Emulated memory from melonDS save states |
| `tool` | Command-line program |
