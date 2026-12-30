"""Counts the records that each page of dialogue needs in the original.

Usage: page_sizes.py ROM [COUNT]
Prints the largest pages, then those with text below the third line, which is
off the screen. Lines that wrap are not counted. Needs the `unicorn` package.
"""

import struct
import sys

from script_oracle import script_file

TEXT_OFFSETS = 0x58
PAGE_ENDS = (b"r]", b"z]")
INSERTIONS = (b"[\\e,9,", b"[\\e,10,", b"[\\e,58,")
# The buffer for inserted names and numbers has 32 bytes, with a zero at the end.
INSERTION_LIMIT = 15
SCREEN_LINES = 3


def pages(text):
    """Splits a segment where the original does."""
    while text:
        end, code = len(text), text.find(b"[\\")
        while code >= 0:
            if any(mark in text[code + 2 : code + 6] for mark in PAGE_ENDS):
                end = text.index(b"]", code + 2) + 1
                break
            code = text.find(b"[\\", code + 2)

        yield text[:end]
        text = text[end:]


def measure(page):
    """Returns the characters, codes, insertions, and lines with text of a page."""
    characters, codes, insertions, line, lines, at = 0, 0, 0, 1, 0, 0

    while at < len(page):
        if page[at] in b"\n\r":
            at += 1
            continue

        if page[at : at + 1] != b"[":
            characters += 1
            lines = line
            at += 2
            continue

        end = page.index(b"]", at) + 1
        code = page[at:end]
        codes += 1
        insertions += code.startswith(INSERTIONS)
        line += code == b"[\\n]"
        at = end

    return characters, codes, insertions, lines


def main():
    with open(sys.argv[1], "rb") as rom:
        script = script_file(rom.read())
    limit = int(sys.argv[2]) if len(sys.argv) > 2 else 10

    found = []
    for segment in range(struct.unpack_from("<I", script, 8)[0]):
        offset = struct.unpack_from("<I", script, TEXT_OFFSETS + segment * 4)[0]
        if not offset:
            continue

        text = bytes(script[offset : script.index(b"\0", offset)])
        for number, page in enumerate(pages(text)):
            characters, codes, insertions, lines = measure(page)
            records = characters + codes + insertions * INSERTION_LIMIT
            found.append((records, segment, number, characters, codes, insertions, lines, b"[\\y" in page))

    found.sort(reverse=True)
    print(f"{len(found)} pages")
    for records, segment, number, characters, codes, insertions, *_ in found[:limit]:
        print(f"{records} records: segment {segment}, page {number}, {characters} characters, {codes} codes, {insertions} insertions")

    tall = sorted((page[1], page[2], page[6]) for page in found if page[6] > SCREEN_LINES and not page[7])
    print(f"{len(tall)} pages with more than {SCREEN_LINES} lines")
    for segment, number, lines in tall:
        print(f"    segment {segment}, page {number}: {lines} lines")


main()
