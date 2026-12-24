"""Compares what the original's sound chip did with what ours does.

Usage: sound_compare.py ORIGINAL_PREFIX OUR_PREFIX [--from SAMPLE] [--show COUNT]
ORIGINAL_PREFIX is what `sound` was given in a script of `melon`, and OUR_PREFIX what
`perihelion-tool sound --out` was given. The original's recording should start from silence
and play the same things. Both are aligned at the first sound that starts. `--from` skips
the original's recording up to a sample. Only the time that both recordings cover counts.
"""

import argparse
import os
import struct
from array import array
from collections import defaultdict

SHIFTS = [0, 1, 2, 4]


def original(prefix, start):
    """Returns the changes to each channel as (time, kind, values)."""
    data = open(prefix + "writes", "rb").read()
    registers, plays, found = bytearray(0x100), [False] * 16, defaultdict(list)
    kept = {}

    def field(channel, offset, size):
        return int.from_bytes(registers[channel * 16 + offset : channel * 16 + offset + size], "little")

    for offset in range(0, len(data), 24):
        time, _, address, value, size, digest = struct.unpack_from("<6I", data, offset)
        if address >= 0x04000500:
            continue
        channel, register = (address >> 4) & 15, address & 15
        registers[address & 0xFF : (address & 0xFF) + size] = value.to_bytes(size, "little")
        if time < start:
            continue

        control = field(channel, 0, 4)
        now = {
            "period": (0x10000 - field(channel, 8, 2),),
            "volume": (control & 0x7F, SHIFTS[control >> 8 & 3]),
            "pan": (control >> 16 & 0x7F,),
        }
        if digest:
            form = control >> 29 & 3
            source = f"{digest:08x}" if form < 3 else f"square{control >> 24 & 7}" if channel < 14 else "noise"
            values = (source, *now["period"], *now["volume"], *now["pan"])
            found[channel].append((time, "start", values))
            plays[channel] = True
        elif register == 0 and size == 4 and not control >> 31:
            if plays[channel]:
                found[channel].append((time, "stop", ()))
            plays[channel] = False
        elif plays[channel]:
            for kind, values in now.items():
                if kept.get((channel, kind)) != values:
                    found[channel].append((time, kind, values))
        for kind, values in now.items():
            kept[channel, kind] = values
    return found


def ours(prefix):
    found = defaultdict(list)
    for line in open(prefix + "log"):
        time, channel, kind, *values = line.split()
        values = tuple(value if kind == "start" and not index else int(value) for index, value in enumerate(values))
        found[int(channel)].append((int(time), kind, values))
    return found


def loudness(prefix, start, length):
    """Returns the mean square of each stretch of 1024 samples."""
    samples = array("h")
    samples.frombytes(open(prefix + "mix", "rb").read()[start * 4 : (start + length) * 4])
    return [sum(value * value for value in samples[at : at + 2048]) / 2048 for at in range(0, len(samples), 2048)]


def first(found):
    return min((event[0] for events in found.values() for event in events if event[1] == "start"), default=0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original")
    parser.add_argument("ours")
    parser.add_argument("--from", dest="start", type=int, default=0)
    parser.add_argument("--show", type=int, default=5)
    arguments = parser.parse_args()

    theirs, mine = original(arguments.original, arguments.start), ours(arguments.ours)
    shifts = first(theirs), first(mine)
    common = min(
        os.path.getsize(prefix + "mix") // 4 - shift
        for prefix, shift in zip((arguments.original, arguments.ours), shifts)
    )
    # A stop that a new start follows at once is only a matter of order.
    differences, total = 0, 0
    for channel in range(16):
        lists = []
        for found, shift in zip((theirs, mine), shifts):
            events = [(time - shift, kind, values) for time, kind, values in found[channel]]
            lists.append([event for event in events if event[1] != "stop" and 0 <= event[0] < common])

        length = min(len(lists[0]), len(lists[1]))
        total += length
        for index in range(length):
            a, b = lists[0][index], lists[1][index]
            if a[1:] == b[1:] and abs(a[0] - b[0]) <= 180:
                continue
            differences += 1
            print(f"channel {channel}, event {index} of {len(lists[0])} and {len(lists[1])}")
            for name, events in zip(("original", "ours"), lists):
                print(f"  {name}:", *events[max(0, index - 1) : index + arguments.show])
            break
        else:
            # What is left over may lie just beyond the end of the other recording.
            left = max(lists, key=len)[length:]
            if any(event[0] < common - 180 for event in left):
                differences += 1
                print(f"channel {channel}: {len(lists[0])} events in the original, {len(lists[1])} in ours")

    a, b = (loudness(prefix, shift, common) for prefix, shift in zip((arguments.original, arguments.ours), shifts))
    level = (sum(b) / max(sum(a), 1)) ** 0.5
    apart = sum(abs(x**0.5 - y**0.5) for x, y in zip(a, b)) / max(sum(x**0.5 for x in a), 1)
    print(f"{differences} channels differ, {total} events compared in {common / 32768:.1f} s")
    print(f"loudness: ours is {level:.4f} of the original, stretches are {apart:.2%} apart")


if __name__ == "__main__":
    main()
