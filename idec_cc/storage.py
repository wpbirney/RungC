"""Static storage for non-recursive calls and block-scoped variables."""

from dataclasses import dataclass

from .devices import CompileError, Device
from .numeric import MODES, words


@dataclass
class Storage:
    # Locals grow up from the bottom of the reserved banks. Scratch grows
    # down from the top. Nested calls keep their callers' variables live.
    bits: int = 0
    registers: int = 0
    peak_bits: int = 0
    peak_registers: int = 0

    def allocate(self, kind):
        if kind == "bit":
            if self.bits >= 80:
                raise CompileError("out of internal relays for locals")
            block, offset = divmod(self.bits, 8)
            self.bits += 1
            self.peak_bits = max(self.bits, self.peak_bits)
            return Device("M", 7900 + block * 10 + offset, internal=True)
        size = words(MODES[kind])
        if self.registers + size > 100:
            raise CompileError("out of data registers for locals")
        address = 7900 + self.registers
        self.registers += size
        self.peak_registers = max(self.registers, self.peak_registers)
        return Device("D", address, numeric=kind, remaining=size, internal=True)

    def next_section(self):
        self.bits, self.registers = self.peak_bits, self.peak_registers
