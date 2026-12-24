// Reports executed addresses and memory writes of the ARM9, and what the 3D engine and the sound chip do.

#pragma once

#include <vector>

#include "types.h"

namespace melonDS
{
class ARM;
class GPU;

namespace Trace
{
struct Watch { u32 Start, Size; };

extern std::vector<bool> Executed;
extern std::vector<Watch> Watches;
extern void (*OnExecute)(ARM&, u32);
extern void (*OnWrite)(ARM&, u32, u32, int);
extern void (*OnGeometry)(u8, u32);
extern void (*OnVBlank)();
extern void (*OnRender)(GPU&);
extern void (*OnSoundWrite)(u32, u32, int);
extern void (*OnSoundMix)(s16, s16);

inline void Execute(ARM& cpu, u32 address)
{
    if (Executed[(address >> 1) & 0xFFFFFF]) OnExecute(cpu, address);
}

inline void Write(ARM& cpu, u32 address, u32 value, int size)
{
    for (const Watch& watch : Watches)
        if (address - watch.Start < watch.Size) OnWrite(cpu, address, value, size);
}
}
}
