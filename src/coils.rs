//! Safe simplifications of bit assignments and shared branch conditions.

use crate::{catalog::*, check::comparison, ladder::Test, model::*};
use std::collections::BTreeSet;

pub fn calls(e: &Expr) -> bool {
    e.op == "call"
        || e.value
            .dev()
            .and_then(|d| d.index.as_deref())
            .is_some_and(calls)
        || e.args.iter().any(calls)
}

pub fn can_retest(tests: &[Test], stmt: &Stmt) -> bool {
    let mut contacts = vec![];
    let mut compares = false;
    for t in tests {
        match t {
            Test::Parallel(paths) => {
                for path in paths {
                    let [Test::Contact(a, _)] = &path[..] else {
                        return false;
                    };
                    contacts.push(a)
                }
            }
            Test::Compare(..) => compares = true,
            Test::Contact(a, _) => contacts.push(a),
            _ => return false,
        }
    }
    contacts.retain(|a| !a.starts_with('I'));
    if contacts.is_empty() && !compares {
        return true;
    }
    stmt.body.iter().chain(&stmt.other).all(|s| {
        let op = s.op.as_str();
        (COILS.contains(&op)
            || matches!(
                op,
                "=" | "set" | "reset" | "toggle" | "INC" | "DEC" | "const"
            ))
            && (!compares || s.dest.bank.is_empty() || s.dest.kind() == "bit")
            && !contacts.contains(&&s.dest.to_string())
            && !calls(&s.expr)
            && !s.dest.index.as_deref().is_some_and(calls)
    })
}

fn atom(e: &Expr) -> bool {
    matches!(e.op.as_str(), "literal" | "device") && e.value.dev().is_none_or(|d| d.index.is_none())
}

fn simple(e: &Expr) -> bool {
    atom(e)
        || (matches!(e.op.as_str(), "!" | "&&" | "||") || comparison(&e.op))
            && e.args.iter().all(simple)
}

pub fn single(s: &Stmt) -> bool {
    let op = s.op.as_str();
    let e = &s.expr;
    if s.bit_write() {
        return simple(e);
    }
    if op == "=" && s.dest.kind() == "word" {
        return s.dest.index.is_none()
            && !matches!(e.op.as_str(), "call" | "*" | "/" | "%" | "<<" | ">>")
            && mode(&e.op).is_empty()
            && math(&e.op).is_empty()
            && if e.args.is_empty() {
                atom(e)
            } else {
                e.args.iter().all(atom)
            };
    }
    arity(op) > 0
        || COILS.contains(&op)
        || TIMERS.contains(&op)
        || matches!(op, "set" | "reset" | "break" | "continue")
}

fn bit(op: &str, a: Expr, b: Expr) -> Expr {
    Expr::new(op, "bit", vec![a, b])
}

fn choose(c: Expr, y: Expr, n: Expr) -> Option<Expr> {
    let neg = Expr::new("!", "bit", vec![c.clone()]);
    if y.op == "literal" && n.op == "literal" && y.value != n.value {
        return Some(if y.value.zero() { neg } else { c });
    }
    if !simple(&c) || !simple(&y) || !simple(&n) {
        return None;
    }
    Some(if y == n {
        y
    } else if y.op == "literal" {
        if y.value.zero() {
            bit("&&", neg, n)
        } else {
            bit("||", c, n)
        }
    } else if n.op == "literal" {
        if n.value.zero() {
            bit("&&", c, y)
        } else {
            bit("||", neg, y)
        }
    } else {
        bit("||", bit("&&", c, y), bit("&&", neg, n))
    })
}

pub fn fold(s: &Stmt, nested: bool) -> Option<Stmt> {
    if s.op == "switch" {
        return switch(s);
    }
    if s.op != "if" || s.body.len() != 1 || s.other.is_empty() && !nested || s.other.len() > 1 {
        return None;
    }
    let assignment = |a: &Stmt| fold(a, true).or_else(|| a.bit_write().then(|| a.clone()));
    let mut y = assignment(&s.body[0])?;
    let (n, note) = if let Some(alt) = s.other.first() {
        let n = assignment(alt)?;
        if n.dest != y.dest {
            return None;
        }
        (n.expr, n.comment)
    } else {
        (Expr::lit(0), String::new())
    };
    y.expr = choose(s.expr.clone(), y.expr, n)?;
    y.line = s.line.clone();
    y.comment = [s.comment.clone(), y.comment, note]
        .into_iter()
        .filter(|n| !n.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    Some(y)
}

fn switch(s: &Stmt) -> Option<Stmt> {
    if s.expr.op != "device" || !atom(&s.expr) || s.body.len() > 8 {
        return None;
    }
    let mut result = Expr::lit(0);
    let mut output: Option<&Stmt> = None;
    let mut notes = vec![&s.comment];
    let labels: Vec<_> = s.body.iter().filter_map(|c| c.args[0].int()).collect();
    for (i, c) in s.body.iter().enumerate() {
        let body = if c.body.last().is_some_and(|b| b.op == "break") {
            &c.body[..c.body.len() - 1]
        } else if i + 1 == s.body.len() {
            &c.body[..]
        } else {
            return None;
        };
        let [a] = body else { return None };
        if !a.bit_write() || !simple(&a.expr) || output.is_some_and(|o| o.dest != a.dest) {
            return None;
        }
        output = Some(a);
        notes.push(&c.comment);
        notes.extend(c.body.iter().map(|s| &s.comment));
        let mut term = a.expr.clone();
        if term == Expr::lit(0) {
            continue;
        }
        let label = c.args[0].int();
        for &v in label.as_ref().map_or(&labels[..], std::slice::from_ref) {
            let cmp = bit(
                if label.is_none() { "!=" } else { "==" },
                s.expr.clone(),
                Expr::lit(v),
            );
            term = if term.op == "literal" {
                cmp
            } else {
                bit("&&", cmp, term)
            }
        }
        result = if result == Expr::lit(0) {
            term
        } else {
            bit("||", result, term)
        }
    }
    let mut a = output?.clone();
    a.expr = result;
    a.line = s.line.clone();
    a.comment = notes
        .into_iter()
        .filter(|n| !n.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    Some(a)
}

pub fn destinations(body: &[Stmt], out: &mut BTreeSet<String>) {
    for s in body {
        if s.bit_write() {
            out.insert(s.dest.to_string());
        }
        destinations(&s.body, out);
        destinations(&s.other, out)
    }
}

pub fn shared(s: &Stmt) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut shared = BTreeSet::new();
    let mut branch = |body: &[Stmt]| {
        let mut writes = BTreeSet::new();
        destinations(body, &mut writes);
        for addr in writes {
            if !seen.insert(addr.clone()) {
                shared.insert(addr);
            }
        }
    };
    if s.op == "switch" {
        for c in &s.body {
            branch(&c.body)
        }
    } else if s.op == "if" && !s.other.is_empty() {
        branch(&s.body);
        branch(&s.other)
    }
    shared
}

// An LCAL can observe or change a global through any depth of nested calls.
// Native instruction operands and explicit latch operations also bypass
// the expression reader that forwards a pending coil value.
pub fn needs_immediate_write(s: &Stmt, addr: &str) -> bool {
    fn visit(s: &Stmt, addr: &str, pending: &mut bool) -> bool {
        if *pending
            && (calls(&s.expr)
                || s.dest.index.as_deref().is_some_and(calls)
                || matches!(s.op.as_str(), "LCAL" | "UMACRO")
                || s.args
                    .iter()
                    .any(|v| v.dev().is_some_and(|d| d.to_string() == addr)))
        {
            return true;
        }
        if !s.dest.bank.is_empty() && s.dest.to_string() == addr {
            if !s.bit_write() {
                return true;
            }
            *pending = true;
        }
        s.body
            .iter()
            .chain(&s.other)
            .any(|child| visit(child, addr, pending))
    }
    // A call before the first assignment only sees the incoming coil, but
    // can still be the sole writer on a path with no unconditional OUT.
    let mut pending = !always_driven(s, addr);
    visit(s, addr, &mut pending)
}

pub fn always_driven(s: &Stmt, addr: &str) -> bool {
    s.op == "if"
        && [&s.body, &s.other].into_iter().all(|arm| {
            arm.iter()
                .any(|s| s.bit_write() && s.dest.to_string() == addr)
        })
}

pub fn reads(body: &[Stmt], addr: &str) -> bool {
    fn expr(e: &Expr, addr: &str) -> bool {
        e.op == "device" && e.value.to_string() == addr || e.args.iter().any(|a| expr(a, addr))
    }
    body.iter()
        .any(|s| expr(&s.expr, addr) || reads(&s.body, addr) || reads(&s.other, addr))
}
