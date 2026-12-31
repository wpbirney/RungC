"""Analysis of bit assignments and their enabling conditions."""

from dataclasses import replace

from .catalog import COILS
from .compiler import Expr
from .devices import Device


def contains_call(expr):
    if expr is None:
        return False
    if expr.op == "call":
        return True
    if isinstance(expr.value, Device) and contains_call(expr.value.index):
        return True
    return any(contains_call(arg) for arg in expr.args)


def bit_write(s):
    return s.op == "=" and s.dest.kind == "bit"


def can_retest(tests, statements):
    """A branch guard may be repeated only while its contacts stay unchanged."""
    contacts = set()
    compares = False
    for op, *args in tests:
        if op == "parallel":
            if any(len(path) != 1 for path in args):
                return False
            contacts.update(path[0][1] for path in args if not path[0][1].startswith("I"))
            continue
        if op.startswith("LC"):
            compares = True
            continue
        if op not in ("+", "-"):
            return False
        if not args[0].startswith("I"):
            contacts.add(args[0])
    if not contacts and not compares:
        return True
    for s in statements:
        if s.op not in COILS | {"=", "set", "reset", "toggle", "INC", "DEC", "const"}:
            return False
        if compares and s.dest and s.dest.kind != "bit":
            return False
        if str(s.dest) in contacts or contains_call(s.expr):
            return False
        if s.dest and contains_call(s.dest.index):
            return False
    return True


def simple(expr):
    """Only inline expressions that can safely be evaluated on either path."""
    if expr.op in ("literal", "device"):
        return not isinstance(expr.value, Device) or expr.value.index is None
    return expr.op in ("!", "&&", "||", "==", "!=", "<", ">", "<=", ">=") and all(
        simple(x) for x in expr.args
    )


def choose(condition, yes, no):
    # Preserve the polarity of the selector, including a single edge contact
    # for the common if (condition) output = 1; else output = 0; pattern.
    neg = Expr("!", "bit", (condition,))
    if yes.op == no.op == "literal" and yes.value != no.value:
        return condition if yes.value else neg
    if not all(map(simple, (condition, yes, no))):
        return None
    if yes == no:
        return yes
    if yes.op == "literal":
        return Expr("||", "bit", (condition, no)) if yes.value else Expr("&&", "bit", (neg, no))
    if no.op == "literal":
        return Expr("||", "bit", (neg, yes)) if no.value else Expr("&&", "bit", (condition, yes))
    return Expr("||", "bit", (Expr("&&", "bit", (condition, yes)), Expr("&&", "bit", (neg, no))))


def fold_choice(s, nested=False):
    """An if/else tree driving one coil is a single Boolean expression."""
    if s.op == "switch":
        return fold_switch(s)
    if s.op != "if" or len(s.body) != 1 or not (s.other or nested) or len(s.other) > 1:
        return s
    yes = fold_choice(s.body[0], nested=True)
    if not bit_write(yes):
        return s
    no = (
        fold_choice(s.other[0], nested=True)
        if s.other
        else replace(yes, expr=Expr("literal", "literal", value=0), comment="")
    )
    if not bit_write(no) or yes.dest != no.dest:
        return s
    value = choose(s.expr, yes.expr, no.expr)
    if value is None:
        return s
    notes = "\n".join(x for x in (s.comment, yes.comment, no.comment) if x)
    return replace(yes, line=s.line, expr=value, comment=notes)


def fold_switch(s):
    """Direct comparisons suffice for small, independent cases driving one bit."""
    if s.expr.op != "device" or s.expr.value.index or len(s.body) > 8:
        return s
    zero = Expr("literal", "literal", value=0)
    result = zero
    output = None
    notes = [s.comment]
    labels = [case.operands[0] for case in s.body if case.operands[0] is not None]
    for case in s.body:
        body = case.body
        if body and body[-1].op == "break":
            body = body[:-1]
        elif case is not s.body[-1]:
            return s
        if len(body) != 1 or not bit_write(body[0]) or not simple(body[0].expr):
            return s
        if output and body[0].dest != output.dest:
            return s
        output = body[0]
        notes.extend([case.comment, *(stmt.comment for stmt in case.body)])
        term = output.expr
        if term == zero:
            continue
        label = case.operands[0]
        for value in labels if label is None else [label]:
            match = Expr(
                "!=" if label is None else "==",
                "bit",
                (s.expr, Expr("literal", "literal", value=value)),
            )
            term = match if term.op == "literal" else Expr("&&", "bit", (match, term))
        result = term if result == zero else Expr("||", "bit", (result, term))
    return replace(output, line=s.line, expr=result, comment="\n".join(filter(None, notes)))


def destinations(body):
    """User coils driven by ordinary assignments anywhere in a branch."""
    result = set()
    for s in body:
        if bit_write(s):
            result.add(str(s.dest))
        result.update(destinations(s.body))
        result.update(destinations(s.other))
    return result


def reads_contact(body, addr):
    def reads(expr):
        return expr is not None and (
            (expr.op == "device" and str(expr.value) == addr) or any(map(reads, expr.args))
        )

    return any(reads(s.expr) or reads_contact(s.body + s.other, addr) for s in body)


def shared_coils(s):
    branches = [c.body for c in s.body] if s.op == "switch" else [s.body, s.other]
    seen = set()
    shared = set()
    for branch in branches:
        writes = destinations(branch)
        shared.update(seen & writes)
        seen.update(writes)
    return shared
