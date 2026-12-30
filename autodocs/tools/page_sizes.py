"""Counts the records that each page of dialogue needs in the original.

Usage: page_sizes.py ROM [COUNT]
Prints the largest pages. Needs the `unicorn` package.
"""

import struct
import sys

from script_oracle import script_file

TEXT_OFFSETS = 0x58
PAGE_ENDS = (b"r]", b"z]")
INSERTIONS = (b"[\\e,9,", b"[\\e,10,", b"[\\e,58,")
# The buffer for inserted names and numbers has 32 bytes, with a zero at the end.
INSERTION_LIMIT = 15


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
    """Returns the characters, codes, and insertions of a page."""
    characters, codes, insertions, at = 0, 0, 0, 0

    while at < len(page):
        if page[at] in b"\n\r":
            at += 1
            continue

        if page[at : at + 1] != b"[":
            characters += 1
            at += 2
            continue

        end = page.index(b"]", at) + 1
        code = page[at:end]
        codes += 1
        insertions += code.startswith(INSERTIONS)
        at = end

    return characters, codes, insertions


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
            characters, codes, insertions = measure(page)
            records = characters + codes + insertions * INSERTION_LIMIT
            found.append((records, segment, number, characters, codes, insertions))

    found.sort(reverse=True)
    print(f"{len(found)} pages")
    for records, segment, number, characters, codes, insertions in found[:limit]:
        print(f"{records} records: segment {segment}, page {number}, {characters} characters, {codes} codes, {insertions} insertions")


main()
