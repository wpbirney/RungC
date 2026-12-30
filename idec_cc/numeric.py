"""FC6A numeric modes and D register footprints (B-2342, chapters 5-8)."""

from decimal import Decimal

from .devices import CompileError, Device
from .forms import span

MODES = {"word": "W", "int": "I", "dword": "D", "long": "L", "float": "F"}
LIMITS = {
    "word": (0, 65535),
    "int": (-32768, 32767),
    "dword": (0, 4294967295),
    "long": (-2147483648, 2147483647),
}
REPEAT = {"MOV", "MOVN", "ADD", "SUB", "MUL", "DIV", "ANDW", "ORW", "XORW"}
SUPPORTED = {
    op: modes
    for modes, ops in [
        ("WIDLF", "MOV ADD SUB MUL DIV SUM"),
        ("WIDL", "INC DEC MOVN"),
        ("WDF", "ROOT"),
        ("WD", "XCHG ANDW ORW XORW"),
        ("W", "HTOB BTOH RNDM"),
    ]
    for op in ops.split()
}


def words(mode):
    return 2 if mode in ("D", "L", "F") else 1


def result_words(op, mode):
    if op in ("MUL", "SUM"):
        return 2
    if op == "DIV" and mode != "F":
        return 2 * words(mode)
    return words(mode)


def check_literal(value, kind):
    if kind == "float":
        magnitude = Decimal(value).copy_abs()
        if magnitude and not Decimal("1.17549435e-38") <= magnitude <= Decimal("3.40282346e38"):
            raise CompileError(f"{value} outside normal float range")
    else:
        lo, hi = LIMITS[kind]
        if not isinstance(value, int) or not lo <= value <= hi:
            raise CompileError(f"expected {kind} literal in {lo}..{hi}, got {value}")


def check_call(op, args, dest, mask, count):
    kind = dest.kind
    if kind not in MODES or MODES[kind] not in SUPPORTED[op]:
        raise CompileError(f"unsupported {op} destination {dest} ({kind})")
    mode = MODES[kind]
    if count or mask:
        if op not in REPEAT or not mask or not 1 <= count <= 99:
            raise CompileError(f"{op} repeat needs [] on a register and a count of 1..99")
    if op == "XCHG" and (not isinstance(args[0], Device) or not args[0].writable):
        raise CompileError("XCHG needs two writable D registers")
    if op == "RNDM" and (
        not all(isinstance(v, int) for v in args) or not 0 <= args[0] < args[1] <= 32767
    ):
        raise CompileError("RNDM needs two increasing constants in 0..32767")
    if op == "SUM":
        start, n = args
        if not isinstance(start, Device) or not isinstance(n, int) or not 1 <= n <= 65535:
            raise CompileError("invalid SUM source range")
        span(start, words(mode) * n)
    for i, v in enumerate([*args, dest]):
        if op == "SUM" and i == 1:
            continue
        advancing = mask & (1 << i)
        if isinstance(v, Device):
            size = result_words(op, mode) if i == len(args) else words(mode)
            # A macro parameter is one word by reference. It cannot supply
            # extra result registers or a checked range of addresses.
            if v.bank == "A" and i == len(args) and size == 1 and not advancing:
                continue
            if v.bank != "D" or v.kind != kind:
                raise CompileError(f"{op} expects {kind} D registers")
            if size > 1 or advancing:
                span(v, size * (count if advancing else 1))
        else:
            if advancing:
                raise CompileError("only registers can advance")
            check_literal(v, kind)
            if op == "DIV" and i == 1 and not Decimal(v):
                raise CompileError("division by zero")
