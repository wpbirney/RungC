//! Lower typed source into ordered networks, preserving scan and branch semantics.

use crate::{
    catalog::*,
    check::{comparison, comparison_kind},
    coils,
    ladder::{Network, Program, Test, Test::*},
    model::*,
    parse::Parsed,
};
use anyhow::{Result, anyhow, bail, ensure};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    mem,
};

type Path = Vec<Test>;

fn on(a: impl ToString) -> Test {
    Contact(a.to_string(), false)
}

fn off(a: impl ToString) -> Test {
    Contact(a.to_string(), true)
}

fn series(g: &[Test], tests: impl IntoIterator<Item = Test>) -> Path {
    g.iter().cloned().chain(tests).collect()
}

fn contacts(path: &[Test]) -> bool {
    path.iter().all(|c| matches!(c, Contact(..)))
}

macro_rules! args {
    ($($v:expr),* $(,)?) => { vec![$(($v).to_string()),*] };
}

#[derive(Default)]
struct Drive {
    relay: String,
    fallthrough: bool,
    last: Option<usize>,
    readback: bool,
    needs_original: bool,
    written: Option<String>,
}

mod events;

#[derive(Default)]
struct Lower<'a> {
    log: Option<&'a events::Log>,
    first_function: usize,
    networks: Vec<Network>,
    line: crate::include::Location,
    pidd: u8,
    bit_index: i64,
    word_index: i64,
    bit_limit: i64,
    word_limit: i64,
    max_bits: i64,
    low_word: i64,
    indices: HashMap<Expr, String>,
    uses_carry: bool,
    drives: HashMap<String, Drive>,
    // Physical writes in alternative arms, with an optional "was driven"
    // relay for joins where no arm might run.
    immediate: HashMap<String, Option<String>>,
    markers: HashMap<String, String>,
    observers: BTreeSet<(usize, String, String)>,
    macro_base: usize,
    arm_len: usize,
    breaks: Vec<String>,
    continues: Vec<String>,
}

impl Lower<'_> {
    // A subroutine may also be called from outside this join. Its writes
    // must never set a caller relay that got reused as ordinary scratch.
    fn marker(&mut self, addr: &str) -> Result<String> {
        if let Some(marker) = self.markers.get(addr) {
            return Ok(marker.clone());
        }
        ensure!(
            self.max_bits < self.bit_limit,
            "out of M7900..M7997 temporaries"
        );
        self.bit_limit -= 1;
        let n = self.bit_limit;
        let marker = format!("M{}", 7997 - n / 8 * 10 - n % 8);
        self.markers.insert(addr.to_owned(), marker.clone());
        Ok(marker)
    }

    fn bit(&mut self) -> Result<String> {
        let n = self.bit_index;
        ensure!(n < self.bit_limit, "out of M7900..M7997 temporaries");
        self.bit_index += 1;
        self.max_bits = self.max_bits.max(self.bit_index);
        Ok(format!("M{}", 7997 - n / 8 * 10 - n % 8))
    }

    fn word(&mut self, w: i64) -> Result<String> {
        self.word_index -= w;
        self.low_word = self.low_word.min(self.word_index);
        ensure!(
            self.word_index >= self.word_limit,
            "out of D7900..D7999 temporaries"
        );
        Ok(format!("D{}", self.word_index))
    }

    fn capture(&mut self, path: &[Test]) -> Result<Test> {
        let tmp = self.bit()?;
        self.emit(path, "OUT", args![tmp], "W")?;
        Ok(on(tmp))
    }

    fn emit(&mut self, tests: &[Test], op: &str, args: Vec<String>, m: &str) -> Result<()> {
        if let Some(section) = callee(op, &args, self.macro_base) {
            for (addr, marker) in &self.immediate {
                if let Some(marker) = marker {
                    self.observers
                        .insert((section, addr.clone(), marker.clone()));
                }
            }
        }
        let mut path = tests.to_vec();
        if path.is_empty()
            && !matches!(
                op,
                "JEND" | "MCR" | "NOP" | "LABEL" | "COMRF" | "CWRD" | "CWWT"
            )
        {
            path.push(on("M8125"))
        }

        // WindLDR allows nine columns including the output and one parallel group.
        let parallel = |t: &Test| matches!(t, Parallel(_));
        while path.iter().filter(|t| parallel(t)).count() > 1 {
            let i = path.iter().position(parallel).unwrap();
            path[i] = self.capture(&path[i..=i])?;
        }

        let limit = if op == "LCAL" {
            LCAL_START
        } else if op == "UMACRO" {
            6
        } else if let Some(f) = form(op) {
            9 - f.width(args.len())
        } else if arity(op) > 0 {
            4
        } else {
            8
        };
        while path.iter().map(Test::width).sum::<usize>() > limit {
            let (i, n) = if path.len() == 1 || path[0].width() > limit {
                (0, 1)
            } else if path[0].width() + path[1].width() <= 8 {
                (0, 2)
            } else {
                ((path[0].width() <= path[1].width()) as usize, 1)
            };
            let t = self.capture(&path[i..i + n])?;
            path.splice(i..i + n, [t]);
        }

        let instance = if op == "PIDD" {
            ensure!(self.pidd < 32, "at most 32 PIDD controllers");
            self.pidd += 1;
            self.pidd - 1
        } else {
            0
        };
        self.networks.push(Network {
            line: self.line.number,
            file: self.line.file.clone(),
            tests: path,
            op: op.into(),
            args,
            mode: m.into(),
            instance,
            ..Network::default()
        });
        Ok(())
    }

    fn array(&mut self, d: &Device, g: &[Test], write: Option<String>) -> Result<String> {
        let m = mode(d.kind());
        let stride = words(m);
        let index = d.index.as_deref().unwrap();

        // Widen once per statement, then guard both the P15 calculation and access.
        let pos = if let Some(p) = self.indices.get(index) {
            p.clone()
        } else {
            // Cache the source subscript. Folding first could make two
            // different calls share a single evaluation.
            let mut folded = index.clone();
            crate::fold::expression(&mut folded, "word")?;
            let source = if self.uses_carry { index } else { &folded };
            let value = self.arithmetic(source, g, "W", None)?;
            let p = self.word(2)?;
            self.indices.insert(index.clone(), p.clone());
            if source.op == "literal" {
                self.emit(g, "MOV", args![value, p], "L")?;
            } else {
                self.emit(g, "CVDT", args![value, p], "WTOL")?;
            }
            p
        };

        let valid = series(
            g,
            [Compare(
                "LC<".into(),
                pos.clone(),
                (d.remaining.unwrap() / stride).to_string(),
                "L".into(),
            )],
        );
        if stride == 2 {
            self.emit(&valid, "MUL", args![pos, 2, "P15"], "L")?
        } else {
            self.emit(&valid, "MOV", args![pos, "P15"], "L")?
        }

        let indirect = format!("{d}:P15");
        if let Some(v) = write {
            self.emit(&valid, "MOV", args![v, indirect], m)?;
            return Ok(v);
        }
        let out = self.word(stride)?;
        self.emit(g, "MOV", args![0, out], m)?;
        self.emit(&valid, "MOV", args![indirect, out], m)?;
        Ok(out)
    }

    fn call(&mut self, e: &Expr, g: &[Test]) -> Result<String> {
        let f = e.function.as_ref().unwrap();
        let staged = e.args.iter().skip(1).any(coils::calls);
        let mut values = vec![];
        for (p, a) in f.params.iter().zip(&e.args) {
            let k = p.kind();
            let m = mode(k);
            let out = if !staged {
                p.to_string()
            } else if k == "bit" {
                self.bit()?
            } else {
                self.word(words(m))?
            };
            if k == "bit" {
                let path = series(g, self.condition(a, g)?);
                self.emit(&path, "OUT", args![out], "W")?
            } else {
                self.arithmetic(a, g, m, Some(out.clone()))?;
            }
            values.push(out);
        }

        if staged {
            for (p, v) in f.params.iter().zip(values) {
                if p.kind() == "bit" {
                    self.emit(&[on(v)], "OUT", args![p], "W")?
                } else {
                    self.emit(g, "MOV", args![v, p], mode(p.kind()))?
                }
            }
        }

        self.emit(g, "LCAL", args![self.first_function + f.index], "W")?;
        Ok(f.result
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default())
    }

    fn arithmetic(
        &mut self,
        e: &Expr,
        g: &[Test],
        m: &str,
        dest: Option<String>,
    ) -> Result<String> {
        let op = e.op.as_str();
        let size = words(m);
        let output = |s: &mut Self| dest.clone().map_or_else(|| s.word(size), Ok);

        if op == "call" {
            let v = self.call(e, g)?;
            let out = output(self)?;
            self.emit(g, "MOV", args![v, out], m)?;
            return Ok(out);
        }

        if !mode(op).is_empty() || !math(op).is_empty() {
            let src = if !mode(op).is_empty() {
                mode(&e.value.to_string())
            } else {
                "F"
            };
            let mut args = vec![];
            for a in &e.args {
                if a.op == "literal" {
                    let tmp = self.word(words(src))?;
                    self.arithmetic(a, g, src, Some(tmp.clone()))?;
                    args.push(tmp)
                } else {
                    args.push(self.arithmetic(a, g, src, None)?)
                }
            }
            let out = output(self)?;
            args.push(out.clone());
            if mode(op).is_empty() {
                self.emit(g, math(op), args, "F")?
            } else {
                self.emit(g, "CVDT", args, &format!("{src}TO{m}"))?
            }
            return Ok(out);
        }

        if op == "literal"
            && m == "W"
            && let Some(n) = e.value.int()
            && n < 0
        {
            let out = output(self)?;
            self.emit(g, "SUB", args![0, -n, out], m)?;
            return Ok(out);
        }
        if matches!(op, "device" | "literal") {
            let value = if let Some(d) = e.value.dev().filter(|d| d.index.is_some()) {
                self.array(d, g, None)?
            } else {
                e.value.to_string()
            };
            if let Some(d) = dest {
                self.emit(g, "MOV", args![value, d], m)?
            }
            return Ok(value);
        }

        if matches!(op, "<<" | ">>") {
            let out = output(self)?;
            self.arithmetic(&e.args[0], g, m, Some(out.clone()))?;
            let b = &e.args[1].value;
            if !b.zero() {
                self.emit(
                    g,
                    if op == "<<" { "SFTL" } else { "SFTR" },
                    args![out, 0, 16, b],
                    "W",
                )?
            }
            return Ok(out);
        }

        let instr = match op {
            "+" => "ADD",
            "-" => "SUB",
            "*" => "MUL",
            "/" | "%" => "DIV",
            "&" => "ANDW",
            "|" => "ORW",
            "^" => "XORW",
            "~" => "MOVN",
            _ => bail!("no ladder lowering for {op}"),
        };
        let mut args = vec![];
        for a in &e.args {
            args.push(self.arithmetic(a, g, m, None)?)
        }
        if op == "-" && args.len() == 1 {
            args.insert(0, "0".into())
        }
        let footprint = result_words(instr, m);

        // Products store their upper word first. DIV stores quotient then remainder.
        if footprint > size {
            args.push(self.word(footprint)?);
            self.emit(g, instr, args, m)?;
            let value = format!(
                "D{}",
                self.word_index + if matches!(op, "*" | "%") { size } else { 0 }
            );
            if let Some(d) = dest {
                self.emit(g, "MOV", args![value, d], m)?
            }
            return Ok(value);
        }
        let out = output(self)?;
        if m != "F" && matches!(instr, "ADD" | "SUB") && args == [&out[..], "1"] {
            self.emit(g, if instr == "ADD" { "INC" } else { "DEC" }, args![out], m)?
        } else {
            args.push(out.clone());
            self.emit(g, instr, args, m)?
        }
        Ok(out)
    }

    fn condition(&mut self, e: &Expr, g: &[Test]) -> Result<Path> {
        self.predicate(e, g, false, false)
    }

    fn one_contact(&mut self, e: &Expr, g: &[Test]) -> Result<Test> {
        let mut tests = self.condition(e, g)?;
        if tests.len() == 1 && contacts(&tests) {
            Ok(tests.remove(0))
        } else {
            self.capture(&tests)
        }
    }

    fn predicate(&mut self, e: &Expr, g: &[Test], neg: bool, nested: bool) -> Result<Path> {
        let op = e.op.as_str();
        let test = match op {
            "call" => {
                let slot = self.call(e, g)?;
                self.capture(&[on(slot)])?
            }
            "CC=" | "CC>=" | "DC=" | "DC>=" => {
                let t = Preset(
                    op.into(),
                    e.args[0].value.to_string(),
                    e.args[1].value.to_string(),
                );
                if neg { self.capture(&[t])? } else { t }
            }
            "SOTU" | "SOTD" => {
                let mut path = self.condition(&e.args[0], g)?;
                path.push(Edge(op.into()));
                if neg || !g.is_empty() || nested {
                    self.capture(&path)?
                } else {
                    return Ok(path);
                }
            }
            "!" => return self.predicate(&e.args[0], g, !neg, nested),
            "device" => {
                let mut addr = e.value.to_string();
                if let Some(d) = self.drives.get_mut(&addr) {
                    if let Some(written) = &d.written
                        && d.last.is_some()
                    {
                        let saved = on(&d.relay);
                        let old = vec![off(written), on(addr)];
                        if neg {
                            return Ok(vec![
                                saved.inverse(),
                                Parallel(old.iter().map(|t| vec![t.inverse()]).collect()),
                            ]);
                        }
                        return Ok(vec![Parallel(vec![vec![saved], old])]);
                    }
                    if d.readback {
                        addr = d.relay.clone()
                    } else if d.last.is_some() {
                        d.needs_original = true
                    }
                }
                on(addr)
            }
            "literal" => Contact("M8125".into(), e.value.zero()),
            "&&" | "||" => {
                let mut a = self.predicate(&e.args[0], g, neg, true)?;
                let b = self.predicate(&e.args[1], g, neg, true)?;
                if (op == "&&") != neg {
                    a.extend(b);
                    return Ok(a);
                }
                return self.parallel(vec![a, b]);
            }
            _ if comparison(op) => {
                let (a, b) = (&e.args[0], &e.args[1]);
                if a.kind == "bit" || b.kind == "bit" {
                    let eq = matches!(op, "==" | "!=");
                    if eq && b.kind == "literal" {
                        return self.predicate(a, g, neg ^ (op == "!=") ^ b.value.zero(), nested);
                    }
                    let mut left = self.one_contact(a, g)?;
                    let mut right = self.one_contact(b, g)?;
                    if eq {
                        if neg != (op == "!=") {
                            left = left.inverse()
                        }
                        let complement = vec![left.inverse(), right.inverse()];
                        return Ok(vec![Parallel(vec![vec![left, right], complement])]);
                    }
                    if matches!(op, "<" | ">=") {
                        mem::swap(&mut left, &mut right)
                    }
                    if neg != matches!(op, "<=" | ">=") {
                        return Ok(vec![Parallel(vec![vec![left.inverse()], vec![right]])]);
                    }
                    return Ok(vec![left, right.inverse()]);
                }
                let m = mode(comparison_kind(&e.args));
                let suffix = match op {
                    "==" => "=",
                    "!=" => "<>",
                    _ => op,
                };
                Compare(
                    format!("LC{suffix}"),
                    self.arithmetic(a, g, m, None)?,
                    self.arithmetic(b, g, m, None)?,
                    m.into(),
                )
            }
            _ => bail!("unsupported condition {op}"),
        };
        Ok(vec![if neg { test.inverse() } else { test }])
    }

    fn parallel(&mut self, parts: Vec<Path>) -> Result<Path> {
        let mut branches = vec![];
        for mut part in parts {
            if matches!(&part[..], [Parallel(_)]) {
                if let Parallel(p) = part.remove(0) {
                    branches.extend(p)
                }
            } else if part.len() <= 8 && contacts(&part) {
                branches.push(part)
            } else {
                branches.push(vec![self.capture(&part)?])
            }
        }
        while branches.len() > 8 {
            let p = branches.drain(..8).collect();
            branches.insert(0, vec![self.capture(&[Parallel(p)])?]);
        }
        Ok(vec![Parallel(branches)])
    }

    // Alternative arms contribute to one coil. Preserve previous contributions
    // only where a later assignment does not supersede them.
    fn drive(&mut self, dest: &str, g: &[Test], tests: Path, comments: bool) -> Result<()> {
        if let Some(marker) = self.immediate.get(dest) {
            // Publish on the selected path, preserving the current physical
            // value through inactive siblings. The helper tracks whether any
            // arm drove this coil, so an unmatched switch still drives it off.
            let seen = marker.clone();
            let (arm, guard) = g.split_at(self.arm_len);
            let enabled = match arm {
                [t @ Contact(..)] => t.clone(),
                _ => self.capture(arm)?,
            };
            if let Some(seen) = seen {
                self.emit(std::slice::from_ref(&enabled), "SET", args![seen], "W")?;
            }
            let keep = vec![enabled.inverse(), on(dest)];
            let path = if tests == [off("M8125")] {
                keep
            } else {
                self.parallel(vec![series(&[enabled], series(guard, tests)), keep])?
            };
            return self.emit(&path, "OUT", args![dest], "W");
        }
        let zero = tests == [off("M8125")];
        let mut path = if zero { tests } else { series(g, tests) };
        let Some(mut d) = self.drives.remove(dest) else {
            return self.emit(&path, "OUT", args![dest], "W");
        };
        let first = d.last.is_none();
        if !first {
            let overwrite = d.fallthrough || d.readback;
            if zero && !(overwrite || comments || d.needs_original) {
                d.readback = true;
                self.drives.insert(dest.into(), d);
                return Ok(());
            }
            let mut keep = vec![on(&d.relay)];
            if overwrite {
                let enabled = if g.len() == 1 && contacts(g) {
                    g[0].clone()
                } else {
                    self.capture(g)?
                };
                keep.push(enabled.inverse())
            }
            path = if zero {
                keep
            } else {
                self.parallel(vec![keep, path])?
            };
        }
        self.emit(&path, "OUT", args![d.relay], "W")?;
        d.last = Some(self.networks.len() - 1);
        // Reads of the original coil up to this point precede this write.
        d.needs_original = false;
        if let Some(w) = &d.written {
            let seen = if first {
                g.to_vec()
            } else {
                self.parallel(vec![vec![on(w)], g.to_vec()])?
            };
            self.emit(&seen, "OUT", args![w], "W")?
        }
        d.readback = true;
        self.drives.insert(dest.into(), d);
        Ok(())
    }

    fn push_break(&mut self, s: &Stmt, g: &[Test]) -> Result<Path> {
        let mut path = g.to_vec();
        let mut stop = String::new();
        if transfers(&s.body, "break") {
            stop = self.bit()?;
            self.emit(g, "RST", args![stop], "W")?;
            path.push(off(&stop))
        }
        self.breaks.push(stop);
        Ok(path)
    }

    fn for_loop(&mut self, s: &Stmt, g: &[Test], controlled: bool) -> Result<()> {
        let gate = self.push_break(s, g)?;
        let skip = if transfers(&s.body, "continue") {
            self.bit()?
        } else {
            String::new()
        };
        self.continues.push(skip.clone());
        for iteration in &s.body {
            let mut active = gate.clone();
            if !skip.is_empty() {
                self.emit(&gate, "RST", args![skip], "W")?;
                active.push(off(&skip))
            }
            self.block(&iteration.body, &active, controlled)?
        }
        self.continues.pop();
        self.breaks.pop();
        Ok(())
    }

    fn switch(&mut self, s: &Stmt, g: &[Test], controlled: bool) -> Result<()> {
        let selector = self.word(words(&s.mode))?;
        self.arithmetic(&s.expr, g, &s.mode, Some(selector.clone()))?;
        let active = self.bit()?;
        self.emit(g, "RST", args![active], "W")?;
        let gate = self.push_break(s, g)?;
        let labels: Vec<_> = s.body.iter().filter_map(|c| c.args[0].int()).collect();
        for case in &s.body {
            self.line = case.line.clone();
            let mark = (self.word_index, self.bit_index);
            let label = case.args[0].int();
            let tests = label
                .as_ref()
                .map_or(&labels[..], std::slice::from_ref)
                .iter()
                .map(|v| {
                    Compare(
                        if label.is_some() { "LC=" } else { "LC<>" }.into(),
                        selector.clone(),
                        v.to_string(),
                        s.mode.clone(),
                    )
                });
            self.emit(&series(&gate, tests), "SET", args![active], "W")?;
            self.networks.last_mut().unwrap().comment = case.comment.clone();
            self.alternative(&case.body, &series(&gate, [on(&active)]), controlled)?;
            (self.word_index, self.bit_index) = mark;
        }
        self.breaks.pop();
        Ok(())
    }

    // An inactive sibling must preserve the selected value. Inside the
    // selected arm an ordinary false guard must still turn its OUT off.
    fn alternative(&mut self, body: &[Stmt], g: &[Test], controlled: bool) -> Result<()> {
        let previous = mem::replace(&mut self.arm_len, g.len());
        self.block(body, g, controlled)?;
        self.arm_len = previous;
        Ok(())
    }

    fn branch(&mut self, s: &Stmt, g: &[Test]) -> Result<()> {
        let mut tests = self.condition(&s.expr, g)?;
        let first = &s.body[0];

        // Snapshot a mutable condition before using it on multiple networks.
        if s.op == "when" && first.op == "call" && !first.expr.args.is_empty()
            || s.op == "if"
                && !coils::can_retest(&tests, s)
                && (!s.other.is_empty() || s.body.len() > 1 || !coils::single(first))
            || !s.other.is_empty() && tests.len() > 1 && !contacts(&tests)
        {
            tests = vec![self.capture(&tests)?]
        }

        if s.other.is_empty() {
            return self.block(&s.body, &series(g, tests), false);
        }

        // Both arms start with the same visible coils, including any joins
        // owned by an enclosing if. Keep contributions to the merged OUT,
        // but hide writes from the first arm while evaluating its sibling.
        let mut changed: Vec<_> = self
            .drives
            .iter()
            .filter(|(_, d)| !d.readback)
            .map(|(addr, _)| addr.clone())
            .collect();
        self.alternative(&s.body, &series(g, tests.clone()), false)?;
        changed.retain(|addr| std::mem::take(&mut self.drives.get_mut(addr).unwrap().readback));
        let other = match &tests[..] {
            [Parallel(p)] => p.iter().map(|path| path[0].inverse()).collect(),
            [t] => vec![t.inverse()],
            _ => self.parallel(tests.iter().map(|t| vec![t.inverse()]).collect())?,
        };
        self.alternative(&s.other, &series(g, other), false)?;
        for addr in changed {
            self.drives.get_mut(&addr).unwrap().readback = true;
        }
        Ok(())
    }

    fn block(&mut self, stmts: &[Stmt], g: &[Test], controlled: bool) -> Result<()> {
        let mut comments = vec![];
        for raw in stmts {
            let folded = coils::fold(raw, false);
            let s = folded.as_ref().unwrap_or(raw);
            if !s.comment.is_empty() {
                comments.push(s.comment.clone())
            }

            let start = self.networks.len();
            let mark = (self.word_index, self.bit_index);
            self.line = s.line.clone();
            self.indices.clear();

            let mut joins = vec![];
            // A nested alternative can have just one arm writing a coil
            // shared by an outer join. Resolve its missing arm here, before
            // the next statement can read the result.
            let mut nested = vec![];
            if !self.immediate.is_empty()
                && (s.op == "switch" || s.op == "if" && !s.other.is_empty())
            {
                let mut outputs = BTreeSet::new();
                coils::destinations(&s.body, &mut outputs);
                coils::destinations(&s.other, &mut outputs);
                for addr in outputs {
                    if self.immediate.contains_key(&addr)
                        && (g.len() > self.arm_len || !coils::always_driven(s, &addr))
                    {
                        let marker = self.marker(&addr)?;
                        self.emit(&g[..self.arm_len], "RST", args![marker], "W")?;
                        let old = self
                            .immediate
                            .insert(addr.clone(), Some(marker.clone()))
                            .unwrap();
                        nested.push((addr, marker, old));
                    }
                }
            }
            for addr in coils::shared(s) {
                if self.drives.contains_key(&addr) || self.immediate.contains_key(&addr) {
                    continue;
                }
                if coils::needs_immediate_write(s, &addr) {
                    let marker = if g.is_empty() && coils::always_driven(s, &addr) {
                        None
                    } else {
                        let relay = self.marker(&addr)?;
                        self.emit(&[], "RST", args![relay], "W")?;
                        Some(relay)
                    };
                    self.immediate.insert(addr.clone(), marker);
                } else {
                    let mut d = Drive {
                        relay: self.bit()?,
                        fallthrough: s.op == "switch",
                        ..Drive::default()
                    };
                    if d.fallthrough && coils::reads(&s.body, &addr) {
                        d.written = Some(self.bit()?)
                    }
                    self.drives.insert(addr.clone(), d);
                }
                joins.push(addr)
            }

            let op = s.op.as_str();
            let e = &s.expr;
            let d = &s.dest;
            let mut args: Vec<_> = s.args.iter().map(ToString::to_string).collect();
            if matches!(op, "set" | "reset" | "toggle" | "SET" | "RST")
                && let Some(Some(marker)) = self.immediate.get(&d.to_string())
            {
                self.emit(g, "SET", args![marker], "W")?;
            }
            match op {
                "const" => continue,
                "log" => self.log.unwrap().enqueue(self, g, &args[0])?,
                "block" => self.block(&s.body, g, controlled)?,
                "for" => self.for_loop(s, g, controlled)?,
                "switch" => self.switch(s, g, controlled)?,
                "break" | "continue" => {
                    let stack = if op == "break" {
                        &self.breaks
                    } else {
                        &self.continues
                    };
                    self.emit(g, "SET", args![stack.last().unwrap()], "W")?
                }
                "call" => {
                    self.call(e, g)?;
                }
                "fork" => {
                    let prefix = series(g, self.condition(e, g)?);
                    let mut paths = vec![];
                    for b in &s.body {
                        let p = self.condition(&b.expr, g)?;
                        ensure!(
                            prefix.len() + p.len() <= 8 && contacts(&prefix) && contacts(&p),
                            "parallel outputs need series contacts fitting eight cells"
                        );
                        let coil = &b.body[0];
                        paths.push((p, coil.op.clone(), coil.dest.to_string()))
                    }
                    self.networks.push(Network {
                        line: s.line.number,
                        file: s.line.file.clone(),
                        op: "fork".into(),
                        tests: prefix,
                        paths,
                        mode: "W".into(),
                        ..Network::default()
                    })
                }
                "master" | "skip_if" => {
                    ensure!(
                        g.is_empty() && !controlled,
                        "master and skip_if must be top-level scan blocks"
                    );
                    let (a, b) = if op == "master" {
                        ("MCS", "MCR")
                    } else {
                        ("JMP", "JEND")
                    };
                    let path = self.condition(e, &[])?;
                    self.emit(&path, a, vec![], "W")?;
                    self.block(&s.body, &[], true)?;
                    self.emit(&[], b, vec![], "W")?
                }
                "LCAL" | "NOP" | "UMACRO" => self.emit(g, op, args, "W")?,
                "if" | "when" => self.branch(s, g)?,
                "LABEL" | "COMRF" | "CWRD" | "CWWT" if !g.is_empty() || controlled => {
                    bail!("{op} must be at top level")
                }
                _ if form(op).is_some() || arity(op) > 0 => {
                    let m = if arity(op) > 0 {
                        args.push(d.to_string());
                        mode(d.kind())
                    } else {
                        &s.mode
                    };
                    self.emit(g, op, args, m)?;
                    let r = self.networks.last_mut().unwrap();
                    r.repeat = s.repeat;
                    r.mask = s.mask;
                }
                _ if COUNTERS.contains(&op) => {
                    ensure!(
                        g.is_empty(),
                        "place counters directly inside scan and supply all input conditions"
                    );
                    let mut cs = vec![];
                    for a in &e.args {
                        cs.push(self.one_contact(a, &[])?)
                    }
                    args.insert(0, d.to_string());
                    self.emit(&[Inputs(cs)], op, args, "W")?
                }
                _ if COILS.contains(&op) || TIMERS.contains(&op) => {
                    args.insert(0, d.to_string());
                    self.emit(g, op, args, "W")?
                }
                "set" | "reset" => {
                    self.emit(g, if op == "set" { "SET" } else { "RST" }, args![d], "W")?
                }
                "toggle" => {
                    let old = self.capture(&[on(d)])?;
                    self.emit(&series(g, [old.clone()]), "RST", args![d], "W")?;
                    self.emit(&series(g, [old.inverse()]), "SET", args![d], "W")?
                }
                "=" if d.index.is_some() => {
                    let v = self.arithmetic(e, g, mode(d.kind()), None)?;
                    self.array(d, g, Some(v))?;
                }
                "=" if d.kind() != "bit" => {
                    self.arithmetic(e, g, mode(d.kind()), Some(d.to_string()))?;
                }
                "=" => {
                    let tests = match e.op.as_str() {
                        "call" => vec![on(self.call(e, g)?)],
                        "literal" if !e.value.zero() => vec![],
                        _ => self.condition(e, g)?,
                    };
                    self.drive(&d.to_string(), g, tests, !comments.is_empty())?
                }
                _ => bail!("unsupported statement {op}"),
            }

            for (addr, marker, old) in nested {
                let active = self.capture(&g[..self.arm_len])?;
                let keep = Parallel(vec![vec![active.inverse()], vec![on(&marker)]]);
                self.emit(&[keep, on(&addr)], "OUT", args![addr], "W")?;
                if old.is_some() {
                    self.emit(&[active], "SET", args![marker], "W")?;
                }
                self.immediate.insert(addr, old);
            }
            for addr in joins {
                if let Some(marker) = self.immediate.remove(&addr) {
                    if let Some(seen) = marker {
                        self.emit(&[on(seen), on(&addr)], "OUT", args![addr], "W")?;
                    }
                    continue;
                }
                let drive = self.drives.remove(&addr).unwrap();
                // A later arm still reads the incoming value after the last
                // candidate write. Keep the physical coil intact until here.
                if drive.needs_original {
                    self.emit(&[on(drive.relay)], "OUT", args![addr], "W")?;
                    continue;
                }
                let last = drive
                    .last
                    .ok_or_else(|| anyhow!("missing coil assignment"))?;
                self.networks[last].args = vec![addr.clone()];
                for r in &mut self.networks[last + 1..] {
                    for t in &mut r.tests {
                        t.rename(&drive.relay, &addr)
                    }
                }
            }

            if !comments.is_empty() && self.networks.len() > start {
                let first = &mut self.networks[start];
                comments.push(mem::take(&mut first.comment));
                first.comment = comments.join("\n").trim().into();
                comments.clear();
            }

            // Only parent temporaries stay live across statements.
            (self.word_index, self.bit_index) = mark;
        }
        Ok(())
    }
}

fn callee(op: &str, args: &[String], macro_base: usize) -> Option<usize> {
    let base = match op {
        "LCAL" => 0,
        "UMACRO" => macro_base,
        _ => return None,
    };
    Some(base + args.first()?.parse::<usize>().ok()?)
}

// Notify a partial join only when its callee actually writes the device.
// Following calls transitively keeps a read-only arm distinct from one
// that ran a conditional SET, even if the bit was already on.
fn observe_calls(c: &mut Lower<'_>, p: &mut Program) {
    let mut visited = BTreeSet::new();
    while let Some((section, addr, marker)) = c.observers.pop_first() {
        if !visited.insert((section, addr.clone(), marker.clone())) {
            continue;
        }
        let Some((_, body)) = p.sections.get_index_mut(section) else {
            continue;
        };
        let mut updated = vec![];
        for r in mem::take(body) {
            if let Some(next) = callee(&r.op, &r.args, c.macro_base) {
                c.observers.insert((next, addr.clone(), marker.clone()));
            }
            if COILS.contains(&r.op.as_str()) && r.args.first() == Some(&addr) {
                updated.push(Network {
                    line: r.line,
                    file: r.file.clone(),
                    tests: if matches!(r.op.as_str(), "OUT" | "OUTN") {
                        vec![on("M8125")]
                    } else {
                        r.tests.clone()
                    },
                    op: "SET".into(),
                    args: args![marker],
                    mode: "W".into(),
                    ..Network::default()
                });
            }
            updated.push(r);
        }
        *body = updated;
    }
}

fn transfers(stmts: &[Stmt], op: &str) -> bool {
    stmts.iter().any(|s| {
        s.op == op
            || s.op != "for"
                && !(s.op == "switch" && op == "break")
                && (transfers(&s.body, op) || transfers(&s.other, op))
    })
}

fn bind_devices(stmts: &mut [Stmt], bases: &[i64]) -> Result<()> {
    for s in stmts {
        let mut pending = vec![&mut s.expr];
        let mut devices = vec![];
        if !s.dest.bank.is_empty() {
            devices.push(&mut s.dest)
        }
        for arg in &mut s.args {
            if let Value::Dev(d) = arg {
                devices.push(d);
            }
        }
        loop {
            if let Some(d) = devices.pop() {
                d.bind(bases);
                ensure!(
                    d.internal
                        || !matches!(d.bank.as_str(), "D" | "M")
                        || !(7900..8000).contains(&d.n),
                    "{}: {d} reserved for compiler temporaries",
                    s.line
                );
                ensure!(
                    d.bit.is_none()
                        && matches!(
                            d.bank.as_str(),
                            "D" | "Q" | "I" | "M" | "T" | "C" | "R" | "A"
                        ),
                    "{}: unsupported ladder device {d}",
                    s.line
                );
                if let Some(i) = &mut d.index {
                    pending.push(i)
                }
            } else if let Some(e) = pending.pop() {
                pending.extend(e.args.iter_mut());
                if let Value::Dev(d) = &mut e.value {
                    devices.push(d)
                }
            } else {
                break;
            }
        }
        bind_devices(&mut s.body, bases)?;
        bind_devices(&mut s.other, bases)?
    }
    Ok(())
}

pub fn lower(parsed: Parsed) -> Result<Program> {
    let carry = parsed.memory.uses_carry;
    let (layout, log) = events::allocate(parsed.memory, parsed.events.first_line)?;
    // A log call anywhere in the program needs the same first-scan setup as
    // an explicit init block. Assign function labels only after parsing both.
    const RUNTIME: &str = "0 RungC Runtime";
    const INIT: &str = "1 RungC Init";
    let has_init = log.is_some() || !parsed.init.is_empty();
    let mut sections = vec![(RUNTIME.to_owned(), parsed.scan)];
    if has_init {
        sections.push((INIT.to_owned(), parsed.init));
    }
    let first_function = sections.len();
    let count = first_function + parsed.functions.len();
    ensure!(count <= 256, "init needs a free subroutine label");
    for (name, body) in parsed.functions {
        sections.push((format!("{} {name}", sections.len()), body));
    }
    sections.extend(parsed.macros);
    let mut p = Program {
        variables: layout.variables,
        tags: layout.tags,
        events: parsed.events.messages,
        memory_map: layout.map,
        ..Program::default()
    };
    let mut c = Lower {
        uses_carry: carry,
        log: log.as_ref(),
        first_function,
        macro_base: count,
        bit_limit: 80 - parsed.storage.peak_bits,
        word_limit: 7900 + parsed.storage.peak_regs,
        low_word: 8000,
        ..Lower::default()
    };

    let mut taken = HashSet::new();
    for (title, mut body) in sections {
        c.markers.clear();
        crate::fold::block(&mut body, carry)?;
        bind_devices(&mut body, &layout.bases)?;

        // Keep live caller scratch storage separate from every callee.
        c.word_index = c.low_word;
        c.bit_index = c.max_bits;
        if title == RUNTIME && has_init {
            c.emit(&[on("M8120")], "LCAL", args![1], "W")?;
        }
        if let Some(log) = c.log.filter(|_| title == INIT) {
            log.init(&mut c)?;
        }
        c.block(&body, &[], false)
            .map_err(|e| anyhow!("{}: {e}", c.line))?;

        if let Some(log) = c.log.filter(|_| title == RUNTIME) {
            log.flush(&mut c)?;
        }
        let mut labels = HashSet::new();
        for r in &c.networks {
            let op = r.op.as_str();
            ensure!(
                !title.starts_with("macro ")
                    || !matches!(
                        op,
                        "UMACRO"
                            | "MCS"
                            | "MCR"
                            | "JMP"
                            | "JEND"
                            | "LCAL"
                            | "LABEL"
                            | "DJNZ"
                            | "LJMP"
                    ),
                "{}: {op} forbidden in macro",
                r.location()
            );
            if op == "LABEL" {
                let n = r.args[0].parse::<usize>()?;
                ensure!(
                    n >= count && taken.insert(n),
                    "{}: duplicate or reserved label {n}",
                    r.location()
                );
                labels.insert(n);
            }
        }
        for r in &c.networks {
            if matches!(r.op.as_str(), "DJNZ" | "LJMP") {
                let n = r.args.last().unwrap().parse::<usize>()?;
                ensure!(
                    labels.contains(&n),
                    "{}: missing local label {n}",
                    r.location()
                )
            }
        }
        p.sections.insert(title, mem::take(&mut c.networks));
    }
    observe_calls(&mut c, &mut p);
    if c.log.is_some() {
        ensure!(
            p.networks().filter(|r| r.op == "DLOG").count() <= 48,
            "log requires one of the 48 DLOG instructions"
        );
        for r in p.networks().filter(|r| r.op == "DLOG" && r.line != 0) {
            ensure!(
                !r.args[0].eq_ignore_ascii_case(events::FOLDER),
                "{}: folder EVENTS is reserved by log",
                r.location()
            );
        }
    }
    Ok(p)
}
