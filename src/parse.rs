//! Tokenization, scoped names and type-checked FC6A statements.

use crate::{catalog::*, check::*, model::*};
use anyhow::{Result, anyhow, bail, ensure};
use indexmap::IndexMap;
use regex::Regex;
use std::{
    collections::{HashMap, HashSet},
    mem,
    sync::LazyLock,
};

static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?s)"[^"\\\r\n]*"|"#,
        r"//[^\n]*|/\*.*?\*/|[ \t\r\n\x0b\x0c]+|",
        r"0[xX][a-fA-F0-9]+|[0-9]+\.[0-9]+|[0-9]+|",
        r"[A-Za-z_][A-Za-z_0-9]*(?:\.[0-9]+)?|",
        r"\+\+|--|&&|\|\||==|!=|<=|>=|<<|>>|[+*/%&|^\-]=|.",
    ))
    .unwrap()
});

fn ty(t: &str) -> Option<&'static str> {
    if t == "bit" {
        Some("bit")
    } else {
        MODES.iter().copied().find(|&k| k == t)
    }
}

fn digit(t: &str) -> bool {
    t.as_bytes().first().is_some_and(u8::is_ascii_digit)
}

fn action_name(n: &str) -> bool {
    matches!(n, "NOP" | "RAMPL" | "END" | "LRET")
        || arity(n) > 0
        || COILS.contains(&n)
        || TIMERS.contains(&n)
        || form(n).is_some()
        || !alias(n).is_empty()
}

pub struct Parsed {
    pub sections: IndexMap<String, Vec<Stmt>>,
    pub tags: IndexMap<String, String>,
    pub storage: Storage,
}

#[derive(Default)]
struct Devices {
    timers: HashSet<i64>,
    counters: HashSet<i64>,
    shifts: HashSet<i64>,
}

#[derive(Default)]
struct Parser<'a> {
    target: Target,
    tokens: Vec<(&'a str, usize)>,
    pos: usize,
    notes: HashMap<usize, Vec<String>>,
    pending: Vec<String>,
    names: HashMap<&'a str, Value>,
    arrays: HashMap<&'a str, (Device, i64)>,
    tags: IndexMap<String, String>,
    storage: Storage,
    functions: HashMap<&'a str, Function>,
    macros: HashMap<&'a str, usize>,
    devices: Devices,
    fifo: Option<i64>,
    loops: usize,
    switches: usize,
    expansions: usize,
    depth: usize,
    nesting: usize,
}

pub fn parse(src: &str, target: Target) -> Result<Parsed> {
    let mut p = Parser {
        target,
        ..Parser::default()
    };
    let mut line = 1;

    for m in TOKEN.find_iter(src) {
        let t = m.as_str();
        if t.starts_with("//") || t.starts_with("/*") {
            let text = if let Some(line) = t.strip_prefix("//") {
                line
            } else {
                &t[2..t.len() - 2]
            };
            let note = text
                .lines()
                .map(|s| s.trim().strip_prefix('*').unwrap_or(s).trim())
                .collect::<Vec<_>>()
                .join("\n");

            let mut i = p.tokens.len();
            if i > 0 && p.tokens[i - 1].1 == line && matches!(p.tokens[i - 1].0, ";" | "}") {
                i -= 1
            }
            if !note.trim().is_empty() {
                p.notes.entry(i).or_default().push(note.trim().to_owned())
            }
        } else if !t.trim().is_empty() {
            p.tokens.push((t, line))
        }
        line += t.matches('\n').count();
    }

    p.tokens.push(("", line));
    p.program().map_err(|e| anyhow!("line {}: {e}", p.line()))
}

impl<'a> Parser<'a> {
    fn at(&self, offset: usize) -> &'a str {
        self.tokens.get(self.pos + offset).map_or("", |x| x.0)
    }

    fn token(&self) -> &'a str {
        self.at(0)
    }

    fn line(&self) -> usize {
        self.tokens[self.pos].1
    }

    fn take(&mut self) -> Result<&'a str> {
        let t = self.token();
        ensure!(!t.is_empty(), "expected token, got end of file");
        if let Some(notes) = self.notes.get(&self.pos) {
            self.pending.extend_from_slice(notes)
        }
        self.pos += 1;
        Ok(t)
    }

    fn accept(&mut self, t: &str) -> bool {
        if self.token() != t {
            return false;
        }
        self.take().is_ok()
    }

    fn expect(&mut self, t: &str) -> Result<()> {
        if self.accept(t) {
            return Ok(());
        }
        if t == ";" && self.pos > 0 && self.tokens[self.pos - 1].1 < self.line() {
            self.pos -= 1;
            bail!("missing semicolon")
        }
        bail!(
            "expected {t}, got {}",
            if self.token().is_empty() {
                "end of file"
            } else {
                self.token()
            }
        )
    }

    fn name(&self, n: &str) -> Result<()> {
        ensure!(
            !n.is_empty()
                && !digit(n)
                && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                && !address(n)
                && !action_name(n)
                && contact(n).is_empty()
                && edge(n).is_empty()
                && !COUNTERS.contains(&n)
                && ty(n).is_none()
                && !self.macros.contains_key(n)
                && !self.functions.contains_key(n)
                && !self.arrays.contains_key(n)
                && !self.names.contains_key(n)
                && !matches!(
                    n,
                    "macro"
                        | "UMACRO"
                        | "void"
                        | "const"
                        | "if"
                        | "else"
                        | "switch"
                        | "case"
                        | "default"
                        | "break"
                        | "for"
                        | "continue"
                        | "return"
                        | "scan"
                        | "when"
                        | "master"
                        | "skip_if"
                        | "set"
                        | "reset"
                        | "toggle"
                ),
            "reserved or duplicate name '{n}'"
        );
        Ok(())
    }

    fn resolve(&mut self, dynamic: bool, repeat: bool) -> Result<Value> {
        let n = self.take()?;
        if let Some((mut d, len)) = self.arrays.get(n).cloned() {
            if repeat && self.token() == "[" && self.at(1) == "]" {
                return Ok(Value::Dev(d));
            }
            self.expect("[")?;
            let e = self.expr(1)?;
            self.expect("]")?;
            require(&e, "word")?;
            if matches!(e.kind, "literal" | "number") {
                let i = index(&e)?;
                ensure!(i < len, "{n}[{i}] outside array of length {len}");
                let stride = words(mode(d.kind()));
                d.n += i * stride;
                d.remaining = Some((len - i) * stride);
            } else {
                ensure!(
                    dynamic,
                    "runtime subscripts require an expression or assignment"
                );
                d.index = Some(Box::new(e))
            }
            return Ok(Value::Dev(d));
        }
        if let Some(v) = self.names.get(n) {
            return Ok(v.clone());
        }
        Ok(Value::Dev(Device::parse(n, self.target)?))
    }

    fn dest(&mut self, dynamic: bool, repeat: bool) -> Result<Device> {
        match self.resolve(dynamic, repeat)? {
            Value::Dev(d) if d.writable() => Ok(d),
            v => bail!("cannot write to {v}"),
        }
    }

    fn unsigned(&mut self, limit: i64) -> Result<i64> {
        let t = self.take()?;
        ensure!(
            digit(t) && !t.contains('.') && t.len() <= 16,
            "expected unsigned word literal"
        );
        let n = if t.starts_with("0x") || t.starts_with("0X") {
            i64::from_str_radix(&t[2..], 16)?
        } else {
            t.parse()?
        };
        ensure!(n <= limit, "literal exceeds {limit}");
        Ok(n)
    }

    fn operand(&mut self, max: i64) -> Result<Value> {
        if digit(self.token()) {
            Ok(Value::Int(self.unsigned(max)?))
        } else {
            self.resolve(false, false)
        }
    }

    fn constant(&mut self) -> Result<i64> {
        self.operand(65535)?
            .int()
            .ok_or_else(|| anyhow!("expected an unsigned constant"))
    }

    fn number(&mut self) -> Result<Value> {
        if self.token().contains('.') {
            let t = self.take()?;
            ensure!(t.len() <= 64 && digit(t), "invalid decimal literal");
            Ok(Value::Text(t.into()))
        } else {
            Ok(Value::Int(self.unsigned(4294967295)?))
        }
    }

    fn numeric(&mut self, repeat: bool) -> Result<Value> {
        if self.accept("-") {
            Self::negative(self.number()?)
        } else if digit(self.token()) {
            self.number()
        } else {
            self.resolve(false, repeat)
        }
    }

    fn negative(v: Value) -> Result<Value> {
        match v {
            Value::Int(x) => Ok(Value::Int(-x)),
            Value::Text(s) => Ok(Value::Text(if let Some(n) = s.strip_prefix('-') {
                n.into()
            } else {
                format!("-{s}")
            })),
            _ => bail!("expected literal"),
        }
    }

    fn expr(&mut self, min: u8) -> Result<Expr> {
        self.nesting += 1;
        ensure!(self.nesting <= 991, "program too deeply nested");
        let t = self.token();
        let mut e = match t {
            "(" => {
                self.take()?;
                let x = self.expr(1)?;
                self.expect(")")?;
                x
            }
            "!" | "~" | "-" => {
                self.take()?;
                let a = self.expr(11)?;
                if t == "!" {
                    require(&a, "bit")?;
                    Expr::new(t, "bit", vec![a])
                } else if t == "-" && a.op == "literal" {
                    Expr::from_value(Self::negative(a.value)?)
                } else {
                    ensure!(a.kind != "bit", "expected numeric operand");
                    let k = if mode(a.kind).is_empty() {
                        "number"
                    } else {
                        operator(t, a.kind)?;
                        a.kind
                    };
                    Expr::new(t, k, vec![a])
                }
            }
            _ if digit(t) => Expr::from_value(self.number()?),
            _ if self.functions.contains_key(t) => {
                self.take()?;
                self.expect("(")?;
                let e = self.call(t)?;
                ensure!(e.kind != "void", "{t} has no return value");
                e
            }
            _ if !mode(t).is_empty() => {
                self.take()?;
                self.expect("(")?;
                let a = self.expr(1)?;
                self.expect(")")?;
                let src = cast_source(&a);
                require(&a, src)?;
                Expr {
                    value: Value::Text(src.into()),
                    ..Expr::new(t, ty(t).unwrap(), vec![a])
                }
            }
            _ if !math(t).is_empty() && self.at(1) == "(" => {
                self.take()?;
                self.expect("(")?;
                let mut a = vec![self.expr(1)?];
                if t == "pow" {
                    self.expect(",")?;
                    a.push(self.expr(1)?)
                }
                self.expect(")")?;
                for x in &a {
                    require(x, "float")?
                }
                Expr::new(t, "float", a)
            }
            _ if !contact(t).is_empty() => {
                let op = contact(self.take()?);
                self.expect("(")?;
                let src = self.resolve(false, false)?;
                ensure!(
                    src.dev()
                        .is_some_and(|d| d.bank == op[..1] && d.bit.is_none()),
                    "{op} expects a {} device",
                    &op[..1]
                );
                self.expect(",")?;
                let v = self.operand(65535)?;
                ensure!(v.int().is_some(), "expected a constant preset");
                self.expect(")")?;
                Expr::new(op, "bit", vec![Expr::from_value(src), Expr::from_value(v)])
            }
            _ if !edge(t).is_empty() => {
                self.take()?;
                let a = self.condition(true)?;
                Expr::new(edge(t), "bit", vec![a])
            }
            _ => Expr::from_value(self.resolve(true, false)?),
        };

        let mut chain = 0;
        while precedence(self.token()) >= min {
            chain += 1;
            ensure!(chain <= 990, "program too deeply nested");
            let op = self.take()?;
            e = binary(op, e, self.expr(precedence(op) + 1)?)?;
        }
        self.nesting -= 1;
        Ok(e)
    }

    fn condition(&mut self, close_first: bool) -> Result<Expr> {
        self.expect("(")?;
        let v = self.expr(1)?;
        if close_first {
            self.expect(")")?;
        }
        require(&v, "bit")?;
        if !close_first {
            self.expect(")")?;
        }
        Ok(v)
    }

    fn call(&mut self, name: &str) -> Result<Expr> {
        let f = self.functions[name].clone();
        let mut args = vec![];
        for (i, p) in f.params.iter().enumerate() {
            if i > 0 {
                self.expect(",")?
            }
            let a = self.expr(1)?;
            require(&a, p.kind())?;
            args.push(a)
        }
        self.expect(")")?;

        self.depth = self.depth.max(f.depth + 1);
        ensure!(
            self.depth <= 4,
            "LCAL depth exceeds four levels including the scan"
        );
        let k = f.result.as_ref().map_or("void", Device::kind);
        Ok(Expr {
            function: Some(Box::new(f)),
            ..Expr::new("call", k, args)
        })
    }

    fn scoped<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let names = self.names.clone();
        let old = (self.storage.bits, self.storage.regs);
        let result = f(self);
        self.names = names;
        (self.storage.bits, self.storage.regs) = old;
        result
    }

    fn block(&mut self, ret: Option<&Device>) -> Result<Vec<Stmt>> {
        self.expect("{")?;
        self.scoped(|p| {
            ensure!(p.token() != "}", "empty block");
            let mut body = vec![];
            let mut returned = false;
            while p.token() != "}" {
                if p.token() == "return"
                    && let Some(d) = ret
                {
                    let outer = mem::take(&mut p.pending);
                    let mut s = Stmt::new(p.line(), "=");
                    p.take()?;
                    s.dest = d.clone();
                    s.expr = p.expr(1)?;
                    require(&s.expr, d.kind())?;
                    p.expect(";")?;
                    s.comment = p.pending.join("\n");
                    p.pending = outer;
                    body.push(s);
                    returned = true;
                    break;
                }
                body.push(p.statement()?)
            }
            ensure!(ret.is_none() || returned, "expected a final return value");
            p.expect("}")?;
            Ok(body)
        })
    }

    fn body(&mut self) -> Result<Vec<Stmt>> {
        if self.token() == "{" {
            self.block(None)
        } else {
            self.scoped(|p| Ok(vec![p.statement()?]))
        }
    }

    fn annotate(&mut self, body: &mut [Stmt]) {
        if !self.pending.is_empty()
            && let Some(s) = body.first_mut()
        {
            self.pending.push(mem::take(&mut s.comment));
            s.comment = self.pending.join("\n").trim().into();
            self.pending.clear()
        }
    }

    fn statement(&mut self) -> Result<Stmt> {
        self.nesting += 1;
        ensure!(self.nesting <= 128, "program too deeply nested");
        let outer = mem::take(&mut self.pending);
        let mut s = self.stmt()?;
        s.comment = self.pending.join("\n");
        self.pending = outer;
        self.nesting -= 1;
        Ok(s)
    }

    fn stmt(&mut self) -> Result<Stmt> {
        let t = self.token();
        let mut s = Stmt::new(self.line(), t);
        match t {
            _ if ty(t).is_some() || t == "const" => {
                self.take()?;
                let name = self.take()?;
                self.name(name)?;
                if t == "const" {
                    self.expect("=")?;
                    let v = self.constant()?;
                    self.names.insert(name, Value::Int(v));
                    self.expect(";")?
                } else {
                    s.op = "=".into();
                    s.dest = self.storage.alloc(ty(t).unwrap())?;
                    s.expr = if self.accept("=") {
                        self.expr(1)?
                    } else {
                        Expr::lit(0)
                    };
                    require(&s.expr, t)?;
                    self.expect(";")?;
                    self.names.insert(name, Value::Dev(s.dest.clone()));
                }
            }
            "{" => {
                s.op = "block".into();
                s.body = self.block(None)?
            }
            "for" => {
                self.take()?;
                self.for_loop(&mut s)?
            }
            "switch" => {
                self.take()?;
                self.switch(&mut s)?
            }
            "continue" | "break" => {
                self.take()?;
                ensure!(
                    self.loops > 0 || t == "break" && self.switches > 0,
                    "misplaced {t}"
                );
                self.expect(";")?
            }
            "return" => bail!("return must be last in a value-returning function"),
            "when" => {
                self.take()?;
                s.expr = self.condition(false)?;
                if self.token() == "{" {
                    s.body = self.block(None)?;
                    ensure!(
                        (2..=8).contains(&s.body.len())
                            && s.body
                                .iter()
                                .all(|b| b.op == "when" && COILS.contains(&b.body[0].op.as_str())),
                        "parallel outputs require 2..8 when clauses ending in coils"
                    );
                    s.op = "fork".into()
                } else {
                    s.body.push(self.action()?)
                }
            }
            "master" | "skip_if" => {
                self.take()?;
                s.expr = self.condition(true)?;
                s.body = self.block(None)?
            }
            "if" => {
                self.take()?;
                s.expr = self.condition(true)?;
                s.body = self.body()?;
                if self.token() == "else" {
                    let outer = mem::take(&mut self.pending);
                    self.take()?;
                    s.other = self.body()?;
                    self.annotate(&mut s.other);
                    self.pending = outer;
                }
            }
            "set" | "reset" | "toggle" => {
                self.take()?;
                self.expect("(")?;
                s.dest = self.dest(false, false)?;
                ensure!(s.dest.kind() == "bit", "{t} needs a bit");
                self.expect(")")?;
                self.expect(";")?
            }
            _ if COUNTERS.contains(&t) => self.counter(&mut s)?,
            _ if action_name(t)
                || self.functions.contains_key(t)
                || self.macros.contains_key(t) =>
            {
                return self.action();
            }
            _ => {
                s.dest = self.dest(true, false)?;
                let op = self.take()?;
                let k = s.dest.kind();
                s.op = "=".into();
                if matches!(op, "++" | "--") {
                    ensure!(
                        !mode(k).is_empty() && k != "float",
                        "increment and decrement need an integer register"
                    );
                    self.expect(";")?;
                    if s.dest.index.is_some() {
                        s.expr = binary(
                            &op[..1],
                            Expr::from_value(Value::Dev(s.dest.clone())),
                            Expr::lit(1),
                        )?
                    } else {
                        s.op = if op == "++" { "INC" } else { "DEC" }.into()
                    }
                } else {
                    ensure!(
                        matches!(
                            op,
                            "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^="
                        ),
                        "expected assignment"
                    );
                    let v = self.expr(1)?;
                    s.expr = if op == "=" {
                        v
                    } else {
                        binary(&op[..1], Expr::from_value(Value::Dev(s.dest.clone())), v)?
                    };
                    require(&s.expr, k)?;
                    self.expect(";")?
                }
            }
        }
        Ok(s)
    }

    fn bound(&mut self) -> Result<i64> {
        let x = self.expr(1)?;
        ensure!(
            matches!(x.kind, "literal" | "number"),
            "for bounds and steps must be compile-time constants"
        );
        require(&x, "word")?;
        index(&x)
    }

    fn for_loop(&mut self, s: &mut Stmt) -> Result<()> {
        self.expect("(")?;
        let kind = self.take()?;
        ensure!(
            matches!(kind, "int" | "word"),
            "for requires a word or int loop variable"
        );
        let name = self.take()?;
        self.name(name)?;
        self.expect("=")?;
        let start = self.bound()?;
        self.expect(";")?;
        self.expect(name)?;
        let relation = self.take()?;
        ensure!(
            matches!(relation, "<" | "<=" | ">" | ">=" | "!="),
            "invalid for comparison"
        );
        let end = self.bound()?;
        self.expect(";")?;

        let update = if matches!(self.token(), "++" | "--") {
            let op = self.take()?;
            self.expect(name)?;
            op
        } else {
            self.expect(name)?;
            self.take()?
        };
        ensure!(
            matches!(update, "++" | "--" | "+=" | "-="),
            "expected ++, --, += or -= in for"
        );
        let step = if update.ends_with('=') {
            self.bound()?
        } else {
            1
        } * if update.starts_with('+') { 1 } else { -1 };
        self.expect(")")?;
        ensure!(
            step != 0
                && !(relation.starts_with('<') && step < 0
                    || relation.starts_with('>') && step > 0),
            "for step must advance toward the bound"
        );
        ensure!(
            relation != "!=" || ((end - start) * step >= 0 && (end - start) % step == 0),
            "for step cannot reach the bound"
        );

        let stop = end
            + match relation {
                "<=" => 1,
                ">=" => -1,
                _ => 0,
            };
        let count =
            (((stop - start) * step.signum() + step.abs() - 1) / step.abs()).max(0) as usize;
        self.expansions += count.max(1);
        ensure!(
            self.expansions <= 65535,
            "for expansion exceeds 65535 iterations"
        );

        let first = self.pos;
        self.loops += 1;

        // Validate zero-trip bodies without claiming any of their devices or slots.
        let saved = (count == 0).then(|| {
            (
                mem::take(&mut self.devices),
                self.fifo,
                self.depth,
                self.storage.clone(),
            )
        });

        for i in 0..count.max(1) {
            let v = Value::Int(start + i as i64 * step);
            literal(&v, kind)?;
            self.pos = first;
            let body = self.scoped(|p| {
                p.names.insert(name, v);
                p.body()
            })?;
            if count != 0 {
                s.body.push(Stmt {
                    body,
                    ..Stmt::new(s.line, "iteration")
                })
            }
        }

        if let Some(old) = saved {
            (self.devices, self.fifo, self.depth, self.storage) = old
        }
        self.loops -= 1;
        Ok(())
    }

    fn switch(&mut self, s: &mut Stmt) -> Result<()> {
        self.expect("(")?;
        s.expr = self.expr(1)?;
        let k = cast_source(&s.expr);
        ensure!(k != "float", "switch needs an integer selector");
        require(&s.expr, k)?;
        s.mode = mode(k).into();
        self.expect(")")?;
        self.expect("{")?;
        self.switches += 1;
        let mut labels = HashSet::new();
        while !self.accept("}") {
            let mut c = Stmt::new(self.line(), "case");
            let outer = mem::take(&mut self.pending);
            let label = if self.accept("case") {
                let v = self.numeric(false)?;
                literal(&v, k)?;
                v
            } else {
                self.expect("default")?;
                Value::None
            };
            ensure!(
                labels.insert(label.clone()),
                "duplicate switch case or default"
            );
            c.args.push(label);
            self.expect(":")?;
            self.scoped(|p| {
                while !matches!(p.token(), "case" | "default" | "}") {
                    c.body.push(p.statement()?)
                }
                Ok(())
            })?;
            c.comment = self.pending.join("\n");
            self.pending = outer;
            s.body.push(c)
        }
        self.switches -= 1;
        ensure!(!s.body.is_empty(), "empty switch");
        Ok(())
    }

    fn counter(&mut self, s: &mut Stmt) -> Result<()> {
        let op = self.take()?;
        self.expect("(")?;
        let v = self.resolve(false, false)?;
        let shift = op.starts_with("SFR");
        let double = !shift && op.len() == 4;
        let Value::Dev(d) = v else {
            bail!(
                "expected {}",
                if shift {
                    "an R register"
                } else {
                    "a C counter"
                }
            )
        };
        ensure!(
            d.bank == if shift { "R" } else { "C" },
            "expected {}",
            if shift {
                "an R register"
            } else {
                "a C counter"
            }
        );
        if !shift {
            for n in d.n..=d.n + double as i64 {
                ensure!(
                    n <= 511 && self.devices.counters.insert(n),
                    "counter conflict or out of range at {d}"
                )
            }
        }
        self.expect(",")?;
        let preset = self
            .operand(if double { 4294967295 } else { 65535 })?
            .int()
            .ok_or_else(|| anyhow!("expected constant counter preset"))?;
        if shift {
            ensure!(
                (1..=256 - d.n).contains(&preset),
                "invalid shift register range"
            );
            for i in d.n..d.n + preset {
                ensure!(self.devices.shifts.insert(i), "overlapping shift registers")
            }
        }
        s.args.push(Value::Int(preset));
        s.dest = d;
        s.expr = Expr::new("inputs", "bit", vec![]);
        for _ in 0..if op.starts_with("CNT") { 2 } else { 3 } {
            self.expect(",")?;
            let a = self.expr(1)?;
            require(&a, "bit")?;
            s.expr.args.push(a)
        }
        self.expect(")")?;
        self.expect(";")
    }

    fn mark_repeat(&mut self, s: &mut Stmt, i: usize) -> Result<()> {
        if self.accept("[") {
            self.expect("]")?;
            s.mask |= 1 << i
        }
        Ok(())
    }

    fn action(&mut self) -> Result<Stmt> {
        let line = self.line();
        let name = self.take()?;
        self.expect("(")?;
        let upper = name.to_ascii_uppercase();
        let op = if alias(&upper).is_empty() {
            upper.as_str()
        } else {
            alias(&upper)
        };
        let mut s = Stmt::new(line, op);
        if let Some(&id) = self.macros.get(name) {
            let d = self.dest(false, false)?;
            ensure!(
                d.bank == "D" && d.kind() == "word",
                "macro argument must be a writable D register"
            );
            s.op = "UMACRO".into();
            s.args = vec![Value::Int(id as i64), Value::Dev(d)];
        } else if self.functions.contains_key(name) {
            s.op = "call".into();
            s.expr = self.call(name)?;
            self.expect(";")?;
            return Ok(s);
        } else {
            match op {
                "RAMPL" => bail!("{op} is unavailable on the FC6A-C24P1CE"),
                "END" | "LRET" => bail!("WindLDR generates {op} automatically"),
                "NOP" => {}
                _ if op.starts_with("CMP") && TYPED.contains(&op) => {
                    for _ in 0..2 {
                        s.args.push(self.numeric(false)?);
                        self.expect(",")?
                    }
                    let d = self.dest(false, false)?;
                    s.mode = compare(op, &s.args, &d)?;
                    s.args.push(Value::Dev(d));
                }
                "NSET" | "NRS" | "CVDT" => {
                    if op == "CVDT" {
                        for i in 0..2 {
                            if i != 0 {
                                self.expect(",")?
                            }
                            s.args.push(self.resolve(false, true)?);
                            self.mark_repeat(&mut s, i)?
                        }
                        if s.mask != 0 {
                            self.expect(",")?;
                            s.repeat = self.constant()?
                        }
                    } else {
                        s.args.push(self.numeric(false)?);
                        while self.accept(",") {
                            s.args.push(self.numeric(false)?)
                        }
                    }
                    s.mode = transfer(op, &s.args, s.mask, s.repeat)?;
                }
                _ if form(op).is_some() => {
                    let f = form(op).unwrap();
                    for (i, k) in f.sig.chars().enumerate() {
                        if i != 0 {
                            self.expect(",")?
                        }
                        s.args.push(if k == 'x' {
                            let t = self.take()?;
                            ensure!(
                                t.len() >= 2 && t.starts_with('"') && t.ends_with('"'),
                                "expected quoted text"
                            );
                            Value::Text(t[1..t.len() - 1].into())
                        } else {
                            self.operand(65535)?
                        })
                    }
                    advanced(op, &f, &s.args)?;
                    if op == "FIFOF" {
                        ensure!(self.fifo.is_none(), "only FIFO format 0 is supported");
                        self.fifo = s.args[0].int()
                    } else if matches!(op, "FIEX" | "FOEX") {
                        s.args[0].span(
                            self.fifo
                                .ok_or_else(|| anyhow!("declare FIFOF before FIEX or FOEX"))?,
                        )?
                    }
                }
                _ if TIMERS.contains(&op) => {
                    let v = self.resolve(false, false)?;
                    let Some(d) = v.dev().filter(|d| d.bank == "T") else {
                        bail!("expected timer address")
                    };
                    ensure!(self.devices.timers.insert(d.n), "duplicate timer {d}");
                    s.dest = d.clone();
                    self.expect(",")?;
                    let v = self.operand(65535)?;
                    ensure!(
                        v.int().is_some()
                            || v.dev().is_some_and(|d| d.bank == "D" && d.kind() == "word"),
                        "expected constant or D register preset"
                    );
                    s.args.push(v)
                }
                _ if COILS.contains(&op) => {
                    s.dest = self.dest(false, false)?;
                    ensure!(
                        matches!(s.dest.bank.as_str(), "Q" | "M"),
                        "expected a Q or M coil"
                    )
                }
                _ if arity(op) > 0 => {
                    for i in 0..arity(op) {
                        if i != 0 {
                            self.expect(",")?
                        }
                        if i + 1 == arity(op) {
                            s.dest = self.dest(false, true)?
                        } else {
                            s.args.push(self.numeric(true)?)
                        }
                        self.mark_repeat(&mut s, i)?
                    }
                    if s.mask != 0 && self.accept(",") {
                        s.repeat = self.constant()?
                    }
                    word_call(op, &s.args, &s.dest, s.mask, s.repeat)?;
                }
                _ => bail!("unsupported ladder action {op}"),
            }
        }
        self.expect(")")?;
        self.expect(";")?;
        Ok(s)
    }

    fn global(&mut self) -> Result<()> {
        let k = self.take()?;
        let name = self.take()?;
        self.name(name)?;
        if self.accept("[") {
            ensure!(!mode(k).is_empty(), "arrays require a numeric type");
            let length = self.constant()?;
            self.expect("]")?;
            self.expect("=")?;
            let mut d = Device::parse(self.take()?, self.target)?;
            ensure!(
                d.bank == "D" && d.bit.is_none() && length > 0,
                "array needs a positive length and a D register base"
            );
            let size = length * words(mode(k));
            d.span(size)?;
            d.numeric = ty(k);
            d.remaining = Some(size);
            self.tags.entry(d.to_string()).or_insert(name.into());
            self.arrays.insert(name, (d, length));
        } else {
            self.expect("=")?;
            let v = if k == "const" {
                Value::Int(self.unsigned(65535)?)
            } else {
                let Value::Dev(mut d) = self.resolve(false, false)? else {
                    bail!("{name} must alias a {k} device")
                };
                if !mode(k).is_empty() && d.bank == "D" && d.kind() == "word" {
                    if words(mode(k)) > 1 {
                        d.span(2)?
                    }
                    d.numeric = ty(k)
                }
                ensure!(d.kind() == k, "{name} must alias a {k} device");
                if d.bit.is_none() {
                    self.tags.entry(d.to_string()).or_insert(name.into());
                }
                Value::Dev(d)
            };
            self.names.insert(name, v);
        }
        self.expect(";")
    }

    fn program(&mut self) -> Result<Parsed> {
        while (ty(self.token()).is_some() || self.token() == "const") && self.at(2) != "(" {
            self.global()?
        }

        let mut macros = IndexMap::new();
        let mut subs = IndexMap::new();
        while self.accept("macro") {
            let name = self.take()?;
            self.name(name)?;
            let id = macros.len();
            ensure!(
                name.len() <= 20 && id < 256,
                "macro name too long or too many macros"
            );
            self.expect("(")?;
            self.expect("word")?;
            let arg = self.take()?;
            self.name(arg)?;
            self.expect(")")?;
            self.names.insert(arg, Value::Dev(Device::new("A", 1)));
            let mut body = self.block(None)?;
            self.annotate(&mut body);
            self.names.remove(arg);
            macros.insert(format!("macro {id} {name}"), body);
            self.macros.insert(name, id);
            self.storage.next()
        }

        while self.token() == "void" || ty(self.token()).is_some() {
            let kind = self.take()?;
            let name = self.take()?;
            self.name(name)?;
            let number = subs.len() + 1;
            ensure!(
                name.len() <= 20 && number <= 255,
                "function name too long or too many functions"
            );
            self.expect("(")?;

            self.depth = 1;
            let (f, body) = self.scoped(|p| {
                let mut params = vec![];
                if p.token() != ")" {
                    loop {
                        let t = p.take()?;
                        let n = p.take()?;
                        let k = ty(t).ok_or_else(|| anyhow!("expected a parameter type"))?;
                        p.name(n)?;
                        let slot = p.storage.alloc(k)?;
                        p.names.insert(n, Value::Dev(slot.clone()));
                        params.push(slot);
                        if !p.accept(",") {
                            break;
                        }
                    }
                }
                p.expect(")")?;
                let result = ty(kind).map(|k| p.storage.alloc(k)).transpose()?;
                let mut body = p.block(result.as_ref())?;
                p.annotate(&mut body);
                Ok((
                    Function {
                        name: name.into(),
                        number,
                        depth: p.depth,
                        params,
                        result,
                    },
                    body,
                ))
            })?;
            self.storage.next();
            self.functions.insert(name, f);
            subs.insert(format!("{number} {name}"), body);
        }

        self.depth = 1;
        let mut scan = vec![];
        while self.token() == "when" {
            let mut s = self.statement()?;
            self.annotate(std::slice::from_mut(&mut s));
            scan.push(s)
        }
        if self.accept("scan") {
            let mut b = self.block(None)?;
            self.annotate(&mut b);
            scan.extend(b)
        }
        ensure!(
            self.token().is_empty() && !scan.is_empty(),
            "expected when or scan"
        );
        if let Some(notes) = self.notes.get(&self.pos) {
            let s = scan.last_mut().unwrap();
            s.comment = format!("{}\n{}", s.comment, notes.join("\n")).trim().into()
        }

        let mut sections = IndexMap::new();
        sections.insert("0 Subroutine".into(), scan);
        sections.extend(subs);
        sections.extend(macros);
        Ok(Parsed {
            sections,
            tags: mem::take(&mut self.tags),
            storage: mem::take(&mut self.storage),
        })
    }
}
