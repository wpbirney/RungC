"""Write editable WindLDR 9.5 ladder subroutines for the FC6A-C24P1CE."""

from gzip import compress
from pathlib import Path
from struct import pack
from xml.sax.saxutils import escape

from .devices import CompileError
from .forms import CONTACT_ID, FORMS, TYPED_FORMS, form_width
from .numeric import REPEAT
from .project import members
from .settings import DEFAULTS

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
    "COMRF": 1315,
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
DATA_TYPE = {"": 0, "W": 1, "I": 2, "D": 3, "L": 4, "F": 5}


def field(value):
    if value.startswith("D") and value.endswith(":P15"):
        value = "D" + value[1:-4].zfill(4) + ":P15"
    elif value == "P15":
        return text_field(value)
    elif value.startswith("TC"):
        value = "TC" + value[2:].zfill(4)
    elif value.startswith("CC"):
        value = "CC" + value[2:].zfill(3)
    elif value and value[0].isalpha() and value[1:].isdigit():
        value = value[0] + value[1:].zfill(3 if value[0] in "CR" else 4)
    return text_field(value)


def text_field(value):
    data = value.encode("ascii")
    return pack("<I", len(data)) + data


def element(kind, x, end, args=(), *, y=0, height=0):
    return pack("<I4H", kind, x, y, end, y + height) + b"".join(map(field, args))


def block(kind, x, end, fields, data_type=1, mask=0):
    return (
        element(kind, x, end)
        + pack("<II", 1, len(fields))
        + b"".join(map(field, fields))
        + pack("<BB", data_type, mask)
    )


# Initialization settings from WindLDR's standard-mode Settings tab.
INITIAL = {
    1291: "0 100 0 100000000 -1 -1",
    1292: "0 100 0 100000000 -1 -1",
    1293: "0 100 100 100 0 0 100000000 -1 -1",
    1294: "0 100 0 100 -1",
    1295: "0 0 32767 -32768 1 1 1 100 99 1 1 4095 0 100 0 100 10000 500 4095 100 1 0 0 0 0 0 1 0 0",
    1368: "0 100 0 100.0 0.0 0.0",
    1268: "0 0 100 100000000 -1 -1",
    1269: "100 500 0 100000000 -1 -1 0",
    1270: "0 100 100 100 0 0 100000000 -1 -1 0 0",
    1287: "0 100 100 -1 100 100 100 0 0 0 0",
}


def strings(values):
    return pack("<I", len(values)) + b"".join(map(field, values))


def advanced(op, args, start, state_ids, instance):
    """Draw an editor block. Some blocks store settings beyond the visible cells."""
    form = FORMS[op]
    shape = element(form.element, start, 9)
    header = shape + pack("<I", 1)
    if op == "MSG":
        text = args[0]
        # One literal LCD segment on the first line, at priority zero.
        return (
            header
            + strings(["", "0"])
            + pack("<8IB", 1, 0, 8, len(text), 0, 0, len(text) - 1, 0, 0)
            + text_field(text)
        )
    if op == "MOVC":
        text, dest = args
        return (
            header
            + pack("<I", 4)
            + field("0")
            + text_field(text)
            + field(dest)
            + field(str(len(text) + 1))
        )
    if op in ("DLOG", "TRACE"):
        folder, source, complete, status = args
        # A single unsigned decimal register with repeat 1.
        return (
            header
            + pack("<I", 7)
            + field("")
            + text_field(folder)
            + b"".join(map(field, [complete, status, "1", source, "DECW", "1"]))
            + pack("<HI", 4096, 0)
        )

    fields = [form.option, *args]
    if op in ("LABEL", "HSCRF", "FRQRF"):
        fields = args
    elif op == "ENCO":
        fields = [args[1], args[0], args[2]]
    elif op == "TCCST":
        fields[-1] = "TC" + args[-1][1:]
    elif op == "DISP":
        fields.append("L   L")
    elif op in ("WEEK", "YEAR"):
        fields.insert(3, "1")
    elif op == "PIDA":
        fields.append("D" + str(int(args[0][1:]) + 7))
    elif op == "PIDD":
        base, init, relay, pv = args
        offset = int(base[1:])
        fields = [
            str(instance),
            base,
            init,
            relay,
            f"D{offset + 2}",
            base,
            f"D{offset + 16}",
            pv,
            "",
        ]
    elif op in ("TXD", "RXD", "ETXD", "ERXD"):
        fields = ["1", "1", *args[1:]]
    elif op in ("CWRD", "CWWT"):
        trigger, local, remote, done, status = args
        fields = ["1", trigger, local, "1", remote, done, status]
    elif op == "MACRO":
        text, dest = args
        last = f"D{int(dest[1:]) + (len(text) - 1) // 2}"
        fields = ["", str(len(text)), dest, last]
    if form.repeat:
        fields.append("")

    if op == "JOG":
        return (
            shape
            + strings(fields)
            + b"\0"
            + strings(["0", "100", "100", "100", "100", "0", "0", "", ""])
        )
    output = header + strings(fields)
    if op == "PIDD":
        # The number on the block is a caption. The controller ID in the
        # Settings record is checked separately during conversion.
        settings = bytearray(DEFAULTS[op])
        settings[6] = instance
        return output + settings
    if op in DEFAULTS:
        return output + DEFAULTS[op]
    if op.startswith("ARAMP"):
        return output + pack("<13I", 0, 0, 1, 1, 1, 1, 1, 100, 100, 100000000, 0, 0, 1)
    if op == "FLWA":
        return output + strings(["", "0", "0.1", "1"])
    if op == "FLWP":
        return output + strings(["0", "0", "5", "0.01", "1"])

    data_type = DATA_TYPE[form.kind]
    output += pack("<H", data_type)
    if form.element in INITIAL:
        output += pack("<I", 1) + strings(INITIAL[form.element].split())
    elif op in ("CWRD", "CWWT"):
        output += pack("<I", int(op == "CWWT"))
    elif op == "MACRO":
        output += pack("<I", 1) + strings(['"' + args[0] + '"'])
    elif op in ("TXD", "RXD", "ETXD", "ERXD"):
        register = int(args[0][1:])
        output += pack("<I", 1) + strings([f"<D{register:04} -1 01>"])
    elif op in ("AVRG", "DGRD", "DISP", "PID"):
        ids = [] if state_ids is None or op == "AVRG" else [str(next(state_ids[op]))]
        output += pack("<I", 1) + strings(ids)
    return output


def comment_field(note):
    if not note:
        return bytes(4)
    text = escape(note, {'"': "&quot;", "'": "&apos;"}).replace("\n", "\r\n")
    payload = ('<KEY CLR="#000000" >' + text + "</KEY>").encode("utf-8")
    return pack("<I", len(payload)) + payload


def rung(r, index, line, pixel, edge_ids=None, state_ids=None):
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
            mode = args.pop()
            cells.append(block(COMPARE[op], x, x + 2, args, DATA_TYPE[mode]))
            x += 2
        else:
            raise CompileError(f"line {r.line}: unsupported contact {op}")
    op, *args = r.output
    if op == "UMACRO":
        start = 6
        output = block(1500, start, 9, ["", str(10000 + int(args[0])), args[1]], 0)
    elif op == "LCAL":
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
    elif op in TYPED_FORMS:
        start = 9 - form_width(op, args)
        fields = [r.mode if op == "CVDT" else "", *args]
        if FORMS[op].repeat:
            fields.append(str(r.repeat) if r.repeat else "")
        output = block(FORMS[op].element, start, 9, fields, DATA_TYPE[r.mode[0]], r.mask)
    elif op in FORMS:
        start = 9 - form_width(op, args)
        output = advanced(op, args, start, state_ids, r.instance)
    elif op in WORD:
        fields = ["ADD" if op == "SUM" else "", *args]
        if op in REPEAT:
            fields.append(str(r.repeat) if r.repeat else "")
        start = 9 - len(fields)
        output = block(WORD[op], start, 9, fields, DATA_TYPE[r.mode], r.mask)
    else:
        raise CompileError(f"line {r.line}: unsupported block {op}")
    if x > start or x >= 9:
        raise CompileError(f"line {r.line}: rung exceeds nine columns")
    cells.extend(element(1016, k, k + 1) for k in range(x, start))
    if output:
        cells.append(output)
    cells.extend((element(1037, 9, 9, height=height), *lower))
    lines = len(r.comment.splitlines())
    header = comment_field(r.comment) + pack(
        "<HIIBIHHI", index, line, pixel, 4, 0, lines, 8, len(cells)
    )
    return header + b"".join(cells), height


def subroutine(header, title, networks):
    if not 1 <= len(networks) <= 65535:
        raise CompileError("invalid ladder rung count")
    prefix = header[:132]
    if not prefix.endswith(b"\x0c0 Subroutine") or b"FC6A-C24XXXE" not in prefix:
        raise CompileError("unexpected subroutine template")
    if title.startswith("macro "):
        # Macro header v3, one data-register argument (device type 6).
        name = title.removeprefix("macro ")
        prefix = (
            prefix[:39]
            + pack("<I", 3)
            + prefix[43:73]
            + pack("<II", 1, 6)
            + bytes(25)
            + prefix[93:119]
        )
        data = bytearray(prefix + text_field(name))
    else:
        name = title.encode("ascii")
        data = bytearray(prefix[:-13] + bytes([len(name)]) + name)
    data.extend(pack("<I", len(networks)))
    line, pixel = 1, 0
    for index, network in enumerate(networks, 1):
        encoded, height = rung(network, index, line, pixel)
        data.extend(encoded)
        line += height
        pixel += height * 68 + 17 + 17 * len(network.comment.splitlines())
    data.extend(pack("<II", 1018, pixel))
    return data


def section_path(title):
    if title.startswith("macro "):
        return f"UserDefinedMacros/{title.split()[1]}.umacro"
    return f"Subroutines/{title}.sub"


def tag_names(program):
    result = {}
    for device, name in getattr(program, "tags", {}).items():
        address = field(device)[4:].decode("ascii")
        result.setdefault(address, name)
    return result


def tagged(data, tags):
    # Preserve system-device descriptions already stored in the template.
    records = []
    for key, name in tags.items():
        prefix = f'<Device Name="{key}" Tag="'.encode()
        if prefix in data:
            data = data.replace(prefix + b'"', prefix + name.encode() + b'"', 1)
        else:
            records.append(
                f'<Device Name="{key}" Tag="{name}" Com="">\n<Key>{key}</Key>\n<ChangedTag>\n</ChangedTag>\n</Device>\n'
            )
    return data.replace(b"</TagInfo>", "".join(records).encode() + b"</TagInfo>")


def project(program):
    files = members(TEMPLATE)
    files["build.tag"] = tagged(files["build.tag"], tag_names(program))
    links = {r.output[0] for section in program.values() for r in section}
    serial = bool(links & {"TXD", "RXD", "CWRD", "CWWT"})
    ethernet = bool(links & {"ETXD", "ERXD"})
    if serial or ethernet:
        profile = "both" if serial and ethernet else "port" if serial else "tcp"
        files["build.ldr"] = (TEMPLATE.parent / (profile + ".ldr")).read_bytes()
    header = files[SUB]
    if "0 Subroutine" not in program:
        raise CompileError("missing scan entry point")
    for title, networks in program.items():
        path = section_path(title)
        files[path] = subroutine(header, title, networks)
        files[path.rsplit(".", 1)[0] + ".bmk"] = b"\0\0"
    return archive(files)
