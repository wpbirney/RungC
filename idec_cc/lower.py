"""Translate sequential scan semantics into a sequence of ladder networks."""

from dataclasses import dataclass

from .catalog import COILS, COUNTERS, TIMERS, WORD
from .compiler import MATH, Expr, numeric_kind, parse
from .devices import CompileError, Device
from .forms import CONTACT_ID, FORMS, TYPED_FORMS, form_width
from .numeric import MODES, result_words, words

ARITH = {
    "+": "ADD",
    "-": "SUB",
    "*": "MUL",
    "/": "DIV",
    "%": "DIV",
    "&": "ANDW",
    "|": "ORW",
    "^": "XORW",
    "~": "MOVN",
}
CMP = {"==": "=", "!=": "<>", "<": "<", ">": ">", "<=": "<=", ">=": ">="}
INVERSE = dict(zip(("=", "<>", ">", "<", ">=", "<="), ("<>", "=", "<=", ">=", "<", ">")))
ALWAYS = ("+", "M8125")


def width(test):
    if test[0] == "parallel":
        return max(map(len, test[1:]))
    if test[0].startswith("LC"):
        return 2
    return max(1, len(test) - 1)


def invert(test):
    op, *args = test
    if op in ("+", "-"):
        return ("-" if op == "+" else "+", *args)
    return ("LC" + INVERSE[op[2:]], *args)


@dataclass(frozen=True)
class Network:
    line: int
    tests: tuple
    output: tuple
    instance: int = 0
    mode: str = "W"
    repeat: int = 0
    mask: int = 0

    def listing(self):
        for i, (op, *args) in enumerate(self.tests):
            if op == "inputs":
                for kind, addr in args:
                    yield ("LOD " if kind == "+" else "LODN ") + addr
            elif op in ("SOTU", "SOTD"):
                yield op
            elif op == "parallel":
                for j, branch in enumerate(args):
                    if j and len(branch) == 1:
                        kind, addr = branch[0]
                        yield ("ORN " if kind == "-" else "OR ") + addr
                    else:
                        for k, (kind, addr) in enumerate(branch):
                            yield ("AND" if k else "LOD") + ("N " if kind == "-" else " ") + addr
                        if j:
                            yield "ORLOD"
                if i:
                    yield "ANDLOD"
            else:
                if op in ("+", "-"):
                    op = ("AND" if i else "LOD") + ("N" if op == "-" else "")
                elif op not in CONTACT_ID:
                    op += f"({args.pop()})"
                yield " ".join((op, *args))
                if i and op.startswith("LC"):
                    yield "ANDLOD"
        op, *args = self.output
        if op == "fork":
            for i, (path, action, address) in enumerate(args):
                yield "BPS" if i == 0 else "BPP" if i == len(args) - 1 else "BRD"
                for kind, addr in path:
                    yield ("AND " if kind == "+" else "ANDN ") + addr
                yield action + " " + address
            return
        kind = FORMS[op].kind if op in FORMS else self.mode if op in WORD else ""
        if op in TYPED_FORMS:
            kind = self.mode
        if self.repeat:
            args = [v + ("[]" if self.mask & (1 << i) else "") for i, v in enumerate(args)]
            args.append(str(self.repeat))
        if op in FORMS and FORMS[op].signature.startswith("x"):
            args[0] = '"' + args[0] + '"'
        if op == "CVDT":
            yield " ".join((op, self.mode, *args))
        else:
            yield " ".join((op + (f"({kind})" if kind else ""), *args))


def listing(program):
    parts = []
    for title, networks in program.items():
        if len(program) > 1:
            parts.append(f"// {title}")
        parts.extend("\n".join(r.listing()) for r in networks)
    return "\n\n".join(parts) + "\n"


class Lower:
    def __init__(self):
        self.networks = []
        self.bit_index = 0
        self.pidd_count = 0
        self.word_index = 8000
        self.line = 1

    def bit(self):
        if self.bit_index >= 80:
            raise CompileError("out of M7900..M7997 temporaries")
        block, offset = divmod(self.bit_index, 8)
        self.bit_index += 1
        return f"M{7997 - block * 10 - offset}"

    def word(self, width=1):
        self.word_index -= width
        if self.word_index < 7900:
            raise CompileError("out of D7900..D7999 temporaries")
        return f"D{self.word_index}"

    def emit(self, tests, op, *args, mode="W", repeat=0, mask=0):
        tests = tuple(tests) or (
            () if op in ("JEND", "MCR", "NOP", "LABEL", "COMRF", "CWRD", "CWWT") else (ALWAYS,)
        )
        # Keep only one set of parallel paths in a network. Larger expressions
        # are split across relays to fit WindLDR's nine-column grid.
        while sum(t[0] == "parallel" for t in tests) > 1:
            i = next(i for i, t in enumerate(tests) if t[0] == "parallel")
            tests = (*tests[:i], self.capture((tests[i],)), *tests[i + 1 :])
        limit = 8
        if op == "UMACRO":
            limit = 6
        elif op in FORMS:
            limit = 9 - form_width(op, args)
        elif op in WORD:
            limit = 4
        while sum(width(t) for t in tests) > limit:
            # Combine two tests if they fit together, or shrink the wider one.
            if len(tests) == 1 or width(tests[0]) > limit:
                tests = (self.capture(tests[:1]), *tests[1:])
            elif width(tests[0]) + width(tests[1]) <= 8:
                tests = (self.capture(tests[:2]), *tests[2:])
            else:
                i = 0 if width(tests[0]) > width(tests[1]) else 1
                tests = (*tests[:i], self.capture((tests[i],)), *tests[i + 1 :])
        instance = 0
        if op == "PIDD":
            if self.pidd_count >= 32:
                raise CompileError("at most 32 PIDD controllers")
            instance = self.pidd_count
            self.pidd_count += 1
        self.networks.append(
            Network(self.line, tests, (op, *map(str, args)), instance, mode, repeat, mask)
        )

    def array_access(self, device, gate, *, write=None):
        # Snapshot a mutable index once per statement. Test the same widened
        # value that is used for the offset, even for a compound assignment.
        mode = MODES[device.kind]
        stride = words(mode)
        index = device.index
        if index not in self.indices:
            value = self.arithmetic(index, gate, "W")
            self.indices[index] = self.word(2)
            self.emit(gate, "CVDT", value, self.indices[index], mode="WTOL")
        position = self.indices[index]
        bound = str(device.remaining // stride)
        valid = (*gate, ("LC<", position, bound, "L"))
        if stride == 2:
            self.emit(valid, "MUL", position, 2, "P15", mode="L")
        else:
            self.emit(valid, "MOV", position, "P15", mode="L")
        indirect = f"{device}:P15"
        if write is not None:
            self.emit(valid, "MOV", write, indirect, mode=mode)
            return
        out = self.word(stride)
        self.emit(gate, "MOV", 0, out, mode=mode)
        self.emit(valid, "MOV", indirect, out, mode=mode)
        return out

    def arithmetic(self, expr, gate, mode, dest=None):
        if expr.op == "device" and expr.value.index:
            value = self.array_access(expr.value, gate)
            if dest:
                self.emit(gate, "MOV", value, dest, mode=mode)
            return value
        if expr.op in MODES or expr.op in MATH:
            # The math blocks consume register pairs. Materialize constants
            # in the input mode, including word inputs to CVDT.
            source_mode = MODES[expr.value] if expr.op in MODES else "F"
            args = []
            for arg in expr.args:
                if arg.op == "literal":
                    tmp = self.word(words(source_mode))
                    self.arithmetic(arg, gate, source_mode, tmp)
                    args.append(tmp)
                else:
                    args.append(self.arithmetic(arg, gate, source_mode))
            out = dest or self.word(words(mode))
            if expr.op in MODES:
                self.emit(gate, "CVDT", *args, out, mode=source_mode + "TO" + mode)
            else:
                self.emit(gate, MATH[expr.op], *args, out, mode="F")
            return out
        if expr.op == "literal" and mode == "W" and expr.value < 0:
            out = dest or self.word()
            self.emit(gate, "SUB", 0, -expr.value, out)
            return out
        if expr.op in ("device", "literal"):
            value = str(expr.value)
            if dest:
                self.emit(gate, "MOV", value, dest, mode=mode)
            return value
        if expr.op in ("<<", ">>"):
            a, b = expr.args
            if b.kind != "literal":
                raise CompileError("word shift needs a constant distance")
            out = dest or self.word()
            self.arithmetic(a, gate, mode, out)
            if b.value:
                self.emit(gate, "SFTL" if expr.op == "<<" else "SFTR", out, 0, 16, b.value)
            return out
        if expr.op not in ARITH:
            raise CompileError(f"no ladder lowering for {expr.op}")
        args = [self.arithmetic(x, gate, mode) for x in expr.args]
        if expr.op == "-" and len(args) == 1:
            args.insert(0, "0")
        op = ARITH[expr.op]
        size = words(mode)
        footprint = result_words(op, mode)
        if footprint > size:
            # Never overwrite adjacent user registers. The template uses
            # upper word first for products. DIV always puts quotient first.
            base = self.word(footprint)
            self.emit(gate, op, *args, base, mode=mode)
            offset = size if expr.op in ("*", "%") else 0
            value = f"D{self.word_index + offset}"
            if dest:
                self.emit(gate, "MOV", value, dest, mode=mode)
            return value
        out = dest or self.word(size)
        if mode != "F" and op in ("ADD", "SUB") and args == [out, "1"]:
            self.emit(gate, "INC" if op == "ADD" else "DEC", out, mode=mode)
        else:
            self.emit(gate, op, *args, out, mode=mode)
        return out

    def capture(self, tests):
        tmp = self.bit()
        self.emit(tests, "OUT", tmp)
        return ("+", tmp)

    def condition(self, expr, gate, neg=False, nested=False):
        if expr.op in CONTACT_ID:
            tests = ((expr.op, *(str(a.value) for a in expr.args)),)
            return (invert(self.capture(tests)),) if neg else tests
        if expr.op in ("SOTU", "SOTD"):
            tests = self.condition(expr.args[0], gate) + ((expr.op,),)
            if neg or gate or nested:
                pulse = self.capture(tests)
                return (invert(pulse) if neg else pulse,)
            return tests
        if expr.op == "!":
            return self.condition(expr.args[0], gate, not neg, nested)
        if expr.op == "device":
            return (("-" if neg else "+", str(expr.value)),)
        if expr.op == "literal":
            return (ALWAYS if bool(expr.value) != neg else invert(ALWAYS),)
        if expr.op in ("&&", "||"):
            parts = [self.condition(a, gate, neg, nested=True) for a in expr.args]
            if (expr.op == "&&") != neg:
                return parts[0] + parts[1]
            branches = []
            for part in parts:
                if len(part) == 1 and part[0][0] == "parallel":
                    branches.extend(part[0][1:])
                elif len(part) <= 8 and all(t[0] in ("+", "-") for t in part):
                    branches.append(part)
                else:
                    branches.append((self.capture(part),))
            while len(branches) > 8:
                first = self.capture((("parallel", *branches[:8]),))
                branches = [(first,), *branches[8:]]
            return (("parallel", *branches),)
        if expr.op in CMP:
            if any(x.kind == "bit" for x in expr.args):
                a, b = expr.args
                if expr.op in ("==", "!=") and b.kind == "literal":
                    return self.condition(a, gate, neg ^ (expr.op == "!=") ^ (b.value == 0), nested)

                def contact(arg):
                    tests = self.condition(arg, gate)
                    if len(tests) == 1 and tests[0][0] in ("+", "-"):
                        return tests[0]
                    return self.capture(tests)

                left, right = contact(a), contact(b)
                if expr.op in ("==", "!="):
                    if neg != (expr.op == "!="):
                        left = invert(left)
                    return (("parallel", (left, right), (invert(left), invert(right))),)
                if expr.op in ("<", ">="):
                    left, right = right, left
                if neg != (expr.op in ("<=", ">=")):
                    return (("parallel", (invert(left),), (right,)),)
                return (left, invert(right))
            mode = MODES[numeric_kind(expr.args)]
            test = ("LC" + CMP[expr.op], *(self.arithmetic(a, gate, mode) for a in expr.args), mode)
            return (invert(test) if neg else test,)
        raise CompileError(f"unsupported condition {expr.op}")

    def block(self, stmts, gate=(), controlled=False):
        for s in stmts:
            self.line = s.line
            self.indices = {}
            d = str(s.dest)
            if s.op == "fork":
                prefix = gate + self.condition(s.expr, gate)
                paths = []
                for branch in s.body:
                    path = self.condition(branch.expr, gate)
                    if len(prefix) + len(path) > 8 or any(
                        t[0] not in ("+", "-") for t in prefix + path
                    ):
                        raise CompileError(
                            "parallel outputs need series contacts fitting eight cells"
                        )
                    coil = branch.body[0]
                    paths.append((path, coil.op, str(coil.dest)))
                self.networks.append(Network(s.line, prefix, ("fork", *paths)))
            elif s.op in ("master", "skip_if"):
                if gate or controlled:
                    raise CompileError("master and skip_if must be top-level scan blocks")
                start, end = ("MCS", "MCR") if s.op == "master" else ("JMP", "JEND")
                self.emit(self.condition(s.expr, ()), start)
                self.block(s.body, controlled=True)
                self.emit((), end)
            elif s.op in ("LCAL", "NOP", "UMACRO"):
                self.emit(gate, s.op, *s.operands)
            elif s.op in ("if", "when"):
                tests = self.condition(s.expr, gate)
                # Both branches must use the entry value, even if the first
                # one changes a device used in the condition.
                stable = all(t[0] in ("+", "-") and t[1].startswith("I") for t in tests)
                first = s.body[0]
                single = first.op in WORD.keys() | COILS | TIMERS | {"set", "reset"}
                if first.op == "=" and first.dest.kind == "word":
                    single = (
                        not first.dest.index
                        and first.expr.op not in MODES
                        and first.expr.op not in MATH
                        and first.expr.op not in ("*", "/", "%", "<<", ">>")
                        and all(not x.args for x in first.expr.args)
                    )
                if s.op == "if" and (
                    (not stable and (s.other or len(s.body) > 1 or not single))
                    or (s.other and len(tests) > 1)
                ):
                    tests = (self.capture(tests),)
                self.block(s.body, gate + tests)
                if s.other:
                    self.block(s.other, gate + (invert(tests[0]),))
            elif s.op in ("LABEL", "COMRF", "CWRD", "CWWT") and (gate or controlled):
                raise CompileError(f"{s.op} must be at top level")
            elif s.op in FORMS:
                self.emit(gate, s.op, *s.operands, mode=s.mode, repeat=s.repeat, mask=s.mask)
            elif s.op in COUNTERS:
                if gate:
                    raise CompileError(
                        "place counters directly inside scan and supply all input conditions"
                    )
                contacts = []
                for arg in s.expr.args:
                    tests = self.condition(arg, ())
                    contacts.append(
                        tests[0]
                        if len(tests) == 1 and tests[0][0] in ("+", "-")
                        else self.capture(tests)
                    )
                self.emit((("inputs", *contacts),), s.op, d, *s.operands)
            elif s.op in COILS | TIMERS:
                self.emit(gate, s.op, d, *s.operands)
            elif s.op in WORD:
                self.emit(
                    gate,
                    s.op,
                    *s.operands,
                    d,
                    mode=MODES[s.dest.kind],
                    repeat=s.repeat,
                    mask=s.mask,
                )
            elif s.op in ("set", "reset"):
                self.emit(gate, "SET" if s.op == "set" else "RST", d)
            elif s.op == "toggle":
                old = self.capture((("+", d),))
                self.emit(gate + (old,), "RST", d)
                self.emit(gate + (invert(old),), "SET", d)
            elif s.dest.index:
                value = self.arithmetic(s.expr, gate, MODES[s.dest.kind])
                self.array_access(s.dest, gate, write=value)
            elif s.dest.kind in MODES:
                self.arithmetic(s.expr, gate, MODES[s.dest.kind], d)
            elif not gate:
                self.emit(self.condition(s.expr, gate), "OUT", d)
            elif s.expr.op == "literal":
                self.emit(gate, "SET" if s.expr.value else "RST", d)
            else:
                new = self.capture(self.condition(s.expr, gate))
                self.emit(gate + (new,), "SET", d)
                self.emit(gate + (invert(new),), "RST", d)


def check_devices(nodes):
    for s in nodes:
        pending = [s.expr, s.dest, *s.operands]
        while pending:
            d = pending.pop()
            if isinstance(d, Expr):
                pending.extend(d.args)
                pending.append(d.value)
                continue
            if not isinstance(d, Device):
                continue
            if d.index:
                pending.append(d.index)
            if d.bank in ("D", "M") and 7900 <= d.number < 8000:
                raise CompileError(f"line {s.line}: {d} reserved for compiler temporaries")
            if d.bit is not None or d.bank not in ("D", "Q", "I", "M", "T", "C", "R", "A"):
                raise CompileError(f"line {s.line}: unsupported ladder device {d}")
        check_devices(s.body + s.other)


def lower(source, cpu="C24", expansion=False):
    sections = parse(source, cpu, expansion)
    program = {}
    taken = set()
    sub_count = sum(not name.startswith("macro ") for name in sections)
    compiler = Lower()
    try:
        for title, body in sections.items():
            check_devices(body)
            compiler.networks = []
            compiler.block(body)
            labels = set()
            for rung in compiler.networks:
                if title.startswith("macro ") and rung.output[0] in (
                    "UMACRO",
                    "MCS",
                    "MCR",
                    "JMP",
                    "JEND",
                    "LCAL",
                    "LABEL",
                    "DJNZ",
                    "LJMP",
                ):
                    raise CompileError(f"line {rung.line}: {rung.output[0]} forbidden in macro")
                if rung.output[0] == "LABEL":
                    label = int(rung.output[1])
                    if label < sub_count or label in taken:
                        raise CompileError(f"line {rung.line}: duplicate or reserved label {label}")
                    labels.add(label)
                    taken.add(label)
            for rung in compiler.networks:
                if rung.output[0] in ("DJNZ", "LJMP") and int(rung.output[-1]) not in labels:
                    raise CompileError(f"line {rung.line}: missing local label {rung.output[-1]}")
            program[title] = tuple(compiler.networks)
    except RecursionError:
        raise CompileError("expression too deeply nested") from None
    except CompileError as exc:
        if str(exc).startswith("line "):
            raise
        raise CompileError(f"line {compiler.line}: {exc}") from None
    return program
