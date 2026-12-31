"""Parse and type-check C-style FC6A source."""

import operator
import re
from dataclasses import dataclass, replace
from decimal import Decimal

from .catalog import AUTOMATIC, COILS, COUNTERS, EDGES, TIMERS, UNAVAILABLE, WORD
from .devices import ADDRESS, CompileError, Device, device
from .forms import ALIASES, CMP_BLOCKS, CONTACTS, FORMS, span, validate
from .numeric import (
    MODES,
    check_call,
    check_comparison,
    check_literal,
    check_transfer,
    words,
)

MATH = {name.lower(): name for name, form in FORMS.items() if form.kind == "F"}
MATH["sqrt"] = "ROOT"

TOKEN = re.compile(
    r'"[^"\\\r\n]*"|'
    r"//[^\n]*|/\*.*?\*/|\s+|0[xX][a-fA-F0-9]+|[0-9]+\.[0-9]+|[0-9]+|"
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
    value: int | str | Device | None = None

    def text(self):
        if self.op == "literal":
            return str(self.value)
        if self.op == "device":
            return f"[{self.value}]"
        if self.op in MATH or self.op in MODES:
            return f"{self.op}({', '.join(arg.text() for arg in self.args)})"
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
    repeat: int = 0
    mask: int = 0
    mode: str = "W"


def require(expr, kind):
    if expr.kind == kind:
        return
    if expr.kind == "literal":
        if kind in MODES:
            if kind == "word" and isinstance(expr.value, int) and expr.value < 0:
                # Legacy word negation is 0 - magnitude, with PLC borrow semantics.
                check_literal(-expr.value, kind)
            else:
                check_literal(expr.value, kind)
            return
        if expr.value in (0, 1):
            return
    if expr.kind == "number" and kind in MODES:
        check_operator(expr.op, kind)
        for child in expr.args:
            require(child, kind)
        return
    raise CompileError(f"expected {kind}, got {expr.text()}")


def check_operator(op, kind):
    if op in ("<<", ">>") and kind != "word":
        raise CompileError("shifts require word operands")
    if op in ("&", "|", "^", "~") and kind not in ("word", "dword"):
        raise CompileError("bitwise expressions require word or dword operands")
    if op == "%" and kind == "float":
        raise CompileError("float division has no remainder")


def numeric_kind(args, default="word"):
    return next((x.kind for x in args if x.kind in MODES), default)


def cast_source(expr):
    """A register determines the source type. Infer literal-only trees together."""
    if expr.kind in MODES:
        return expr.kind
    source = "word"
    pending = [expr]
    while pending:
        arg = pending.pop()
        if arg.op == "literal":
            if isinstance(arg.value, str):
                return "float"
            if arg.value < 0:
                source = "long"
            elif arg.value > 65535 and source == "word":
                source = "dword"
        pending.extend(arg.args)
    return source


def binary(op, a, b):
    comparison = op in ("==", "!=", "<", ">", "<=", ">=")
    if op in ("&&", "||") or (comparison and "bit" in (a.kind, b.kind)):
        require(a, "bit")
        require(b, "bit")
        return Expr(op, "bit", (a, b))
    if "bit" in (a.kind, b.kind):
        raise CompileError("expected numeric operands")
    # Literal-only trees inherit their type from the surrounding expression.
    kind = numeric_kind((a, b), "word" if comparison else "number")
    if kind != "number":
        require(a, kind)
        require(b, kind)
        check_operator(op, kind)
    if op in ("/", "%") and b.op == "literal" and not Decimal(b.value):
        raise CompileError("division by zero")
    if op in ("<<", ">>") and (
        b.op != "literal" or not isinstance(b.value, int) or not 0 <= b.value < 16
    ):
        raise CompileError("word shift must be a constant in 0..15")
    return Expr(op, "bit" if comparison else kind, (a, b))


INDEX_OPS = {
    "+": operator.add,
    "-": operator.sub,
    "*": operator.mul,
    "/": operator.floordiv,
    "%": operator.mod,
    "&": operator.and_,
    "|": operator.or_,
    "^": operator.xor,
    "<<": operator.lshift,
    ">>": operator.rshift,
}


def constant_index(expr):
    """Evaluate a constant subscript without wrapping an overflowing address."""
    if expr.op == "literal":
        value = expr.value
    elif len(expr.args) == 1:
        arg = constant_index(expr.args[0])
        value = 65535 ^ arg if expr.op == "~" else -arg
    else:
        left, right = map(constant_index, expr.args)
        if expr.op in ("/", "%") and not right:
            raise CompileError("division by zero in index")
        value = INDEX_OPS[expr.op](left, right)
    check_literal(value, "word")
    return value


class Parser:
    def __init__(self, source, cpu="C24", expansion=False):
        self.cpu = cpu
        self.expansion = expansion
        self.names = {}
        self.arrays = {}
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

    def resolve(self, name, *, dynamic=False, repeat=False):
        if name in self.arrays:
            base, length = self.arrays[name]
            stride = words(MODES[base.kind])
            if repeat and self.token == "[" and self.tokens[self.pos + 1][0] == "]":
                return base  # leave [] for the repeat operand parser
            self.take("[")
            index = self.expression()
            self.take("]")
            require(index, "word")
            if index.kind in ("literal", "number"):
                offset = constant_index(index)
                if offset >= length:
                    raise CompileError(f"{name}[{offset}] outside array of length {length}")
                return replace(
                    base, number=base.number + offset * stride, remaining=(length - offset) * stride
                )
            if not dynamic:
                raise CompileError("runtime subscripts require an expression or assignment")
            return replace(base, index=index)
        if name in self.names:
            return self.names[name]
        return device(name, self.cpu, self.expansion)

    def constant(self):
        n = self.literal() if self.token[:1].isdigit() else self.resolve(self.take())
        if not isinstance(n, int):
            raise CompileError("expected an unsigned constant")
        return n

    def literal(self, limit=65535):
        token = self.take()
        if not token[0].isdigit() or "." in token or len(token) > 16:
            raise CompileError("expected unsigned word literal")
        value = int(token, 16 if token.lower().startswith("0x") else 10)
        if value > limit:
            raise CompileError(f"literal exceeds {limit}")
        return value

    def number(self):
        if "." in self.token:
            value = self.take()
            if len(value) > 64 or not re.fullmatch(r"[0-9]+\.[0-9]+", value):
                raise CompileError("invalid decimal literal")
            return value
        return self.literal(0xFFFFFFFF)

    def expression(self, minimum=1):
        if self.accept("("):
            a = self.expression()
            self.take(")")
        elif self.token in ("!", "~", "-"):
            op = self.take()
            arg = self.expression(11)
            if op == "!":
                require(arg, "bit")
                a = Expr(op, "bit", (arg,))
            elif op == "-" and arg.op == "literal":
                v = arg.value
                if isinstance(v, str):
                    v = v[1:] if v.startswith("-") else "-" + v
                else:
                    v = -v
                a = Expr("literal", "literal", value=v)
            else:
                kind = numeric_kind((arg,), "number")
                if arg.kind == "bit":
                    raise CompileError("expected numeric operand")
                if kind != "number":
                    check_operator(op, kind)
                a = Expr(op, kind, (arg,))
        elif self.token and self.token[0].isdigit():
            a = Expr("literal", "literal", value=self.number())
        elif self.token in MODES:
            kind = self.take()
            self.take("(")
            arg = self.expression()
            self.take(")")
            source = cast_source(arg)
            require(arg, source)
            a = Expr(kind, kind, (arg,), source)
        elif self.token in MATH and self.tokens[self.pos + 1][0] == "(":
            name = self.take()
            self.take("(")
            args = [self.expression()]
            if name == "pow":
                self.take(",")
                args.append(self.expression())
            self.take(")")
            for arg in args:
                require(arg, "float")
            a = Expr(name, "float", tuple(args))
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
            v = self.resolve(self.take(), dynamic=True)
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

    def destination(self, **options):
        d = self.resolve(self.take(), **options)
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
        d = self.destination(dynamic=True)
        op = self.take()
        if op in ("++", "--"):
            if d.kind not in MODES or d.kind == "float":
                raise CompileError("increment and decrement need an integer register")
            self.take(";")
            if d.index:
                value = binary(
                    op[0], Expr("device", d.kind, value=d), Expr("literal", "literal", value=1)
                )
                return Statement(line, "=", d, value)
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

    def numeric_operand(self, repeat=False):
        if self.token[:1].isdigit() or self.token == "-":
            negative = self.accept("-")
            v = self.number()
            if negative:
                return -v if isinstance(v, int) else "-" + v
            return v
        return self.resolve(self.take(), repeat=repeat)

    def transfer(self, line, op):
        mask = count = 0
        if op == "CVDT":
            args = []
            for i in range(2):
                if i:
                    self.take(",")
                args.append(self.resolve(self.take(), repeat=True))
                if self.accept("["):
                    self.take("]")
                    mask |= 1 << i
            if mask:
                self.take(",")
                count = self.constant()
        else:
            args = [self.numeric_operand()]
            while self.accept(","):
                args.append(self.numeric_operand())
        mode = check_transfer(op, args, mask, count)
        self.take(")")
        self.take(";")
        return Statement(line, op, operands=tuple(args), mode=mode, repeat=count, mask=mask)

    def action(self):
        line = self.line
        name = self.take()
        self.take("(")
        if name in self.macros:
            argument = self.destination()
            if argument.bank != "D" or argument.kind != "word":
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
        elif op in CMP_BLOCKS:
            for _ in range(2):
                args.append(self.numeric_operand())
                self.take(",")
            args.append(self.destination())
            mode = check_comparison(op, args)
            self.take(")")
            self.take(";")
            return Statement(line, op, operands=tuple(args), mode=mode)
        elif op in ("NSET", "NRS", "CVDT"):
            return self.transfer(line, op)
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
            if not isinstance(v, int) and (v.bank != "D" or v.kind != "word"):
                raise CompileError("expected constant or D register preset")
            args.append(v)
        elif op in COILS:
            d = self.destination()
            if d.bank not in ("Q", "M"):
                raise CompileError("expected a Q or M coil")
        elif op in WORD:
            mask = 0
            for i in range(WORD[op]):
                if i:
                    self.take(",")
                if i == WORD[op] - 1:
                    d = self.destination(repeat=True)
                else:
                    args.append(self.numeric_operand(repeat=True))
                if self.accept("["):
                    self.take("]")
                    mask |= 1 << i
            repeat = self.constant() if mask and self.accept(",") else 0
            check_call(op, args, d, mask, repeat)
            self.take(")")
            self.take(";")
            return Statement(line, op, d, operands=tuple(args), repeat=repeat, mask=mask)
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
            or name in self.arrays
            or name in self.names
            or name in EDGES
            or name in MODES
            or name in WORD
            or name in COILS | TIMERS | COUNTERS
            or name
            in "macro UMACRO void bit word const if else scan when master skip_if NOP set reset toggle".split()
        ):
            raise CompileError(f"reserved or duplicate name {name!r}")

    def parse(self):
        while self.token in ("bit", "const") or self.token in MODES:
            kind, name = self.take(), self.take()
            self.check_name(name)
            if self.accept("["):
                if kind not in MODES:
                    raise CompileError("arrays require a numeric type")
                length = self.constant()
                self.take("]")
                self.take("=")
                base = device(self.take(), self.cpu, self.expansion)
                if base.bank != "D" or base.bit is not None or not length:
                    raise CompileError("array needs a positive length and a D register base")
                size = length * words(MODES[kind])
                span(base, size)
                self.arrays[name] = replace(base, numeric=kind, remaining=size), length
                self.take(";")
                continue
            self.take("=")
            if kind == "const":
                v = self.literal()
            else:
                v = self.resolve(self.take())
                if kind in MODES and isinstance(v, Device) and v.bank == "D" and v.kind == "word":
                    if words(MODES[kind]) > 1:
                        span(v, 2)
                    v = replace(v, numeric=kind)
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
