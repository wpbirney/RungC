//! FC6A declarations, statement grammar, scoped names and type checks.

use crate::{
    catalog::*,
    check::*,
    memory::Memory,
    model::*,
    rungc::{Expressions, Source, digit, ty},
};
use anyhow::{Result, anyhow, bail, ensure};
use indexmap::IndexMap;
use std::{
    collections::{HashMap, HashSet},
    mem,
};

fn action_name(n: &str) -> bool {
    matches!(n, "NOP" | "RAMPL" | "END" | "LRET")
        || arity(n) > 0
        || COILS.contains(&n)
        || TIMERS.contains(&n)
        || form(n).is_some()
        || !alias(n).is_empty()
}

pub struct Parsed {
    pub scan: Vec<Stmt>,
    pub init: Vec<Stmt>,
    pub functions: IndexMap<String, Vec<Stmt>>,
    pub macros: IndexMap<String, Vec<Stmt>>,
    pub memory: Memory,
    pub events: crate::stdlib::Events,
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
    input: Source<'a>,
    names: HashMap<&'a str, Value>,
    arrays: HashMap<&'a str, (Device, i64)>,
    memory: Memory,
    storage: Storage,
    functions: HashMap<&'a str, Function>,
    macros: HashMap<&'a str, usize>,
    devices: Devices,
    fifo: Option<i64>,
    events: crate::stdlib::Events,
    loops: usize,
    switches: usize,
    expansions: usize,
    depth: usize,
}

pub fn parse(input: Source<'_>, target: Target) -> Result<Parsed> {
    let mut p = Parser {
        target,
        input,
        ..Parser::default()
    };
    p.program().map_err(|e| {
        if e.to_string().starts_with("line ") {
            e
        } else {
            anyhow!("line {}: {e}", p.input.line())
        }
    })
}

impl<'a> Expressions<'a> for Parser<'a> {
    type Expr = Expr;

    fn input(&mut self) -> &mut Source<'a> {
        &mut self.input
    }

    fn unary(t: &str, a: Expr) -> Result<Expr> {
        Ok(if t == "!" {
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
        })
    }

    fn binary(op: &str, left: Expr, right: Expr) -> Result<Expr> {
        binary(op, left, right)
    }

    fn atom(&mut self) -> Result<Expr> {
        let t = self.input.token();
        Ok(match t {
            _ if digit(t) => Expr::from_value(self.number()?),
            _ if self.functions.contains_key(t) => {
                self.input.take()?;
                self.input.expect("(")?;
                let e = self.call(t)?;
                ensure!(e.kind != "void", "{t} has no return value");
                e
            }
            _ if !mode(t).is_empty() => {
                self.input.take()?;
                self.input.expect("(")?;
                let a = self.expr(1)?;
                self.input.expect(")")?;
                let src = cast_source(&a);
                require(&a, src)?;
                cast(a, src, ty(t).unwrap())
            }
            _ if !math(t).is_empty() && self.input.at(1) == "(" => {
                self.input.take()?;
                self.input.expect("(")?;
                let mut a = vec![promote(self.expr(1)?, "float")?];
                if t == "pow" {
                    self.input.expect(",")?;
                    a.push(promote(self.expr(1)?, "float")?)
                }
                self.input.expect(")")?;
                Expr::new(t, "float", a)
            }
            _ if !contact(t).is_empty() => {
                let op = contact(self.input.take()?);
                self.input.expect("(")?;
                let src = self.resolve(false, false)?;
                ensure!(
                    src.dev()
                        .is_some_and(|d| d.bank == op[..1] && d.bit.is_none()),
                    "{op} expects a {} device",
                    &op[..1]
                );
                self.input.expect(",")?;
                let v = self.operand(65535)?;
                ensure!(v.int().is_some(), "expected a constant preset");
                self.input.expect(")")?;
                Expr::new(op, "bit", vec![Expr::from_value(src), Expr::from_value(v)])
            }
            _ if !edge(t).is_empty() => {
                self.input.take()?;
                let a = self.condition(true)?;
                Expr::new(edge(t), "bit", vec![a])
            }
            _ => Expr::from_value(self.resolve(true, false)?),
        })
    }
}

impl<'a> Parser<'a> {
    fn name(&mut self, n: &str) -> Result<()> {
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
        self.input.declare();
        Ok(())
    }

    fn resolve(&mut self, dynamic: bool, repeat: bool) -> Result<Value> {
        let n = self.input.take()?;
        if let Some((def, array)) = self.arrays.get_key_value(n) {
            self.input.reference(self.input.pos - 1, def);
            let (mut d, len) = array.clone();
            if repeat && self.input.token() == "[" && self.input.at(1) == "]" {
                return Ok(Value::Dev(d));
            }
            self.input.expect("[")?;
            let e = self.expr(1)?;
            self.input.expect("]")?;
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
                // Validate even discarded loop bodies. Keep the source form
                // until the subscript snapshot is selected in lowering.
                crate::fold::expression(&mut e.clone(), "word")?;
                d.index = Some(Box::new(e))
            }
            return Ok(Value::Dev(d));
        }
        if let Some((def, v)) = self.names.get_key_value(n) {
            self.input.reference(self.input.pos - 1, def);
            return Ok(v.clone());
        }
        let d = Device::parse(n, self.target)?;
        self.memory.reserve(&d, 1);
        Ok(Value::Dev(d))
    }

    fn dest(&mut self, dynamic: bool, repeat: bool) -> Result<Device> {
        match self.resolve(dynamic, repeat)? {
            Value::Dev(d) if d.writable() => Ok(d),
            v => bail!("cannot write to {v}"),
        }
    }

    fn unsigned(&mut self, limit: i64) -> Result<i64> {
        let t = self.input.take()?;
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
        if digit(self.input.token()) {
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
        if self.input.token().contains('.') {
            let t = self.input.take()?;
            ensure!(t.len() <= 64 && digit(t), "invalid decimal literal");
            Ok(Value::Text(t.into()))
        } else {
            Ok(Value::Int(self.unsigned(4294967295)?))
        }
    }

    fn numeric(&mut self, repeat: bool) -> Result<Value> {
        if self.input.accept("-") {
            Self::negative(self.number()?)
        } else if digit(self.input.token()) {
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

    fn condition(&mut self, close_first: bool) -> Result<Expr> {
        self.input.expect("(")?;
        let v = self.expr(1)?;
        if close_first {
            self.input.expect(")")?;
        }
        require(&v, "bit")?;
        if !close_first {
            self.input.expect(")")?;
        }
        Ok(v)
    }

    fn call(&mut self, name: &str) -> Result<Expr> {
        let (def, function) = self.functions.get_key_value(name).unwrap();
        self.input.reference(self.input.pos - 2, def);
        let f = function.clone();
        let mut args = vec![];
        for (i, p) in f.params.iter().enumerate() {
            if i > 0 {
                self.input.expect(",")?
            }
            args.push(promote(self.expr(1)?, p.kind())?)
        }
        self.input.expect(")")?;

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
        let start = self.input.pos;
        let names = self.names.clone();
        let old = (self.storage.bits, self.storage.regs);
        let result = f(self);
        if result.is_ok() {
            self.input.end_scope(start);
        }
        self.names = names;
        (self.storage.bits, self.storage.regs) = old;
        result
    }

    fn block(&mut self, ret: Option<&Device>) -> Result<Vec<Stmt>> {
        self.input.expect("{")?;
        self.scoped(|p| {
            ensure!(p.input.token() != "}", "empty block");
            let mut body = vec![];
            let mut returned = false;
            while p.input.token() != "}" {
                if p.input.token() == "return"
                    && let Some(d) = ret
                {
                    let outer = mem::take(&mut p.input.pending);
                    let mut s = Stmt::new(p.input.line(), "=");
                    p.input.take()?;
                    s.dest = d.clone();
                    s.expr = promote(p.expr(1)?, d.kind())?;
                    p.input.expect(";")?;
                    s.comment = p.input.pending.join("\n");
                    p.input.pending = outer;
                    body.push(s);
                    returned = true;
                    break;
                }
                body.push(p.statement()?)
            }
            ensure!(ret.is_none() || returned, "expected a final return value");
            p.input.expect("}")?;
            Ok(body)
        })
    }

    fn body(&mut self) -> Result<Vec<Stmt>> {
        if self.input.token() == "{" {
            self.block(None)
        } else {
            self.scoped(|p| Ok(vec![p.statement()?]))
        }
    }

    fn annotate(&mut self, body: &mut [Stmt]) {
        if !self.input.pending.is_empty()
            && let Some(s) = body.first_mut()
        {
            self.input.pending.push(mem::take(&mut s.comment));
            s.comment = self.input.pending.join("\n").trim().into();
            self.input.pending.clear()
        }
    }

    fn statement(&mut self) -> Result<Stmt> {
        self.input.nesting += 1;
        ensure!(self.input.nesting <= 128, "program too deeply nested");
        let outer = mem::take(&mut self.input.pending);
        let mut s = self.stmt()?;
        s.comment = self.input.pending.join("\n");
        self.input.pending = outer;
        self.input.nesting -= 1;
        Ok(s)
    }

    fn stmt(&mut self) -> Result<Stmt> {
        let t = self.input.token();
        let mut s = Stmt::new(self.input.line(), t);
        match t {
            _ if ty(t).is_some() || t == "const" => {
                self.input.take()?;
                let name = self.input.take()?;
                self.name(name)?;
                if t == "const" {
                    self.input.expect("=")?;
                    let v = self.const_word()?;
                    self.names.insert(name, Value::Int(v));
                    self.input.expect(";")?
                } else {
                    s.op = "=".into();
                    s.dest = self.storage.alloc(ty(t).unwrap())?;
                    s.expr = if self.input.accept("=") {
                        self.expr(1)?
                    } else {
                        Expr::lit(0)
                    };
                    s.expr = promote(s.expr, s.dest.kind())?;
                    self.input.expect(";")?;
                    self.names.insert(name, Value::Dev(s.dest.clone()));
                }
            }
            "{" => {
                s.op = "block".into();
                s.body = self.block(None)?
            }
            "for" => {
                self.input.take()?;
                self.for_loop(&mut s)?
            }
            "switch" => {
                self.input.take()?;
                self.switch(&mut s)?
            }
            "continue" | "break" => {
                self.input.take()?;
                ensure!(
                    self.loops > 0 || t == "break" && self.switches > 0,
                    "misplaced {t}"
                );
                self.input.expect(";")?
            }
            "return" => bail!("return must be last in a value-returning function"),
            "init" if self.input.at(1) == "{" => {
                bail!("init must be a top-level block before when and scan")
            }
            "when" => {
                self.input.take()?;
                s.expr = self.condition(false)?;
                if self.input.token() == "{" {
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
                self.input.take()?;
                s.expr = self.condition(true)?;
                s.body = self.block(None)?
            }
            "if" => {
                self.input.take()?;
                s.expr = self.condition(true)?;
                s.body = self.body()?;
                if self.input.token() == "else" {
                    let outer = mem::take(&mut self.input.pending);
                    self.input.take()?;
                    s.other = self.body()?;
                    self.annotate(&mut s.other);
                    self.input.pending = outer;
                }
            }
            "set" | "reset" | "toggle" => {
                self.input.take()?;
                self.input.expect("(")?;
                s.dest = self.dest(false, false)?;
                ensure!(s.dest.kind() == "bit", "{t} needs a bit");
                self.input.expect(")")?;
                self.input.expect(";")?
            }
            _ if COUNTERS.contains(&t) => self.counter(&mut s)?,
            _ if (t == "log" && self.input.at(1) == "(")
                || action_name(t)
                || self.functions.contains_key(t)
                || self.macros.contains_key(t) =>
            {
                return self.action();
            }
            _ => {
                s.dest = self.dest(true, false)?;
                let op = self.input.take()?;
                let k = s.dest.kind();
                s.op = "=".into();
                if matches!(op, "++" | "--") {
                    ensure!(
                        !mode(k).is_empty() && k != "float",
                        "increment and decrement need an integer register"
                    );
                    self.input.expect(";")?;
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
                    s.expr = promote(s.expr, k)?;
                    self.input.expect(";")?
                }
            }
        }
        Ok(s)
    }

    fn bound(&mut self) -> Result<i64> {
        self.checked_word("for bounds and steps must be compile-time constants")
    }

    fn const_word(&mut self) -> Result<i64> {
        self.checked_word("expected an unsigned constant expression")
    }

    fn checked_word(&mut self, message: &str) -> Result<i64> {
        let x = self.expr(1)?;
        ensure!(matches!(x.kind, "literal" | "number"), "{message}");
        require(&x, "word")?;
        index(&x)
    }

    fn for_loop(&mut self, s: &mut Stmt) -> Result<()> {
        let scope = self.input.pos;
        self.input.expect("(")?;
        let kind = self.input.take()?;
        ensure!(
            matches!(kind, "int" | "word"),
            "for requires a word or int loop variable"
        );
        let name = self.input.take()?;
        self.name(name)?;
        self.input.expect("=")?;
        let start = self.bound()?;
        self.input.expect(";")?;
        self.input.expect(name)?;
        self.input.reference(self.input.pos - 1, name);
        let relation = self.input.take()?;
        ensure!(
            matches!(relation, "<" | "<=" | ">" | ">=" | "!="),
            "invalid for comparison"
        );
        let end = self.bound()?;
        self.input.expect(";")?;

        let update = if matches!(self.input.token(), "++" | "--") {
            let op = self.input.take()?;
            self.input.expect(name)?;
            self.input.reference(self.input.pos - 1, name);
            op
        } else {
            self.input.expect(name)?;
            self.input.reference(self.input.pos - 1, name);
            self.input.take()?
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
        self.input.expect(")")?;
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

        let first = self.input.pos;
        self.loops += 1;

        // Validate zero-trip bodies without claiming any of their devices or slots.
        let saved = (count == 0).then(|| {
            (
                mem::take(&mut self.devices),
                self.fifo,
                self.depth,
                self.storage.clone(),
                // Existing symbolic slots must still resolve during validation.
                self.memory.clone(),
                mem::take(&mut self.events),
            )
        });

        for i in 0..count.max(1) {
            let v = Value::Int(start + i as i64 * step);
            literal(&v, kind)?;
            self.input.pos = first;
            let mut body = self.scoped(|p| {
                p.names.insert(name, v);
                p.body()
            })?;
            if count == 0 {
                crate::fold::block(&mut body, false)?;
            } else {
                s.body.push(Stmt {
                    body,
                    ..Stmt::new(s.line, "iteration")
                })
            }
        }

        if let Some(old) = saved {
            (
                self.devices,
                self.fifo,
                self.depth,
                self.storage,
                self.memory,
                self.events,
            ) = old
        }
        self.loops -= 1;
        self.input.end_scope(scope);
        Ok(())
    }

    fn switch(&mut self, s: &mut Stmt) -> Result<()> {
        self.input.expect("(")?;
        s.expr = self.expr(1)?;
        let k = cast_source(&s.expr);
        ensure!(k != "float", "switch needs an integer selector");
        require(&s.expr, k)?;
        s.mode = mode(k).into();
        self.input.expect(")")?;
        self.input.expect("{")?;
        self.switches += 1;
        let mut labels = HashSet::new();
        while !self.input.accept("}") {
            let mut c = Stmt::new(self.input.line(), "case");
            let outer = mem::take(&mut self.input.pending);
            let label = if self.input.accept("case") {
                let v = self.numeric(false)?;
                literal(&v, k)?;
                v
            } else {
                self.input.expect("default")?;
                Value::None
            };
            ensure!(
                labels.insert(label.clone()),
                "duplicate switch case or default"
            );
            c.args.push(label);
            self.input.expect(":")?;
            self.scoped(|p| {
                while !matches!(p.input.token(), "case" | "default" | "}") {
                    c.body.push(p.statement()?)
                }
                Ok(())
            })?;
            c.comment = self.input.pending.join("\n");
            self.input.pending = outer;
            s.body.push(c)
        }
        self.switches -= 1;
        ensure!(!s.body.is_empty(), "empty switch");
        Ok(())
    }

    fn counter(&mut self, s: &mut Stmt) -> Result<()> {
        let op = self.input.take()?;
        self.input.expect("(")?;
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
        self.input.expect(",")?;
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
            self.input.expect(",")?;
            let a = self.expr(1)?;
            require(&a, "bit")?;
            s.expr.args.push(a)
        }
        self.input.expect(")")?;
        self.input.expect(";")
    }

    fn mark_repeat(&mut self, s: &mut Stmt, i: usize) -> Result<()> {
        if self.input.accept("[") {
            self.input.expect("]")?;
            s.mask |= 1 << i
        }
        Ok(())
    }

    fn action(&mut self) -> Result<Stmt> {
        if let Some(index) = &mut self.input.symbols {
            index.actions.insert(self.input.pos);
        }
        let line = self.input.line();
        let name = self.input.take()?;
        self.input.expect("(")?;
        let upper = name.to_ascii_uppercase();
        let op = if alias(&upper).is_empty() {
            upper.as_str()
        } else {
            alias(&upper)
        };
        let mut s = Stmt::new(line, op);
        if let Some((def, &id)) = self.macros.get_key_value(name) {
            self.input.reference(self.input.pos - 2, def);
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
            self.input.expect(";")?;
            return Ok(s);
        } else if name == "log" {
            let code = if self.input.token().starts_with('"') {
                None
            } else {
                let code = self.constant()?;
                self.input.expect(",")?;
                Some(code as u16)
            };
            let literal = self.input.take()?;
            let message = literal
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .ok_or_else(|| anyhow!("log expects a quoted message"))?;
            let id = self.events.register(code, message, line)?;
            if message.bytes().all(|b| (32..=126).contains(&b)) {
                self.input.pending.push(format!("Log {id} - {message}"));
            }
            s.op = "log".into();
            s.args.push(Value::Int(id.into()));
        } else {
            match op {
                "RAMPL" => bail!("{op} is unavailable on the FC6A-C24P1CE"),
                "END" | "LRET" => bail!("WindLDR generates {op} automatically"),
                "NOP" => {}
                _ if op.starts_with("CMP") && TYPED.contains(&op) => {
                    for _ in 0..2 {
                        s.args.push(self.numeric(false)?);
                        self.input.expect(",")?
                    }
                    let d = self.dest(false, false)?;
                    s.mode = compare(&mut self.memory, op, &s.args, &d)?;
                    s.args.push(Value::Dev(d));
                }
                "NSET" | "NRS" | "CVDT" => {
                    if op == "CVDT" {
                        for i in 0..2 {
                            if i != 0 {
                                self.input.expect(",")?
                            }
                            s.args.push(self.resolve(false, true)?);
                            self.mark_repeat(&mut s, i)?
                        }
                        if s.mask != 0 {
                            self.input.expect(",")?;
                            s.repeat = self.constant()?
                        }
                    } else {
                        s.args.push(self.numeric(false)?);
                        while self.input.accept(",") {
                            s.args.push(self.numeric(false)?)
                        }
                    }
                    s.mode = transfer(&mut self.memory, op, &s.args, s.mask, s.repeat)?;
                }
                _ if form(op).is_some() => {
                    let f = form(op).unwrap();
                    for (i, k) in f.sig.chars().enumerate() {
                        if i != 0 {
                            self.input.expect(",")?
                        }
                        s.args.push(if k == 'x' {
                            let t = self.input.take()?;
                            ensure!(
                                t.len() >= 2 && t.starts_with('"') && t.ends_with('"'),
                                "expected quoted text"
                            );
                            Value::Text(t[1..t.len() - 1].into())
                        } else {
                            self.operand(65535)?
                        })
                    }
                    advanced(&mut self.memory, op, &f, &s.args)?;
                    if op == "FIFOF" {
                        ensure!(self.fifo.is_none(), "only FIFO format 0 is supported");
                        self.fifo = s.args[0].int()
                    } else if matches!(op, "FIEX" | "FOEX") {
                        s.args[0].span(
                            self.fifo
                                .ok_or_else(|| anyhow!("declare FIFOF before FIEX or FOEX"))?,
                            &mut self.memory,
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
                    self.input.expect(",")?;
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
                            self.input.expect(",")?
                        }
                        if i + 1 == arity(op) {
                            s.dest = self.dest(false, true)?
                        } else {
                            s.args.push(self.numeric(true)?)
                        }
                        self.mark_repeat(&mut s, i)?
                    }
                    if s.mask != 0 && self.input.accept(",") {
                        s.repeat = self.constant()?
                    }
                    word_call(&mut self.memory, op, &s.args, &s.dest, s.mask, s.repeat)?;
                }
                _ => bail!("unsupported ladder action {op}"),
            }
        }
        self.input.expect(")")?;
        self.input.expect(";")?;
        Ok(s)
    }

    fn global(&mut self) -> Result<()> {
        let line = self.input.line();
        let k = self.input.take()?;
        let name = self.input.take()?;
        self.name(name)?;
        if k == "const" {
            self.input.expect("=")?;
            let value = self.const_word()?;
            self.names.insert(name, Value::Int(value));
            return self.input.expect(";");
        }

        let kind = ty(k).unwrap();
        let length = if self.input.accept("[") {
            ensure!(!mode(k).is_empty(), "arrays require a numeric type");
            let n = self.constant()?;
            self.input.expect("]")?;
            Some(n)
        } else {
            None
        };
        let width = words(mode(k)) * length.unwrap_or(1);
        let mut d = if self.input.token() == ";" {
            self.memory.automatic(kind)
        } else {
            self.input.expect("=")?;
            if length.is_some() {
                Device::parse(self.input.take()?, self.target)?
            } else {
                let Value::Dev(device) = self.resolve(false, false)? else {
                    bail!("{name} must alias a {k} device")
                };
                device
            }
        };
        if let Some(n) = length {
            ensure!(
                d.bank == "D" && d.bit.is_none() && n > 0,
                "array needs a positive length and a D register base"
            );
            d.remaining = Some(width);
            d.numeric = Some(kind);
        } else {
            if !mode(k).is_empty() && d.bank == "D" && d.kind() == "word" {
                d.numeric = Some(kind);
            }
            ensure!(d.kind() == k, "{name} must alias a {k} device");
        }
        self.memory.declare(name, line, &d, length, width);
        if width > 1 || length.is_some() {
            d.span(width, &mut self.memory)?;
        }
        if let Some(n) = length {
            self.arrays.insert(name, (d, n));
        } else {
            self.names.insert(name, Value::Dev(d));
        }
        self.input.expect(";")
    }

    fn program(&mut self) -> Result<Parsed> {
        while (ty(self.input.token()).is_some() || self.input.token() == "const")
            && self.input.at(2) != "("
        {
            self.global()?
        }

        let mut macros = IndexMap::new();
        let mut subs = IndexMap::new();
        while self.input.accept("macro") {
            let name = self.input.take()?;
            self.name(name)?;
            let id = macros.len();
            ensure!(
                name.len() <= 20 && id < 256,
                "macro name too long or too many macros"
            );
            self.input.expect("(")?;
            self.input.expect("word")?;
            let scope = self.input.pos;
            let arg = self.input.take()?;
            self.name(arg)?;
            self.input.expect(")")?;
            self.names.insert(arg, Value::Dev(Device::new("A", 1)));
            let mut body = self.block(None)?;
            self.annotate(&mut body);
            self.names.remove(arg);
            self.input.end_scope(scope);
            macros.insert(format!("macro {id} {name}"), body);
            self.macros.insert(name, id);
            self.storage.next()
        }

        while self.input.token() == "void" || ty(self.input.token()).is_some() {
            let kind = self.input.take()?;
            let name = self.input.take()?;
            self.name(name)?;
            let index = subs.len();
            ensure!(
                name.len() <= 20 && index < 255,
                "function name too long or too many functions"
            );
            self.input.expect("(")?;

            self.depth = 1;
            let (f, body) = self.scoped(|p| {
                let mut params = vec![];
                if p.input.token() != ")" {
                    loop {
                        let t = p.input.take()?;
                        let n = p.input.take()?;
                        let k = ty(t).ok_or_else(|| anyhow!("expected a parameter type"))?;
                        p.name(n)?;
                        let slot = p.storage.alloc(k)?;
                        p.names.insert(n, Value::Dev(slot.clone()));
                        params.push(slot);
                        if !p.input.accept(",") {
                            break;
                        }
                    }
                }
                p.input.expect(")")?;
                let result = ty(kind).map(|k| p.storage.alloc(k)).transpose()?;
                let mut body = p.block(result.as_ref())?;
                p.annotate(&mut body);
                Ok((
                    Function {
                        name: name.into(),
                        index,
                        depth: p.depth,
                        params,
                        result,
                    },
                    body,
                ))
            })?;
            self.storage.next();
            self.functions.insert(name, f);
            subs.insert(name.to_owned(), body);
        }

        let mut init = vec![];
        if self.input.accept("init") {
            self.depth = 1;
            init = self.block(None)?;
            self.annotate(&mut init);
            ensure!(
                self.depth < 4,
                "LCAL depth exceeds four levels including the scan and init"
            );
            self.storage.next();
        }

        let mut scan = vec![];
        self.depth = 1;
        while self.input.token() == "when" {
            let mut s = self.statement()?;
            self.annotate(std::slice::from_mut(&mut s));
            scan.push(s)
        }
        if self.input.accept("scan") {
            let mut b = self.block(None)?;
            self.annotate(&mut b);
            scan.extend(b)
        }
        ensure!(
            self.input.token() != "init",
            "only one init block is allowed, before when and scan"
        );
        ensure!(
            self.input.token().is_empty() && (!scan.is_empty() || !init.is_empty()),
            "expected when or scan"
        );
        if let Some(notes) = self.input.notes.get(&self.input.pos) {
            let s = scan.last_mut().or_else(|| init.last_mut()).unwrap();
            s.comment = format!("{}\n{}", s.comment, notes.join("\n")).trim().into()
        }

        Ok(Parsed {
            scan,
            init,
            functions: subs,
            macros,
            memory: mem::take(&mut self.memory),
            events: mem::take(&mut self.events),
            storage: mem::take(&mut self.storage),
        })
    }
}
