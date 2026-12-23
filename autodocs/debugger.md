# Debugger

`perihelion --rom ROM [--names DIR] [--address HOST:PORT]` serves one page.

- `History` keeps a record per step, and a copy of the game every 64 steps. An
  earlier moment is recreated from the nearest copy, by repeating the recorded
  choices. This relies on the game being deterministic.
- The last record has not happened yet. It shows what the next step will do.
- Making a different choice at an earlier moment discards everything after it.
- All of what the page shows is worked out in `view.rs`. The page only draws it.

| Request | Answer |
|---|---|
| `POST /do` with `{"do": "step"}` and the like (`Request`) | The view of the moment |
| `GET /groups` | Numbers and names of all script groups |
| `GET /group/N` | Listing of a group, by decimal number |

The names directory holds `script-group-names-en.txt` and `scene_names.json`.

On 2026-12-23, the views of all 2,397 steps from New Game to MAP3 were recorded
while stepping forward, and again while going back. Apart from the moments with a
choice, which look different once it is made, there were no differences.
