"""Additional FC6A instruction forms observed in editable WindLDR 9.5 rungs."""

from dataclasses import dataclass

from .devices import CompileError, Device


@dataclass(frozen=True)
class Form:
    element: int
    # d/D = read/write D register, s = D or constant, k = constant, b = M/Q coil
    signature: str
    kind: str = "W"
    spans: tuple = ()
    option: str = ""
    repeat: bool = False
    columns: int = 0

    @property
    def width(self):
        return self.columns or 1 + len(self.signature) + int(self.repeat)


FORMS = {
    "CWRD": Form(1261, "mDkmD", "", (1, 1, 1, 1, 6), columns=7),
    "CWWT": Form(1261, "mdkmD", "", (1, 1, 1, 1, 6), columns=7),
    "MACRO": Form(1050, "xD", "", columns=4),
    "PULSST": Form(1292, "D", "", (8,)),
    "PWMST": Form(1291, "D", "", (8,)),
    "RAMPST": Form(1293, "D", "", (12,)),
    "ZRNST": Form(1294, "D", "", (14,)),
    "PIDST": Form(1295, "DmD", "", (40, 1, 16)),
    "COMRF": Form(1315, "", ""),
    "MSG": Form(1366, "x", ""),
    "MOVC": Form(1382, "xD", "", columns=4),
    "PID": Form(1310, "DmddD", "I", (40, 1, 1, 1, 1), "0-4095"),
    "PIDA": Form(1375, "Drm", "", (40, 1, 1), columns=5),
    "PIDD": Form(1378, "Drmd", "", (100, 1, 1, 2), columns=7),
    "WKTIM": Form(1267, "dddb", "", option="0"),
    "WKTBL": Form(1120, "ddddd", ""),
    "WEEK": Form(1362, "Dmb", "", (3, 1, 1), columns=5),
    "YEAR": Form(1361, "Dmb", "", (4, 1, 1), columns=5),
    "TXD": Form(1090, "dmD", "", (1, 1, 2)),
    "RXD": Form(1091, "DmD", "", (1, 1, 2)),
    "ETXD": Form(1355, "dmD", "", (1, 1, 2)),
    "ERXD": Form(1356, "DmD", "", (1, 1, 2)),
    "DLOG": Form(1359, "xdmD", "", (1, 1, 1, 2), columns=4),
    "TRACE": Form(1360, "xdmD", "", (1, 1, 1, 2), columns=4),
    "PING": Form(1351, "dmD", "", (2, 1, 2)),
    "EMAIL": Form(1352, "dmD", "", (1, 1, 2)),
    "SCRPT": Form(1358, "sD", "", (1, 2)),
    "LABEL": Form(1132, "k", "", columns=1),
    "LJMP": Form(1129, "k", ""),
    "DJNZ": Form(1131, "Dk", ""),
    "NSET": Form(1097, "s...D"),
    "DISP": Form(1078, "db", "", option="BCD4", columns=4),
    "DGRD": Form(1079, "iqD", "", option="BCD4"),
    "IOREF": Form(1271, "p", ""),
    "HSCRF": Form(1309, "k", "", columns=1),
    "FRQRF": Form(1314, "k", "", columns=1),
    "XYFS": Form(1134, "kkkkk"),
    "SCALE": Form(1368, "dDrDm", "W", (1, 8, 1, 6, 1)),
    "FLWA": Form(1369, "drrDD", "", (2, 1, 1, 10, 212)),
    "FLWP": Form(1370, "drrDD", "D", (2, 1, 1, 16, 212)),
    "CVXTY": Form(1135, "ksD"),
    "CVYTX": Form(1136, "ksD"),
    "ABS": Form(1371, "s", "", (2,), "1"),
    "JOG": Form(1372, "Drrm", "", (12, 1, 1, 1), "1"),
    "DI": Form(1284, "k", ""),
    "EI": Form(1283, "k", ""),
    "IMOV": Form(1054, "ddDd", repeat=True),
    "IMOVN": Form(1055, "ddDd", repeat=True),
    "IBMV": Form(1273, "mdmd", "", repeat=True),
    "IBMVN": Form(1274, "mdmd", "", repeat=True),
    "ICMP>=": Form(1102, "sssb"),
    "TCCST": Form(1333, "st", repeat=True),
    "BCDLS": Form(1286, "Dk", "", (2, 1)),
    "ROTL": Form(1071, "Dk"),
    "ROTR": Form(1072, "Dk"),
    "CVDT": Form(1296, "dD", repeat=True),
    "AVRG": Form(1137, "dikDb", "W", (1, 1, 1, 3, 1)),
    "FIFOF": Form(1340, "kkDm", "W", (), "0"),
    "FIEX": Form(1341, "d", "W", (), "0"),
    "FOEX": Form(1342, "D", "W", (), "0"),
    "DTDV": Form(1117, "sD", "W", (1, 2)),
    "DTCB": Form(1118, "dD", "W", (2, 1)),
    "ALT": Form(1278, "b", ""),
    "ENCO": Form(1275, "dkD", "", columns=3),
    "DECO": Form(1276, "dD", "", (1, 16), "1"),
    "DTIM": Form(1279, "ssbD", "", (1, 1, 1, 2)),
    "DTMH": Form(1280, "ssbD", "", (1, 1, 1, 2)),
    "DTMS": Form(1281, "ssbD", "", (1, 1, 1, 2)),
    "DTML": Form(1282, "ssbD", "", (1, 1, 1, 2)),
    "TTIM": Form(1285, "D", "", (3,)),
    "NRS": Form(1098, "ksD"),
    "BMOV": Form(1096, "dkD"),
    "SWAP": Form(1319, "sD", repeat=True),
    "HTOA": Form(1113, "dkD"),
    "ATOH": Form(1114, "dkD"),
    "BTOA": Form(1115, "dkD"),
    "ATOB": Form(1116, "dkD"),
    "BCNT": Form(1277, "dkD", ""),
    "NDSRC": Form(1344, "sdkD"),
    "SFTL": Form(1312, "Dkkk", ""),
    "SFTR": Form(1313, "Dkkk", ""),
    "WSFT": Form(1272, "skD", ""),
    "TADD": Form(1345, "ddD", "", (3, 3, 3), "0"),
    "TSUB": Form(1346, "ddD", "", (3, 3, 3), "0"),
    "HOUR": Form(1347, "kDbD", "", (1, 3, 1, 2)),
    "HTOS": Form(1349, "dD", "", (3, 2)),
    "STOH": Form(1350, "dD", "", (2, 3)),
    "POW": Form(1308, "ddD", "F", (2, 2, 2)),
}
for axis in range(1, 5):
    for family, element, words in (("PULS", 1268, 8), ("PWM", 1269, 8), ("RAMP", 1270, 12)):
        if axis <= 2 or family != "RAMP":
            FORMS[family + str(axis)] = Form(element, "Drm", "", (words, 1, 1), str(axis))
    if axis <= 2:
        FORMS[f"ZRN{axis}"] = Form(1287, "Drrm", "", (14, 1, 1, 1), str(axis))
        FORMS[f"ARAMP{axis}"] = Form(1363, "DrrDm", "", (10, 1, 1, 11, 1), str(axis))

for number, op in enumerate("RAD DEG SIN COS TAN ASIN ACOS ATAN LOG10 EXP LOGE".split(), 1297):
    FORMS[op] = Form(number, "dD", "F", (2, 2))

RELATIONS = dict(zip("EQ NE LT GT LE GE".split(), "= <> < > <= >=".split()))
ALIASES = {"CMP_" + key: "CMP" + symbol for key, symbol in RELATIONS.items()}
for number, op in enumerate(ALIASES.values(), 1334):
    FORMS[op] = Form(number, "ssb", repeat=True)

CMP_BLOCKS = frozenset(ALIASES.values())
TYPED_FORMS = CMP_BLOCKS | {"NSET", "NRS", "CVDT"}

ALIASES["ICMP_GE"] = "ICMP>="

CONTACTS = {
    "CC_EQ": ("CC=", 1026),
    "CC_GE": ("CC>=", 1027),
    "DC_EQ": ("DC=", 1092),
    "DC_GE": ("DC>=", 1093),
}
CONTACT_ID = dict(CONTACTS.values())


def span(d, size):
    if not isinstance(d, Device) or d.bank != "D":
        return
    if d.remaining is not None and size > d.remaining:
        raise CompileError(f"{size} words at {d} exceed array bounds ({d.remaining} available)")
    if d.internal and size > 0:
        return
    if size < 1 or not (d.number + size <= 7900 or 10000 <= d.number and d.number + size <= 56000):
        raise CompileError(f"unsupported D register range at {d} for {size} words")


def form_width(op, args):
    if op == "NSET":
        return len(args) + 1
    return FORMS[op].width


def validate(op, values):
    form = FORMS[op]
    for kind, v in zip(form.signature, values):
        if kind == "x":
            valid = isinstance(v, str) and v.isascii() and v.isprintable() and 0 < len(v) <= 1023
        elif kind == "k":
            valid = isinstance(v, int)
        elif kind in ("r", "p", "q"):
            valid = (
                isinstance(v, Device)
                and v.bank in {"r": ("I", "M"), "p": ("I", "Q"), "q": ("Q",)}[kind]
            )
        elif kind in ("m", "i", "t"):
            bank = {"m": "M", "i": "I", "t": "T"}[kind]
            valid = isinstance(v, Device) and v.bank == bank and (kind != "m" or v.writable)
        elif kind == "b":
            valid = isinstance(v, Device) and v.writable and v.bank in ("M", "Q")
        else:
            valid = (kind == "s" and isinstance(v, int)) or (
                isinstance(v, Device)
                and v.bank == "D"
                and (v.kind == "word" or (v.kind == "float" and form.kind == "F"))
                and (kind != "D" or v.writable)
            )
        if not valid:
            raise CompileError(f"invalid {op} operand {v}")
    widths = form.spans or (1,) * len(values)
    if op == "MACRO":
        if not values[0].isalnum() or len(values[0]) > 24:
            raise CompileError("MACRO supports up to 24 alphanumeric characters")
        widths = (1, (len(values[0]) + 1) // 2)
    if op in ("CWRD", "CWWT") and values[3].number in (7897, 17497):
        raise CompileError("communication macro needs two adjacent completion relays")
    if op in ("CWRD", "CWWT") and values[2] > 55999:
        raise CompileError("remote register exceeds 55999")
    if op == "MSG" and len(values[0]) > 24:
        raise CompileError("MSG supports one line of 24 characters")
    if op == "MOVC":
        widths = (1, (len(values[0]) + 2) // 2)
    if op in ("DLOG", "TRACE") and not (values[0].isalnum() and len(values[0]) <= 8):
        raise CompileError("expected 1..8 alphanumeric folder characters")
    if op in ("PIDA", "PIDD"):
        n = values[2].number
        last = n + (10 if op == "PIDA" else 30)
        if n % 10 or last > 17490 or n < 7900 <= last:
            raise CompileError(f"invalid {op} control relay range")
        if op == "PIDD" and values[0].number - 1 <= values[3].number < values[0].number + 100:
            raise CompileError("PIDD process variable overlaps its control registers")
    if op in ("LABEL", "LJMP", "DJNZ") and values[-1] > 255:
        raise CompileError("label must be 0..255")
    if op == "SCRPT" and isinstance(values[0], int) and not 1 <= values[0] <= 255:
        raise CompileError("script ID must be 1..255")
    if op in ("HSCRF", "FRQRF") and not 1 <= values[0] <= 6:
        raise CompileError("refresh group must be 1..6")
    if op in ("XYFS", "CVXTY", "CVYTX") and values[0] > 29:
        raise CompileError("invalid XY format number")
    if op == "XYFS" and values[1] >= values[3]:
        raise CompileError("XYFS needs increasing X values")
    if op == "SCALE" and values[-1].number in (7897, 17497):
        raise CompileError("SCALE needs two consecutive status relays")
    if op == "DISP":
        first = values[1]
        if (
            (first.bank == "Q" and first.number > 2)
            or 7890 < first.number < 8000
            or first.number > 17490
        ):
            raise CompileError("DISP needs eight consecutive outputs")
    if op == "DGRD" and (values[0].number > 12 or values[1].number > 6):
        raise CompileError("DGRD needs four consecutive inputs and outputs")
    if (
        not op.endswith("ST")
        and op.startswith(("PULS", "PWM", "RAMP", "ZRN", "ARAMP", "JOG"))
        and values[-1].number % 10
    ):
        raise CompileError("motion status must start at Mxxx0")
    if op in ("DI", "EI"):
        if values[0] not in (1, 2):
            raise CompileError("only interrupt group 1 or 2 supported")
    elif op in ("ROTL", "ROTR", "BCDLS"):
        if not 1 <= values[1] <= (7 if op == "BCDLS" else 15):
            raise CompileError(f"invalid {op} distance")
    elif op == "FIFOF":
        size, count, _, status = values
        if not 1 <= size <= 255 or not 2 <= count <= 255:
            raise CompileError("invalid FIFO size or record count")
        if status.number > 17495 or 7896 <= status.number < 10000:
            raise CompileError("FIFO needs three consecutive status bits")
        widths = (1, 1, size * count + 2, 1)
    elif op == "BMOV":
        widths = (values[1], 1, values[1])
    elif op == "WSFT":
        if not values[1]:
            raise CompileError("WSFT requires a positive block count")
        widths = (1, 1, values[1] + 1)
    elif op == "NDSRC":
        widths = (1, values[2], 1, 2)
    elif op in ("HTOA", "ATOH", "BTOA", "ATOB"):
        digits = values[1]
        if not 1 <= digits <= (4 if "H" in op else 5):
            raise CompileError(f"invalid {op} digit count")
        widths = (digits, 1, 1) if op.startswith("A") else (1, 1, digits)
    elif op in ("SFTL", "SFTR"):
        _, fill, bits, shift = values
        if fill > 1 or not 1 <= shift <= min(bits, 15):
            raise CompileError("invalid shift fill, length or distance")
        widths = ((bits + 15) // 16, 1, 1, 1)
    elif op in ("BCNT", "ENCO"):
        if not 1 <= values[1] <= 256:
            raise CompileError(f"{op} count must be 1..256")
        widths = ((values[1] + 15) // 16, 1, 1)
    for v, width in zip(values, widths):
        span(v, width)
