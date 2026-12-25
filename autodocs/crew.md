# The screen for giving people posts

The game calls the scene CHREDIT, and the player sees it as Edit Crew. `CrewEditor` in `perihelion-game` holds its state,
and `CrewEditorView` in `perihelion-view` draws it. In the original it is in overlay 9: it starts at `0x020efffc`,
its main loop is in `0x020f0250`, and `0x020f32ec` ends it. No scripts run. OK and Back both lead to SPACEPORT, with view 1.

## The crew

- The flagship has 35 posts, and `World::crew` says who has each of them. Zero is nobody.
- The list has everybody with a 1 in the column of variable 307, `ICR_APPER`, among the first 148 characters.
- Every post belongs to one of ten fields, and each field needs one value of a person. The level is the
  eleventh value, and no field needs it.
- Post 0 is the captain. It cannot be chosen, and the captain cannot get another one.
- Assign gives the chosen person the chosen post. They lose the one that they had, and whoever had the post is without one.
- Clear takes the chosen post away from its holder, and ClrAll takes away all but the captain's, after a question.
- What the player does changes the crew at once. Back restores a copy from when the scene opened.

## The screens

- The list is sorted by name or by one of the eleven values, highest first. Its order among equals is that of the
  original's quicksort, which starts from the order of the table each time.
- The button at the lower left, L, and R move the chart to the next of nine groups of posts. L goes back.
- The chart is model `A030`, which has one motion for the light around each post. The motion of a post goes on from
  where it was when the post is chosen again.
- A post can only be touched in an area 16 pixels high, of the 24 that it takes (`ASCR000.hit`). The area starts in the
  middle of its name. The upper half of the name and the picture of the person do nothing. With "Large touch areas"
  (`Input::widens_touch`) the whole row counts, 24 pixels high and with the picture.
- The small pictures are the models `A100` to `A267`, by the number of the portrait.
- The upper screen describes the person who was touched last, in the list or on the chart. After Assign it is
  the one in the list.
- Its text is one picture late, but the large portrait is not. The portrait changes one or two pictures after the choice.
- The numbers above the chart compare the person in the chosen post with the one chosen in the list.

If the holder of the chosen post is not in the list, the original leaves an old number there, often the experience of
somebody else. Ours shows 0. This took a change in memory to see.

## State

| Address | Contents |
|---|---|
| `0x020dbc50` | The crew, 35 words |
| `0x020dbcdc` | The copy for Back |
| `0x027e0100` | Whether the changes are kept |
| `0x020f3380` | The chosen post |
| `0x020f3860`, `+ 0x30`, `+ 0xc` | Where the chart goes, where it is, and whether its knob is held |
| `0x020f3860 + 0x44`, `+ 0x28`, `+ 0x14` | The same for the list |
| `sp + 0x14` | Pictures until the portrait changes |
| `sp + 0x20` | The last group of posts |
| `sp + 0x28` | The chosen row |
| `sp + 0x38` | Address of the list, 36 bytes for each person |
| `sp + 0x48` | Whether the upper screen describes the holder of the post |
| `sp + 0x58`, `0x60` | What the list is sorted by, and whether the menu for that is open |
| `sp + 0x68` | What the scene does: 0, or 5 and 4 while it asks |
| `sp + 0x54`, `0x50`, `0x18` | The question, its answer, and how far it has slid in |

In the main loop, `sp` is `0x027e35c0`.

## How it was checked

| Recording | Passes |
|---|---|
| Choosing in the list and on the chart, and Assign | 170 |
| Sorting | 406 |
| Both knobs, buttons, and groups of posts | 467 |
| Every button and question, and OK | 922 |
| Back after a change | 228 |
| An early crew of four, with empty posts | 569 |
| Two people, with empty rows | 397 |
| The holder of a post is not in the list | 349 |

State and geometry are the same in every pass, and so are the pictures, except for that number in the last recording, and for the
last copy before the scene changes, as in all scenes. The sounds were compared in four of the recordings and are the same. After
leaving, the variables and tables are the same.

The recordings start at space ports, in state 7 of `save-1` and in an early state there. For the last two, people were
taken off the list in the memory of the original. The probe is

    exec 0x020efffc
    exec 0x020f0b20
    show 0x027e0060 0x100
    show 0x027e35c0 0x90
    show 0x020f3860 0x50
    show 0x020f3380 4
    show 0x020dbc50 0x8c
    show LIST 0x630

where `LIST` is what `sp + 0x38` holds, with room for one row more than there are people.
[tools/crew_trace.py](tools/crew_trace.py) condenses the trace, and `perihelion-tool crew` replays that, from a state
inside the scene. Overlays share their memory, so the first address can also be reached in the space port.

In our window, a post was given to somebody else with touches, and was kept after OK.
