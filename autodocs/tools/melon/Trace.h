// Reports executed addresses and memory writes of the ARM9.

#pragma once

#include <vector>

#include "types.h"

namespace melonDS
{
class ARM;

namespace Trace
{
struct Watch { u32 Start, Size; };

extern std::vector<bool> Executed;
extern std::vector<Watch> Watches;
extern void (*OnExecute)(ARM&, u32);
extern void (*OnWrite)(ARM&, u32, u32, int);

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
