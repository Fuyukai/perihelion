# Scripted melonDS

Runs the original game in the melonDS 1.1 core, without a window. It steps by
frames, so the same script always gives the same images and memory. Use it for
reference screenshots and to see what the original writes, and when.

    autodocs/tools/melon/build.sh SOME_DIRECTORY
    SOME_DIRECTORY/build/melon-script ROM < SCRIPT

melonDS is fetched at tag 1.1, because later versions reject our save states.
`trace.patch` adds the calls that report execution and writes.

| Command | Effect |
|---|---|
| `load PATH` / `save PATH` | Load or save a state |
| `card PATH` | Insert a `.sav` file as the card. Use it before the first `run` |
| `run FRAMES` | Run |
| `record FRAMES PREFIX` | Run, saving a screenshot of each frame as `PREFIX00000.ppm`, with the number that `exec` reports |
| `geometry PREFIX` | From now on, write what the 3D engine does: commands and registers to `PREFIXgx`, and for each frame the raw picture to `PREFIX00000.3d` and changed texture memory to `PREFIX00000.vram` |
| `sound PREFIX` | From now on, write every change to the sound registers to `PREFIXwrites`, and the samples to `PREFIXmix` |
| `call AT TARGET ARGS...` | The next time that the ARM9 reaches `AT`, call the function `TARGET` first |
| `keys A Start ...` | Hold exactly these keys; none if empty |
| `touch X Y` / `release` | Touch screen |
| `shot PATH` | Save both screens, top first, as a 256x384 PPM |
| `read ADDRESS SIZE` | Print memory as the ARM9 sees it |
| `dump ADDRESS SIZE PATH` | Save memory |
| `poke ADDRESS VALUE SIZE` | Write a value of up to four bytes |
| `exec ADDRESS` | Report each time the ARM9 executes this address |
| `show ADDRESS SIZE` | Add this memory to every `exec` report |
| `watch ADDRESS SIZE` | Report ARM9 writes here. DMA and block copies by the BIOS do not count |
| `clear` | Forget all `exec`, `show`, and `watch` addresses |

Without `load`, the game starts from its boot logos, with an empty card unless `card` gives one. Nothing is ever saved to
the cartridge.
