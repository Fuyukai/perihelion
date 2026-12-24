# Debugger

`perihelion --rom ROM [--names DIR] [--address HOST:PORT] [--save FILE] [--headless]` opens the
window, and serves one page. With `--headless` there is only the page, and nothing plays or is saved.

- `History` keeps a record per step, and a copy of the game every 64 steps. An
  earlier moment is recreated from the nearest copy, by repeating the recorded
  choices. This relies on the game being deterministic.
- The last record has not happened yet. It shows what the next step will do.
- Making a different choice at an earlier moment discards everything after it.
- All of what the page shows is worked out in `view.rs`. The page only draws it.

| Request | Answer |
|---|---|
| `POST /do` with `{"do": "step"}` and the like (`Request`) | The view of the moment |
| `GET /revision` | A number that changes when the page has to look again |
| `GET /groups` | Numbers and names of all script groups |
| `GET /group/N` | Listing of a group, by decimal number |

## Playing

`Session` owns the running game, and both the window and the page use it.

- The window calls `frame` 59.8261 times a second, with the player's input. In dialogue,
  on the star map, on voyages, at space ports, and in the list of saves, that is one pass of the scene, which draws one of the two screens. For each segment
  that ends, the history moves on by one step.
- Scripts of other scenes run through at once, until they need the player or leave.
- When a scene is entered, the shown game is recreated from the history, so the history
  decides if the two ever differ.
- Moving through the history pauses the game. The window then shows that moment as it
  looks once it waits for the player. Playing from there starts the segment anew.
- The page asks for the revision four times a second, and marks the lines on screen.
- Scenes that are not drawn show their name and choices as buttons.
- Keys: Z for A, B for B, Enter for Start, Q for L, W or X for R, A for Y, and the arrows for Up and Down.
  A click on the lower screen is a touch.

On 2026-12-24, four runs with random input from New Game were compared with the replay
in the history. Every segment ended in the same way, and no variable differed when a
dialogue scene was left.

The names directory holds `script-group-names-en.txt` and `scene_names.json`.

On 2026-12-23, the views of all 2,397 steps from New Game to MAP3 were recorded
while stepping forward, and again while going back. Apart from the moments with a
choice, which look different once it is made, there were no differences.
