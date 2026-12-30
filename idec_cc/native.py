"""Write editable WindLDR 9.5 ladder subroutines for the FC6A-C24P1CE."""

from gzip import compress
from pathlib import Path
from struct import pack

from .devices import CompileError
from .forms import CONTACT_ID, FORMS
from .project import members

TEMPLATE = Path(__file__).resolve().parents[1] / "tools/scan.pjw"
SUB = "Subroutines/0 Subroutine.sub"


def archive(parts):
    records = bytearray()
    for i, (name, payload) in enumerate(parts.items()):
        if any(char in name for char in ",\n\r"):
            raise CompileError("invalid project member name")
        records.extend(f"{i},{name},,{len(payload)}\n".encode("utf-8"))
        records.extend(payload)
        records.append(10)
    return compress(records, mtime=0)


# The editable rung contains only drawing elements. WindLDR fills the empty
# mnemonic cache and computes program offsets on Convert.
COUNTER = {
    "SFR": 1024,
    "SFRN": 1025,
    "CNT": 1023,
    "CDP": 1033,
    "CUD": 1034,
    "CNTD": 1324,
    "CDPD": 1325,
    "CUDD": 1326,
}
COIL = {
    "MCS": 1005,
    "MCR": 1006,
    "JMP": 1009,
    "JEND": 1010,
    "NOP": 1051,
    "OUT": 1003,
    "OUTN": 1004,
    "SET": 1007,
    "RST": 1008,
}
TIMER = {
    "TIM": 1019,
    "TMH": 1020,
    "TMS": 1021,
    "TML": 1022,
    "TMLO": 1320,
    "TIMO": 1321,
    "TMHO": 1322,
    "TMSO": 1323,
}
COMPARE = {"LC=": 1327, "LC<>": 1328, "LC>": 1329, "LC<": 1330, "LC>=": 1331, "LC<=": 1332}
WORD = {
    "MOV": 1052,
    "MOVN": 1053,
    "ADD": 1062,
    "SUB": 1063,
    "MUL": 1064,
    "DIV": 1065,
    "ANDW": 1066,
    "ORW": 1067,
    "XORW": 1068,
    "XCHG": 1101,
    "INC": 1103,
    "DEC": 1104,
    "ROOT": 1105,
    "HTOB": 1111,
    "BTOH": 1112,
    "RNDM": 1343,
    "SUM": 1348,
}
REPEAT = {"MOV", "MOVN", "ADD", "SUB", "MUL", "DIV", "ANDW", "ORW", "XORW"}


def field(value):
    if value.startswith("TC"):
        value = "TC" + value[2:].zfill(4)
    elif value.startswith("CC"):
        value = "CC" + value[2:].zfill(3)
    elif value and value[0].isalpha() and value[1:].isdigit():
        value = value[0] + value[1:].zfill(3 if value[0] in "CR" else 4)
    data = value.encode("ascii")
    return pack("<I", len(data)) + data


def element(kind, x, end, args=(), *, y=0, height=0):
    return pack("<I4H", kind, x, y, end, y + height) + b"".join(map(field, args))


def block(kind, x, end, fields, data_type=1):
    return (
        element(kind, x, end)
        + pack("<II", 1, len(fields))
        + b"".join(map(field, fields))
        + pack("<H", data_type)
    )


def rung(r, index, line, pixel, edge_ids=None):
    height = max([len(t) - 1 for t in r.tests if t[0] in ("parallel", "inputs")] or [1])
    if r.output[0] == "fork":
        height = len(r.output) - 1
    cells = [element(1036, 0, 0, height=height)]
    lower = []
    x = 0
    for op, *args in r.tests:
        if op in ("+", "-"):
            cells.append(element(1001 if op == "+" else 1002, x, x + 1, args))
            x += 1
        elif op == "inputs":
            for y, (kind, address) in enumerate(args):
                row = lower if y else cells
                row.append(element(1001 if kind == "+" else 1002, 0, 1, [address], y=y))
            x = 1
        elif op in ("SOTU", "SOTD"):
            # Conversion allocates a state slot per one-shot. Only the offline
            # verifier supplies these IDs to compare converted drawing records.
            data = element(1012 if op == "SOTU" else 1013, x, x + 1)
            fields = pack("<II", 1, 0 if edge_ids is None else 1)
            cells.append(data + fields + (b"" if edge_ids is None else field(str(next(edge_ids)))))
            x += 1
        elif op == "parallel":
            end = x + max(map(len, args))
            if x:
                cells.append(element(1035, x, x, height=height - 1))
            for y, path in enumerate(args):
                row = lower if y else cells
                for offset, (kind, address) in enumerate(path, x):
                    row.append(
                        element(1001 if kind == "+" else 1002, offset, offset + 1, [address], y=y)
                    )
                for column in range(x + len(path), end):
                    row.append(element(1016, column, column + 1, y=y))
            x = end
            cells.append(element(1035, x, x, height=height - 1))
        elif op in CONTACT_ID:
            if op.startswith("CC"):
                args[0] = "C" + args[0]
            cells.append(element(CONTACT_ID[op], x, x + 1, args))
            x += 1
        elif op in COMPARE:
            cells.append(block(COMPARE[op], x, x + 2, args))
            x += 2
        else:
            raise CompileError(f"line {r.line}: unsupported contact {op}")
    op, *args = r.output
    if op == "LCAL":
        start = 7
        output = block(1130, start, 9, ["", *args], 0)
    elif op == "fork":
        cells.append(element(1035, x, x, height=height - 1))
        for y, (path, action, address) in enumerate(args):
            row = lower if y else cells
            for k, (kind, bit) in enumerate(path, x):
                row.append(element(1001 if kind == "+" else 1002, k, k + 1, [bit], y=y))
            row.extend(element(1016, k, k + 1, y=y) for k in range(x + len(path), 8))
            row.append(element(COIL[action], 8, 9, [address], y=y))
        start, output = x, b""
    elif op in COUNTER:
        start = x
        output = element(COUNTER[op], x, x, height=1)
        if height == 3:
            output += pack("<HH", x, 2)
        output += pack("<I", x + 1) + b"".join(map(field, args))
    elif op in TIMER:
        start = x
        output = element(TIMER[op], x, x + 1, args)
    elif op in COIL:
        start = 8
        output = element(COIL[op], start, 9, args)
    elif op in FORMS:
        form = FORMS[op]
        fields = [form.option, *args]
        if op == "TCCST":
            fields[-1] = "TC" + args[-1][1:]
        if op == "ENCO":
            fields = [args[1], args[0], args[2]]
        if form.repeat:
            fields.append("")
        start = 9 - len(fields)
        output = block(form.element, start, 9, fields, {"": 0, "W": 1, "F": 5}[form.kind])
        if op == "AVRG":
            output += pack("<II", 1, 0)
    elif op in WORD:
        fields = ["ADD" if op == "SUM" else "", *args]
        if op in REPEAT:
            fields.append("")
        start = 9 - len(fields)
        output = block(WORD[op], start, 9, fields)
    else:
        raise CompileError(f"line {r.line}: unsupported block {op}")
    if x > start or x >= 9:
        raise CompileError(f"line {r.line}: rung exceeds nine columns")
    cells.extend(element(1016, k, k + 1) for k in range(x, start))
    if output:
        cells.append(output)
    cells.extend((element(1037, 9, 9, height=height), *lower))
    header = pack("<IHIIBIHHI", 0, index, line, pixel, 4, 0, 0, 8, len(cells))
    return header + b"".join(cells), height


def subroutine(header, title, networks):
    if not 1 <= len(networks) <= 65535:
        raise CompileError("invalid ladder rung count")
    prefix = header[:132]
    if not prefix.endswith(b"\x0c0 Subroutine") or b"FC6A-C24XXXE" not in prefix:
        raise CompileError("unexpected subroutine template")
    name = title.encode("ascii")
    data = bytearray(prefix[:-13] + bytes([len(name)]) + name + pack("<I", len(networks)))
    line, pixel = 1, 0
    for index, network in enumerate(networks, 1):
        encoded, height = rung(network, index, line, pixel)
        data.extend(encoded)
        line += height
        pixel += height * 68 + 17
    data.extend(pack("<II", 1018, pixel))
    return data


def project(program):
    files = members(TEMPLATE)
    header = files[SUB]
    if "0 Subroutine" not in program:
        raise CompileError("missing scan entry point")
    for title, networks in program.items():
        path = f"Subroutines/{title}"
        files[path + ".sub"] = subroutine(header, title, networks)
        files[path + ".bmk"] = b"\0\0"
    return archive(files)
