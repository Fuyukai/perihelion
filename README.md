# Project Perihelion

Perihelion is a native reimplementation of the Nitro game Infinite Space (2009), written in Rust.
This started as a port primarily for debugging and analysis but evolved into a real reimplementation
eventually. You can run it either as a desktop program or on a browser!

See https://perihelion.sailor.li for more information.

## Playing

You need to dump a copy of either the USA or the European ROM of the game for Perihelion to 
function, either `C6CE` or `C6CP`. The Japanese rom has an entirely different layout for its ARM9
code which we extract some tables from, so it won't function (it's likely that it also draws things
differently too, but I haven't analysed it in detail).

If you put your dump in the same directory as the executable, it'll automatically pick it up; if you
run it with no arguments then it'll load as a regular desktop app. Alternatively, if you run with
`--browser` then the game will be playable in your web browser, at http://127.0.0.1:7270.

## Debugger

Perihelion comes with a *web-based debugger* for analysing the game as it plays. Run with
`--debugger` to launch it on port 7270; `--address` changes that. Together with `--browser`, the game
is on the same page as the debugger. This is mostly for looking at the state of the script engine, as
well as various viewers for the file formats.
