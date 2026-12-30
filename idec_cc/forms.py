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


FORMS = {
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
    "CVDT": Form(1296, "dD", "W", (1, 2), "WTOF", True),
    "AVRG": Form(1137, "dikDb", "W", (1, 1, 1, 3, 1)),
    "FIFOF": Form(1340, "kkDm", "W", (), "0"),
    "FIEX": Form(1341, "d", "W", (), "0"),
    "FOEX": Form(1342, "D", "W", (), "0"),
    "DTDV": Form(1117, "sD", "W", (1, 2)),
    "DTCB": Form(1118, "dD", "W", (2, 1)),
    "ALT": Form(1278, "b", ""),
    "ENCO": Form(1275, "dkD", ""),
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
for number, op in enumerate("RAD DEG SIN COS TAN ASIN ACOS ATAN LOG10 EXP LOGE".split(), 1297):
    FORMS[op] = Form(number, "dD", "F", (2, 2))

RELATIONS = dict(zip("EQ NE LT GT LE GE".split(), "= <> < > <= >=".split()))
ALIASES = {"CMP_" + key: "CMP" + symbol for key, symbol in RELATIONS.items()}
for number, op in enumerate(ALIASES.values(), 1334):
    FORMS[op] = Form(number, "ssb", repeat=True)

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
    if size < 1 or not (d.number + size <= 7900 or 10000 <= d.number and d.number + size <= 56000):
        raise CompileError(f"unsupported D register range at {d} for {size} words")


def validate(op, values):
    form = FORMS[op]
    for kind, v in zip(form.signature, values):
        if kind == "k":
            valid = isinstance(v, int)
        elif kind in ("m", "i", "t"):
            bank = {"m": "M", "i": "I", "t": "T"}[kind]
            valid = isinstance(v, Device) and v.bank == bank and (kind != "m" or v.writable)
        elif kind == "b":
            valid = isinstance(v, Device) and v.writable and v.bank in ("M", "Q")
        else:
            valid = (kind == "s" and isinstance(v, int)) or (
                isinstance(v, Device) and v.kind == "word" and (kind != "D" or v.writable)
            )
        if not valid:
            raise CompileError(f"invalid {op} operand {v}")
    widths = form.spans or (1,) * len(values)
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
    elif op == "NRS":
        widths = (1, 1, values[0])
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
