"""Parse and type-check C-style FC6A source."""

import re
from dataclasses import dataclass

from .catalog import AUTOMATIC, COILS, COUNTERS, EDGES, TIMERS, UNAVAILABLE, WORD
from .devices import ADDRESS, CompileError, Device, device
from .forms import ALIASES, CONTACTS, FORMS, span, validate

TOKEN = re.compile(
    r'"[^"\\\r\n]*"|'
    r"//[^\n]*|/\*.*?\*/|\s+|0[xX][a-fA-F0-9]+|[0-9]+|"
    r"[A-Za-z_]\w*(?:\.\d+)?|\+\+|--|&&|\|\||==|!=|<=|>=|<<|>>|[+*/%&|^-]=|.",
    re.ASCII | re.DOTALL,
)
LEVELS = ("||", "&&", "|", "^", "&", "== !=", "< <= > >=", "<< >>", "+ -", "* / %")
PREC = {op: i for i, level in enumerate(LEVELS, 1) for op in level.split()}


@dataclass(frozen=True)
class Expr:
    op: str
    kind: str
    args: tuple = ()
    value: int | Device | None = None

    def text(self):
        if self.op == "literal":
            return str(self.value)
        if self.op == "device":
            return f"[{self.value}]"
        if len(self.args) == 1:
            return f"({self.op}{self.args[0].text()})"
        a, b = self.args
        return f"({a.text()} {self.op} {b.text()})"


@dataclass(frozen=True)
class Statement:
    line: int
    op: str
    dest: Device | None = None
    expr: Expr | None = None
    body: tuple = ()
    other: tuple = ()
    operands: tuple = ()


def require(expr, kind):
    if expr.kind == kind or (expr.kind == "literal" and (kind == "word" or expr.value in (0, 1))):
        return
    raise CompileError(f"expected {kind}, got {expr.text()}")


def binary(op, a, b):
    if op in ("&&", "||"):
        require(a, "bit")
        require(b, "bit")
        kind = "bit"
    elif op in ("==", "!=", "<", ">", "<=", ">="):
        kind = "bit"
        operand = "bit" if "bit" in (a.kind, b.kind) else "word"
        require(a, operand)
        require(b, operand)
    else:
        require(a, "word")
        require(b, "word")
        if op in ("/", "%") and b.value == 0:
            raise CompileError("division by zero")
        if op in ("<<", ">>") and b.kind == "literal" and b.value >= 16:
            raise CompileError("word shift must be 0..15")
        kind = "word"
    return Expr(op, kind, (a, b))


class Parser:
    def __init__(self, source, cpu="C24", expansion=False):
        self.cpu = cpu
        self.expansion = expansion
        self.names = {}
        self.timers = set()
        self.counters = set()
        self.shifts = set()
        self.fifo = None
        self.functions = {}
        self.macros = {}
        self.depth = 1
        self.tokens = []
        line = 1
        for match in TOKEN.finditer(source):
            token = match[0]
            if not token.isspace() and not token.startswith(("//", "/*")):
                self.tokens.append((token, line))
            line += token.count("\n")
        self.tokens.append(("", line))
        self.pos = 0

    @property
    def token(self):
        return self.tokens[self.pos][0]

    @property
    def line(self):
        return self.tokens[self.pos][1]

    def take(self, wanted=None):
        value = self.token
        if wanted == ";" and value != ";" and self.pos and self.tokens[self.pos - 1][1] < self.line:
            self.pos -= 1
            raise CompileError("missing semicolon")
        if not value or (wanted is not None and wanted != value):
            raise CompileError(f"expected {wanted or 'token'}, got {value or 'end of file'}")
        self.pos += 1
        return value

    def accept(self, value):
        if self.token == value:
            self.take()
            return True
        return False

    def resolve(self, name):
        if name in self.names:
            return self.names[name]
        return device(name, self.cpu, self.expansion)

    def literal(self, limit=65535):
        token = self.take()
        if not token[0].isdigit() or len(token) > 16:
            raise CompileError("expected unsigned word literal")
        value = int(token, 16 if token.lower().startswith("0x") else 10)
        if value > limit:
            raise CompileError(f"literal exceeds {limit}")
        return value

    def expression(self, minimum=1):
        if self.accept("("):
            a = self.expression()
            self.take(")")
        elif self.token in ("!", "~", "-"):
            op = self.take()
            arg = self.expression(11)
            kind = "bit" if op == "!" else "word"
            require(arg, kind)
            a = Expr(op, kind, (arg,))
        elif self.token and self.token[0].isdigit():
            a = Expr("literal", "literal", value=self.literal())
        elif self.token in CONTACTS:
            op, _ = CONTACTS[self.take()]
            self.take("(")
            source = self.resolve(self.take())
            if not isinstance(source, Device) or source.bank != op[0] or source.bit is not None:
                raise CompileError(f"{op} expects a {op[0]} device")
            self.take(",")
            value = self.literal() if self.token[:1].isdigit() else self.resolve(self.take())
            if not isinstance(value, int):
                raise CompileError("expected a constant preset")
            self.take(")")
            a = Expr(
                op,
                "bit",
                (
                    Expr("device", source.kind, value=source),
                    Expr("literal", "literal", value=value),
                ),
            )
        elif self.token in EDGES:
            op = EDGES[self.take()]
            self.take("(")
            arg = self.expression()
            self.take(")")
            require(arg, "bit")
            a = Expr(op, "bit", (arg,))
        else:
            v = self.resolve(self.take())
            if isinstance(v, int):
                a = Expr("literal", "literal", value=v)
            else:
                a = Expr("device", v.kind, value=v)
        while PREC.get(self.token, 0) >= minimum:
            op = self.take()
            a = binary(op, a, self.expression(PREC[op] + 1))
        return a

    def block(self):
        self.take("{")
        if self.token == "}":
            raise CompileError("empty block")
        statements = []
        while not self.accept("}"):
            statements.append(self.statement())
        return tuple(statements)

    def destination(self):
        d = self.resolve(self.take())
        if not isinstance(d, Device) or not d.writable:
            raise CompileError(f"cannot write to {d}")
        return d

    def statement(self):
        line = self.line
        if self.token == "when":
            return self.rung()
        if self.token in ("master", "skip_if"):
            op = self.take()
            self.take("(")
            condition = self.expression()
            require(condition, "bit")
            self.take(")")
            return Statement(line, op, expr=condition, body=self.block())
        if self.token in AUTOMATIC | UNAVAILABLE:
            return self.action()
        if self.token in self.functions or self.token in self.macros or self.token == "NOP":
            return self.action()
        if self.token in COUNTERS:
            return self.counter()
        if self.token in WORD.keys() | TIMERS | COILS | FORMS.keys() | ALIASES.keys():
            return self.action()
        if self.accept("if"):
            self.take("(")
            condition = self.expression()
            self.take(")")
            require(condition, "bit")
            body = self.block()
            other = ()
            if self.accept("else"):
                other = (self.statement(),) if self.token == "if" else self.block()
            return Statement(line, "if", expr=condition, body=body, other=other)
        if self.token in ("set", "reset", "toggle"):
            op = self.take()
            self.take("(")
            d = self.destination()
            if d.kind != "bit":
                raise CompileError(f"{op} needs a bit")
            self.take(")")
            self.take(";")
            return Statement(line, op, d)
        d = self.destination()
        op = self.take()
        if op in ("++", "--"):
            if d.kind != "word":
                raise CompileError("increment and decrement need a word")
            self.take(";")
            return Statement(line, "INC" if op == "++" else "DEC", d)
        if op not in ("=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^="):
            raise CompileError("expected assignment")
        value = self.expression()
        if op != "=":
            value = binary(op[0], Expr("device", d.kind, value=d), value)
        require(value, d.kind)
        self.take(";")
        return Statement(line, "=", d, value)

    def counter(self):
        line = self.line
        op = self.take()
        self.take("(")
        d = self.resolve(self.take())
        shift = op.startswith("SFR")
        if not isinstance(d, Device) or d.bank != ("R" if shift else "C"):
            raise CompileError("expected an R register" if shift else "expected a C counter")
        double = not shift and len(op) == 4
        allocated = {d.number, d.number + int(double)}
        if not shift and (max(allocated) > 511 or self.counters & allocated):
            raise CompileError(f"counter conflict or out of range at {d}")
        if not shift:
            self.counters.update(allocated)
        self.take(",")
        preset = (
            self.literal(0xFFFFFFFF if double else 65535)
            if self.token[:1].isdigit()
            else self.resolve(self.take())
        )
        if not isinstance(preset, int):
            raise CompileError("expected constant counter preset")
        if shift:
            if not 1 <= preset <= 256 - d.number:
                raise CompileError("invalid shift register range")
            bits = set(range(d.number, d.number + preset))
            if self.shifts & bits:
                raise CompileError("overlapping shift registers")
            self.shifts.update(bits)
        inputs = []
        for _ in range(2 if op.startswith("CNT") else 3):
            self.take(",")
            arg = self.expression()
            require(arg, "bit")
            inputs.append(arg)
        self.take(")")
        self.take(";")
        return Statement(line, op, d, Expr("inputs", "bit", tuple(inputs)), operands=(preset,))

    def rung(self):
        line = self.line
        self.take("when")
        self.take("(")
        condition = self.expression()
        require(condition, "bit")
        self.take(")")
        if self.token == "{":
            branches = self.block()
            if not 2 <= len(branches) <= 8 or any(
                b.op != "when" or b.body[0].op not in COILS for b in branches
            ):
                raise CompileError("parallel outputs require 2..8 when clauses ending in coils")
            return Statement(line, "fork", expr=condition, body=branches)
        return Statement(line, "when", expr=condition, body=(self.action(),))

    def action(self):
        line = self.line
        name = self.take()
        self.take("(")
        if name in self.macros:
            argument = self.destination()
            if argument.bank != "D":
                raise CompileError("macro argument must be a writable D register")
            self.take(")")
            self.take(";")
            return Statement(line, "UMACRO", operands=(self.macros[name][0], argument))
        if name in self.functions:
            number, depth, _ = self.functions[name]
            self.depth = max(self.depth, depth + 1)
            if self.depth > 4:
                raise CompileError("LCAL depth exceeds four levels including the scan")
            self.take(")")
            self.take(";")
            return Statement(line, "LCAL", operands=(number,))
        op = name.upper()
        if op in UNAVAILABLE:
            raise CompileError(f"{op} is unavailable on the FC6A-C24P1CE")
        if op in AUTOMATIC:
            raise CompileError(f"WindLDR generates {op} automatically")
        args = []
        op = ALIASES.get(op, op)
        if op == "NOP":
            d = None
        elif op in FORMS:
            for i, kind in enumerate(FORMS[op].signature):
                if i:
                    self.take(",")
                if kind == "x":
                    value = self.take()
                    if len(value) < 2 or not value.startswith('"') or not value.endswith('"'):
                        raise CompileError("expected quoted text")
                    args.append(value[1:-1])
                else:
                    args.append(
                        self.literal() if self.token[:1].isdigit() else self.resolve(self.take())
                    )
            validate(op, args)
            if op == "FIFOF":
                if self.fifo is not None:
                    raise CompileError("only FIFO format 0 is supported")
                self.fifo = args[0]
            elif op in ("FIEX", "FOEX"):
                if not self.fifo:
                    raise CompileError("declare FIFOF before FIEX or FOEX")

                span(args[0], self.fifo)
            d = None
        elif op in TIMERS:
            d = self.resolve(self.take())
            if not isinstance(d, Device) or d.bank != "T":
                raise CompileError("expected timer address")
            if d in self.timers:
                raise CompileError(f"duplicate timer {d}")
            self.timers.add(d)
            self.take(",")
            v = self.literal() if self.token[:1].isdigit() else self.resolve(self.take())
            if not isinstance(v, int) and (v.bank != "D" or v.bit is not None):
                raise CompileError("expected constant or D register preset")
            args.append(v)
        elif op in COILS:
            d = self.destination()
            if d.bank not in ("Q", "M"):
                raise CompileError("expected a Q or M coil")
        elif op in WORD:
            for _ in range(WORD[op] - 1):
                v = self.literal() if self.token[:1].isdigit() else self.resolve(self.take())
                if not isinstance(v, int) and (v.bank != "D" or v.bit is not None):
                    raise CompileError("expected a word or D register")
                args.append(v)
                self.take(",")
            if op == "XCHG" and (isinstance(args[0], int) or not args[0].writable):
                raise CompileError("XCHG needs two writable D registers")
            if op == "RNDM" and (
                not all(isinstance(v, int) for v in args) or not 0 <= args[0] < args[1] <= 32767
            ):
                raise CompileError("RNDM needs two increasing constants in 0..32767")
            if op == "SUM":
                start, count = args
                if (
                    isinstance(start, int)
                    or not isinstance(count, int)
                    or count == 0
                    or not (
                        start.number + count <= 7900
                        or 10000 <= start.number
                        and start.number + count <= 56000
                    )
                ):
                    raise CompileError("invalid SUM source range")
            if op == "DIV" and args[1] == 0:
                raise CompileError("division by zero")
            d = self.destination()
            if d.kind != "word":
                raise CompileError("expected word destination")
            if op in ("MUL", "DIV", "SUM") and not device(f"D{d.number + 1}", self.cpu).writable:
                raise CompileError("invalid second destination register")
        else:
            raise CompileError(f"unsupported ladder action {op}")
        self.take(")")
        self.take(";")
        return Statement(line, op, d, operands=tuple(args))

    def check_name(self, name):
        if (
            not re.fullmatch(r"[A-Za-z_]\w*", name)
            or ADDRESS.fullmatch(name)
            or name in AUTOMATIC | UNAVAILABLE
            or name in FORMS
            or name in CONTACTS
            or name in ALIASES
            or name in self.macros
            or name in self.functions
            or name in self.names
            or name in EDGES
            or name in WORD
            or name in COILS | TIMERS | COUNTERS
            or name
            in "macro UMACRO void bit word const if else scan when master skip_if NOP set reset toggle".split()
        ):
            raise CompileError(f"reserved or duplicate name {name!r}")

    def parse(self):
        while self.token in ("bit", "word", "const"):
            kind, name = self.take(), self.take()
            self.check_name(name)
            self.take("=")
            if kind == "const":
                v = self.literal()
            else:
                v = self.resolve(self.take())
                if not isinstance(v, Device) or v.kind != kind:
                    raise CompileError(f"{name} must alias a {kind} device")
            self.names[name] = v
            self.take(";")
        while self.accept("macro"):
            name = self.take()
            self.check_name(name)
            if len(name) > 20 or len(self.macros) >= 256:
                raise CompileError("macro name too long or too many macros")
            self.take("(")
            self.take("word")
            arg = self.take()
            self.check_name(arg)
            self.take(")")
            self.names[arg] = Device("A", 1)
            body = self.block()
            del self.names[arg]
            self.macros[name] = (len(self.macros), body)
        while self.accept("void"):
            name = self.take()
            self.check_name(name)
            if len(name) > 20 or len(self.functions) >= 255:
                raise CompileError("function name too long or too many functions")
            self.take("(")
            self.take(")")
            self.depth = 1
            body = self.block()
            self.functions[name] = (len(self.functions) + 1, self.depth, body)
        self.depth = 1
        rungs = []
        while self.token == "when":
            rungs.append(self.rung())
        if self.accept("scan"):
            rungs.extend(self.block())
        if self.token or not rungs:
            raise CompileError("expected when or scan")
        sections = {"0 Subroutine": tuple(rungs)}
        for name, (index, _, body) in self.functions.items():
            sections[f"{index} {name}"] = body
        for name, (index, body) in self.macros.items():
            sections[f"macro {index} {name}"] = body
        return sections


def parse(source, cpu="C24", expansion=False):
    parser = Parser(source, cpu, expansion)
    try:
        return parser.parse()
    except CompileError as e:
        raise CompileError(f"line {parser.line}: {e}") from None
    except RecursionError:
        raise CompileError(f"line {parser.line}: program too deeply nested") from None
