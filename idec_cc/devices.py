"""FC6A device families from B2342(2), chapter 2."""

import re
from dataclasses import dataclass
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from .compiler import Expr


class CompileError(ValueError):
    pass


# Onboard I/Q maxima. The last digit of I/Q/M is octal.
CPUS = {"C16": (10, 6), "C24": (15, 11), "C40": (27, 17), "D16": (7, 7), "D32": (17, 17)}
ADDRESS = re.compile(r"(TC|TP|CC|CP|[IQMDRTC])([0-9]{1,6})(?:\.([0-9]{1,2}))?", re.I)


@dataclass(frozen=True)
class Device:
    bank: str
    number: int
    bit: int | None = None
    numeric: str | None = None
    # Number of words left in a declared D array, starting at this address.
    remaining: int | None = None
    index: "Expr | None" = None
    internal: bool = False

    @property
    def kind(self):
        if self.numeric:
            return self.numeric
        return (
            "bit" if self.bit is not None or self.bank in ("I", "Q", "M", "R", "T", "C") else "word"
        )

    @property
    def writable(self):
        if self.bank == "M" and 8000 <= self.number < 10000:
            return False
        if self.bank == "D":
            return not 8000 <= self.number < 10000
        return self.bank in ("Q", "M", "R", "A")

    def __str__(self):
        return f"{self.bank}{self.number}" + ("" if self.bit is None else f".{self.bit}")


def device(name, cpu, expansion=False):
    m = ADDRESS.fullmatch(name)
    if not m:
        raise CompileError(f"unknown name or device {name!r}")
    bank, digits, bit = m.groups()
    bank, n = bank.upper(), int(digits)
    plus = cpu.startswith("D")
    if bank in ("I", "Q", "M") and n % 10 > 7:
        raise CompileError(f"{name} must end in 0..7")
    if bit is not None and (bank != "D" or int(bit) > 15):
        raise CompileError(f"invalid bit selector in {name}")
    if bank in ("I", "Q"):
        onboard = CPUS[cpu][bank == "Q"]
        valid = n <= onboard
        if expansion:
            valid |= 30 <= n <= (507 if cpu == "C16" else 627)
            valid |= 630 <= n <= (643 if plus else 637 if cpu == "C40" else 633)
            valid |= plus and 1000 <= n <= 10597 and n % 1000 <= 597
    elif bank == "M":
        valid = n <= 21247 if plus else n <= 8317 or 10000 <= n <= 17497
    elif bank == "D":
        valid = n <= (8899 if plus else 8499) or 10000 <= n <= (61999 if plus else 55999)
        valid |= plus and 70000 <= n <= 269999
    elif bank in ("T", "TP", "TC"):
        valid = n <= (1999 if plus else 1023)
    else:
        valid = n <= (255 if bank == "R" else 511)
    if not valid:
        raise CompileError(
            f"{name} outside FC6A-{cpu} range"
            + (" (expansion disabled)" if bank in ("I", "Q") and not expansion else "")
        )
    return Device(bank, n, None if bit is None else int(bit))
