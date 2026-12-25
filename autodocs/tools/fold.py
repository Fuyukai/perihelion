"""Folds the disassembly of a function into short statements, where Ghidra cannot see through it.

Usage: fold.py SAVE_STATE ADDRESS [NAMES] > OUTPUT
NAMES has an address and a name on each line. Needs the `capstone` package.

Registers are replaced by what they hold, up to the next label. `[27e0100]` is memory, `s54` is
the stack at 0x54, and `v12` what a call returned. Conditions with a `u` compare without signs.
Switches through `addls pc` and `ldrls pc` are followed.
"""

import re
import sys
from dataclasses import dataclass, field

from capstone import CS_ARCH_ARM, CS_GRP_JUMP, CS_MODE_ARM, Cs
from capstone.arm import ARM_CC_AL, ARM_INS_BL, ARM_INS_BLX, ARM_OP_IMM, ARM_OP_MEM, ARM_OP_REG, ARM_SFT_INVALID

from disassemble import Memory

CONDITIONS = {
    "eq": "==", "ne": "!=", "hs": ">=u", "lo": "<u", "mi": "< 0 of", "pl": ">= 0 of", "hi": ">u", "ls": "<=u",
    "ge": ">=", "lt": "<", "gt": ">", "le": "<=",
}
SHIFTS = {1: ">>", 2: "<<", 3: ">>>", 4: "ror", 6: ">>", 7: "<<", 8: ">>>", 9: "ror"}
LIMIT = 100


@dataclass(frozen=True)
class Value:
    text: str
    number: int | None = None
    stack: int | None = None
    reads: frozenset = frozenset()

    @property
    def is_fixed(self):
        return self.number is not None or self.stack is not None


def number(value):
    value &= 0xFFFFFFFF
    signed = value - (1 << 32) if value >> 31 else value
    text = str(signed) if abs(signed) < 1024 else f"{value:#x}"
    return Value(text, value)


def stack(offset):
    return Value(f"&s{offset:x}", None, offset)


def signed(value):
    return value - (1 << 32) if value >> 31 else value


OPERATIONS = {
    "+": lambda a, b: a + b, "-": lambda a, b: a - b, "*": lambda a, b: a * b, "&": lambda a, b: a & b,
    "|": lambda a, b: a | b, "^": lambda a, b: a ^ b, "<<": lambda a, b: a << b if b < 32 else 0,
    ">>>": lambda a, b: a >> b if b < 32 else 0, ">>": lambda a, b: signed(a) >> min(b, 31),
    "&~": lambda a, b: a & ~b,
}


def combine(symbol, left, right):
    if left.number is not None and right.number is not None and symbol in OPERATIONS:
        return number(OPERATIONS[symbol](left.number, right.number))
    if symbol in "+-" and left.stack is not None and right.number is not None:
        return stack(left.stack + (signed(right.number) if symbol == "+" else -signed(right.number)))
    if right.number == 0 and symbol in ("+", "-", "<<", ">>", ">>>", "|"):
        return left
    if left.number == 0 and symbol in ("+", "|"):
        return right
    if symbol == "<<" and right.number is not None and right.number < 16:
        symbol, right = "*", number(1 << right.number)
    if symbol == "-" and right.number is not None and right.number >> 31:
        symbol, right = "+", number(-right.number)
    text = divided(symbol, left.text, right.text) or f"({left.text}{symbol}{right.text})"
    return Value(text, None, None, left.reads | right.reads)


def divided(symbol, left, right):
    """Recognises divisions by a number, which the compiler wrote as multiplications and shifts."""
    if symbol == "+" and re.fullmatch(r"\(.*>>>31\)", left) and not re.fullmatch(r"\(.*>>>31\)", right):
        left, right = right, left
    if symbol == "+" and (found := re.fullmatch(r"\((.*)>>>31\)", right)):
        of = found[1]
        high = re.fullmatch(r"\(?(?:\()?hi\((0x[0-9a-f]+)\*(.*?)\)(\+.*?\))?(?:>>(\d+)\))?", left)
        if high and high[2] == of:
            factor = int(high[1], 16) + ((1 << 32) if high[3] and int(high[1], 16) < 1 << 31 else 0)
            return f"({of}/{round((1 << 32 + int(high[4] or 0)) / factor)})"
    if symbol == "-" and (found := re.fullmatch(r"\((\d+)\*(.*)\)", right)) and found[2] == f"({left}/{found[1]})":
        return f"({left}%{found[1]})"
    if symbol == ">>" and (found := re.fullmatch(r"\((.*)\+\(\(\1>>(\d+)\)>>>(\d+)\)\)", left)):
        if int(found[2]) + 1 == int(right) == 32 - int(found[3]):
            return f"({found[1]}/{1 << int(right)})"
    return None


@dataclass
class Block:
    start: int
    code: list = field(default_factory=list)
    next: list = field(default_factory=list)
    before: list = field(default_factory=list)
    live: set = field(default_factory=set)
    known: dict | None = None


class Function:
    def __init__(self, memory, start, names):
        self.memory, self.start, self.names = memory, start, names
        self.engine = Cs(CS_ARCH_ARM, CS_MODE_ARM)
        self.engine.detail = True
        self.arguments, self.count = {}, 0
        self.read_code()
        self.find_live()
        self.find_fixed()

    def decode(self, address):
        return next(self.engine.disasm(self.memory.read(address, 4), address), None)

    def switch(self, code, at):
        """Returns where a jump table leads, by the comparison before it."""
        limit = next(
            code[place].operands[1].imm
            for place in range(at - 4, at - 64, -4)
            if place in code and code[place].mnemonic == "cmp" and code[place].operands[1].type == ARM_OP_IMM
        )
        if code[at].mnemonic.startswith("ldr"):
            return [self.memory.word(at + 8 + 4 * index) for index in range(limit + 1)]
        return [at + 8 + 4 * index for index in range(limit + 1)]

    def read_code(self):
        code, follow, open_ = {}, {}, [self.start]
        while open_:
            at = open_.pop()
            if at in code:
                continue
            found = self.decode(at)
            if found is None:
                continue
            code[at] = found
            writes = [self.engine.reg_name(register) for register in found.regs_access()[1]]
            always = found.cc in (ARM_CC_AL, 0)
            if found.id in (ARM_INS_BL, ARM_INS_BLX):
                follow[at] = [at + 4]
            elif found.mnemonic.startswith("b") and found.operands and found.operands[0].type == ARM_OP_IMM and found.group(CS_GRP_JUMP):
                follow[at] = [found.operands[0].imm] + ([] if always else [at + 4])
            elif "pc" in writes and found.mnemonic[:3] in ("add", "ldr") and not found.mnemonic.startswith("ldm"):
                follow[at] = [*self.switch(code, at), at + 4]
            elif "pc" in writes or found.mnemonic.startswith("bx"):
                follow[at] = [] if always else [at + 4]
            else:
                follow[at] = [at + 4]
            open_.extend(reversed(follow[at]))

        heads = {self.start} | {to for at, targets in follow.items() if targets != [at + 4] or False for to in targets}
        self.blocks, block = {}, None
        for at in sorted(code):
            if block is None or at in heads or at != block.code[-1].address + 4:
                block = self.blocks[at] = Block(at)
            block.code.append(code[at])
            block.next = follow[at]
            if follow[at] != [at + 4]:
                block = None
        direct = {
            at: block.next[0]
            for at, block in self.blocks.items()
            if len(block.code) == 1 and block.code[0].mnemonic == "b"
        }
        for block in self.blocks.values():
            for _ in range(4):
                block.next = [direct.get(to, to) for to in block.next]
        self.blocks = {at: block for at, block in self.blocks.items() if at not in direct}
        for block in self.blocks.values():
            for to in dict.fromkeys(block.next):
                if to in self.blocks:
                    self.blocks[to].before.append(block.start)

    def parameters(self, target):
        """Guesses which of the first registers a function reads, from its code in order."""
        if target in self.arguments:
            return self.arguments[target]
        reads, written = set(), set()
        if self.names.get(target, "").startswith("_"):
            self.arguments[target] = {"r0", "r1"}
            return self.arguments[target]
        for at in range(target & ~3, (target & ~3) + 0x600, 4):
            found = self.decode(at)
            if found is None:
                break
            read, write = found.regs_access()
            if not found.mnemonic.startswith(("push", "stm")) or found.operands[0].type != ARM_OP_REG:
                reads |= {self.engine.reg_name(register) for register in read} - written
            write = {self.engine.reg_name(register) for register in write}
            if found.id in (ARM_INS_BL, ARM_INS_BLX):
                write |= {"r0", "r1", "r2", "r3"}
            if found.cc not in (ARM_CC_AL, 0):
                continue
            written |= write
            if {"r0", "r1", "r2", "r3"} <= written or "pc" in write or found.mnemonic in ("bx", "b"):
                break
        self.arguments[target] = {f"r{index}" for index in range(4)} & reads
        return self.arguments[target]

    def access(self, found):
        read, write = ({self.engine.reg_name(register) for register in part} for part in found.regs_access())
        if found.id in (ARM_INS_BL, ARM_INS_BLX):
            direct = found.operands[0].type == ARM_OP_IMM
            read |= self.parameters(found.operands[0].imm) if direct else {"r0", "r1"}
            write |= {"r0", "r1", "r2", "r3", "ip", "lr"}
        if found.mnemonic.startswith("push"):
            read = set()
        if found.cc not in (ARM_CC_AL, 0):
            write = set()
        return read, write

    def find_live(self):
        starts = {}
        changed = True
        while changed:
            changed = False
            for at in sorted(self.blocks, reverse=True):
                block = self.blocks[at]
                live = set().union(*(starts.get(to, set()) for to in block.next)) if block.next else {"r0"}
                block.live = set(live)
                for found in reversed(block.code):
                    read, write = self.access(found)
                    live = (live - write) | read
                if live != starts.get(at):
                    starts[at] = live
                    changed = True

    def find_fixed(self):
        """Finds the registers that hold the same number however a block is reached."""
        self.blocks[self.start].known = {"sp": stack(0)}
        open_ = [self.start]
        while open_:
            block = self.blocks[open_.pop()]
            after = Folder(self, block, False).run()
            fixed = {name: value for name, value in after.items() if value.is_fixed}
            for to in block.next:
                if to not in self.blocks:
                    continue
                target = self.blocks[to]
                merged = fixed if target.known is None else {n: v for n, v in target.known.items() if fixed.get(n) == v}
                if merged != target.known:
                    target.known = dict(merged)
                    open_.append(to)

    def show(self):
        order = sorted(self.blocks)
        for index, at in enumerate(order):
            block = self.blocks[at]
            if block.known is None:
                continue
            if block.before != [order[index - 1]] or self.blocks[order[index - 1]].next[-1:] != [at]:
                print(f"{at & 0xFFFFFF:x}:  <- {' '.join(f'{place & 0xFFFFFF:x}' for place in block.before)}")
            Folder(self, block, True).run()
            after = order[index + 1] if index + 1 < len(order) else None
            if block.next and block.next[-1] != after:
                print(f"    goto {block.next[-1] & 0xFFFFFF:x}")


class Folder:
    """Follows the registers through one block."""

    def __init__(self, function, block, loud):
        self.function, self.block, self.loud = function, block, loud
        self.values = dict(block.known or {})
        self.flags = None
        self.name = function.engine.reg_name

    def say(self, text):
        if self.loud:
            print(f"    {text}")

    def get(self, name):
        return self.values.get(name, Value(name))

    def shifted(self, operand):
        value = self.get(self.name(operand.reg))
        if operand.shift.type == ARM_SFT_INVALID:
            return value
        symbol = SHIFTS.get(operand.shift.type, "?")
        by = self.get(self.name(operand.shift.value)) if operand.shift.type > 5 else number(operand.shift.value)
        return combine(symbol, value, by)

    def operand(self, operand):
        if operand.type == ARM_OP_IMM:
            return number(operand.imm)
        return self.shifted(operand)

    def address(self, found, operand):
        base = self.get(self.name(operand.mem.base)) if self.name(operand.mem.base) != "pc" else number(found.address + 8)
        offset = number(operand.mem.disp)
        if operand.mem.index:
            offset = self.get(self.name(operand.mem.index))
            if operand.shift.type != ARM_SFT_INVALID:
                offset = combine(SHIFTS.get(operand.shift.type, "?"), offset, number(operand.shift.value))
        moved = combine("-" if operand.subtracted else "+", base, offset)
        return base, moved

    def cell(self, address, size):
        if address.stack is not None:
            return f"s{address.stack:x}{size}"
        if address.number is not None:
            return f"[{address.number:x}]{size}"
        text = address.text
        return f"[{text[1:-1] if text.startswith('(') and text.endswith(')') and text.count('(') == 1 else text}]{size}"

    def keep(self, test, at):
        """Writes down registers whose value is about to go stale."""
        for name, value in list(self.values.items()):
            if test(value) and name != "sp":
                if self.is_needed(name, at):
                    self.say(f"{name} = {value.text}")
                self.values[name] = Value(name)

    def is_needed(self, name, at):
        for found in self.block.code[at + 1 :]:
            read, write = self.function.access(found)
            if name in read:
                return True
            if name in write:
                return False
        return name in self.block.live

    def put(self, name, value, condition, at):
        """Changes a register, after writing down values that mention its old one."""
        if condition:
            old = self.get(name)
            value = Value(f"({condition} ? {value.text} : {old.text})", None, None, value.reads | old.reads)
        word = re.compile(rf"\b{name}\b")
        self.keep(lambda other: not other.is_fixed and other.text != name and word.search(other.text) is not None, at)
        if word.search(value.text) or len(value.text) > LIMIT:
            if self.is_needed(name, at):
                self.say(f"{name} = {value.text}")
            value = Value(name)
        self.values[name] = value

    def condition(self, found):
        if found.cc in (ARM_CC_AL, 0):
            return ""
        code = found.mnemonic
        code = next((name for name in CONDITIONS if code.endswith(name) or f"{name}." in code), "?")
        if self.flags is None:
            return f"{CONDITIONS.get(code, code)}"
        return f"{self.flags[0]} {CONDITIONS.get(code, code)} {self.flags[1]}"

    def run(self):
        code = self.block.code
        for at, found in enumerate(code):
            self.step(found, at)
        for name in sorted(self.block.live):
            value = self.get(name)
            shared = all((self.function.blocks[to].known or {}).get(name) == value for to in self.block.next if to in self.function.blocks)
            if value.text != name and name != "sp" and not (value.is_fixed and shared) and code[-1].address not in self.jumps():
                self.say(f"{name} = {value.text}")
        if self.jumps() and self.loud:
            for name in sorted(self.block.live):
                value = self.get(name)
                shared = all((self.function.blocks[to].known or {}).get(name) == value for to in self.block.next if to in self.function.blocks)
                if value.text != name and name != "sp" and not (value.is_fixed and shared):
                    self.say(f"{name} = {value.text}")
            self.jump(code[-1])
        return self.values

    def jumps(self):
        last = self.block.code[-1]
        return {last.address} if self.block.next != [last.address + 4] else set()

    def jump(self, found):
        condition = self.condition(found)
        if len(self.block.next) > 2:
            targets = " ".join(f"{index}:{to & 0xFFFFFF:x}" for index, to in enumerate(self.block.next[:-1]))
            self.say(f"switch if {condition} -> {targets}")
        elif not self.block.next:
            self.say("return")
        elif len(self.block.next) == 2:
            self.say(f"if {condition} goto {self.block.next[0] & 0xFFFFFF:x}")

    def step(self, found, at):
        mnemonic, operands = found.mnemonic, found.operands
        condition = self.condition(found)
        when = f"if {condition}: " if condition else ""
        base = mnemonic[:3]
        if found.id in (ARM_INS_BL, ARM_INS_BLX):
            return self.call(found, at, when)
        if found.address in self.jumps() or base in ("pus", "pop", "nop"):
            return None
        if base in ("cmp", "cmn", "tst", "teq"):
            left, right = self.get(self.name(operands[0].reg)), self.operand(operands[1])
            if base == "cmn":
                right = number(-right.number) if right.number is not None else Value(f"-{right.text}")
            self.flags = (combine("&", left, right).text, "0") if base == "tst" else (left.text, right.text)
            return None
        if mnemonic.startswith(("ldm", "stm")):
            return self.several(found, at, when)
        if base in ("ldr", "str"):
            return self.move(found, at, condition, when)

        target = self.name(operands[0].reg)
        parts = [self.operand(operand) for operand in operands[1:]]
        if target == "sp":
            return None
        if base in ("smu", "umu", "sml", "uml") and mnemonic[3:4] in ("l", "a"):
            left, right = parts[1], parts[2]
            reads = left.reads | right.reads
            high = Value(f"hi{'u' if base[0] == 'u' else ''}({left.text}*{right.text})", None, None, reads)
            self.put(target, combine("*", left, right), condition, at)
            self.put(self.name(operands[1].reg), high, condition, at)
            return None

        symbol = {"add": "+", "sub": "-", "mul": "*", "and": "&", "orr": "|", "eor": "^", "bic": "&~", "lsl": "<<", "lsr": ">>>", "asr": ">>", "ror": "ror"}
        if base == "mov":
            value = parts[0]
        elif base == "mvn":
            value = number(~parts[0].number) if parts[0].number is not None else Value(f"~{parts[0].text}", None, None, parts[0].reads)
        elif base == "rsb":
            value = combine("-", parts[1], parts[0])
        elif base == "mla":
            value = combine("+", combine("*", parts[0], parts[1]), parts[2])
        elif base in symbol:
            # A shift by itself comes as one operand.
            is_shift = base in ("lsl", "lsr", "asr", "ror")
            left, right = (parts[0], parts[1]) if len(parts) > 1 else (self.get(target), parts[0])
            value = parts[0] if is_shift and len(parts) == 1 else combine(symbol[base], left, right)
        else:
            value = Value(f"{mnemonic}({', '.join(part.text for part in parts)})", None, None, frozenset().union(*(part.reads for part in parts)))
        if found.update_flags:
            self.flags = (value.text, "0")
        self.put(target, value, condition, at)
        return None

    def store(self, cell, value, at, when):
        self.keep(lambda other: cell.split("]")[0] in {read.split("]")[0] for read in other.reads}, at)
        self.say(f"{when}{cell} = {value.text}")

    def move(self, found, at, condition, when):
        target, place = self.name(found.operands[0].reg), found.operands[1]
        size = next((f".{name}" for name in ("sb", "sh", "b", "h", "d") if found.mnemonic[3:].startswith(name) and found.mnemonic[3:5] not in ("hs", "hi")), "")
        base, moved = self.address(found, place)
        after = len(found.operands) > 2
        cell = self.cell(base if after else moved, size)
        if found.mnemonic.startswith("str"):
            self.store(cell, self.get(target), at, when)
        else:
            fixed = moved.number if not after else base.number
            is_pool = self.name(place.mem.base) == "pc"
            value = number(self.function.memory.word(fixed)) if is_pool else Value(cell, None, None, frozenset([cell]))
            self.put(target, value, condition, at)
        if after:
            extra = found.operands[2]
            by = self.operand(extra)
            moved = combine("-" if extra.subtracted else "+", base, by)
        if after or found.writeback:
            self.put(self.name(place.mem.base), moved, condition, at)

    def several(self, found, at, when):
        base = self.name(found.operands[0].reg)
        names = [self.name(operand.reg) for operand in found.operands[1:]]
        step = -4 if "db" in found.mnemonic else 4
        first = 4 if "ib" in found.mnemonic else (-4 * len(names) if step < 0 else 0)
        start = self.get(base)
        for index, name in enumerate(names):
            cell = self.cell(combine("+", start, number(first + 4 * index)), "")
            if found.mnemonic.startswith("stm"):
                self.store(cell, self.get(name), at, when)
            else:
                self.put(name, Value(cell, None, None, frozenset([cell])), when[3:-2], at)
        if found.writeback:
            self.put(base, combine("+", start, number(step * len(names))), "", at)

    def call(self, found, at, when):
        operand = found.operands[0]
        if operand.type == ARM_OP_IMM:
            target = operand.imm
            needed = self.function.parameters(target)
            title = self.function.names.get(target, f"f_{target:x}")
        else:
            needed, title = {"r0", "r1"}, f"(*{self.get(self.name(operand.reg)).text})"
        given = ", ".join(self.get(name).text for name in sorted(needed))
        self.keep(lambda value: any(not read.startswith("s") for read in value.reads), at)
        for name in ("r0", "r1", "r2", "r3", "ip", "lr"):
            self.values[name] = Value(name)
        result = f"v{found.address & 0xFFFF:x}"
        used = [name for name in ("r0", "r1") if self.is_needed(name, at)]
        self.say(f"{when}{result + ' = ' if 'r0' in used else ''}{title}({given})")
        self.values["r0"] = Value(result)
        self.values["r1"] = Value(f"{result}.1")
        self.flags = None


def main():
    state, address = sys.argv[1], int(sys.argv[2], 16)
    lines = open(sys.argv[3]).read().split("\n") if len(sys.argv) > 3 else []
    names = {int(line.split()[0], 16): line.split()[1] for line in lines if line.strip()}
    Function(Memory(state), address, names).show()


if __name__ == "__main__":
    main()
