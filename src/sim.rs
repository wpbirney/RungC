//! Deterministic FC6A scan execution over the compiler's ladder networks.
//! No editor, PLC connection, wall clock or host files are used by the engine.
mod memory;
mod numeric;
mod script;
mod timing;

use crate::{
    backend::Simulation,
    catalog::{COILS, TIMERS},
    ladder::{Network, Program, Test},
};
use anyhow::{Context, Result, bail, ensure};
use memory::{Memory, offset, supported_device};
use std::{
    collections::{HashMap, HashSet},
    io::Write,
};
use timing::{Counter, Timer};

#[derive(Default)]
struct Machine {
    mem: Memory,
    scan: u64,
    ms: u64,
    elapsed: u64,
    edges: HashMap<(usize, usize, usize), bool>,
    timers: HashMap<String, Timer>,
    counters: HashMap<String, Counter>,
    fifo: Option<(String, u32)>,
    completion: Option<(String, String)>,
    event: Option<u16>,
}

pub(crate) fn run(p: &Program, options: &Simulation<'_>, out: &mut dyn Write) -> Result<()> {
    ensure!(options.scan_ms > 0, "scan duration must be positive");
    let mut double_counters = HashSet::new();
    for r in p.networks() {
        if matches!(r.op.as_str(), "CNTD" | "CUDD" | "CDPD") {
            let base = r.args[0][1..].parse::<u32>()?;
            double_counters.insert(r.args[0].clone());
            double_counters.insert(format!("C{}", base + 1));
        }
    }
    for r in p.networks() {
        validate(r, &double_counters)
            .with_context(|| format!("source {} ({})", r.location(), r.op))?;
    }
    let mut plc = Machine {
        ms: options.scan_ms.into(),
        ..Machine::default()
    };
    script::run(p, &mut plc, options, out)
}

fn check_tests(tests: &[Test], double_counters: &HashSet<String>) -> Result<()> {
    for t in tests {
        match t {
            Test::Preset(op, key, _) if op.starts_with("CC") && double_counters.contains(key) => {
                bail!("CC comparisons do not support double-word counter {key}")
            }
            Test::Contact(key, _) | Test::Preset(_, key, _) => supported_device(key)?,
            Test::Compare(_, a, b, _) => {
                supported_device(a)?;
                supported_device(b)?;
            }
            Test::Parallel(paths) => {
                for path in paths {
                    check_tests(path, double_counters)?;
                }
            }
            Test::Inputs(pins) => check_tests(pins, double_counters)?,
            Test::Edge(_) => {}
        }
    }
    Ok(())
}

// Fail before scan one, including instructions in unselected arms.
fn validate(r: &Network, double_counters: &HashSet<String>) -> Result<()> {
    let op = r.op.as_str();
    let supported = match op {
        "LCAL" | "NOP" | "fork" | "JMP" | "JEND" | "CNT" | "CNTD" | "CDP" | "CDPD" | "CUD"
        | "CUDD" => true,
        "FIFOF" | "FOEX" | "FIEX" => r.instance == 1,
        "DLOG" => r.line == 0 && r.args[0] == "EVENTS",
        _ => COILS.contains(&op) || TIMERS.contains(&op) || numeric::supports(r),
    };
    ensure!(
        supported,
        "simulator does not support this {op} instruction"
    );
    for a in &r.args {
        supported_device(a)?;
    }
    for (path, _, addr) in &r.paths {
        check_tests(path, double_counters)?;
        supported_device(addr)?;
    }
    check_tests(&r.tests, double_counters)
}

fn contact(mem: &Memory, t: &Test) -> Result<bool> {
    Ok(match t {
        Test::Contact(key, nc) => mem.bit(key) != *nc,
        Test::Compare(op, a, b, m) => numeric::compare(&op[2..], mem.read(a, m)?, mem.read(b, m)?),
        Test::Preset(op, key, n) => {
            let current = if op.starts_with("CC") {
                mem.get(&format!("CC{}", &key[1..]))
            } else {
                mem.get(key)
            };
            numeric::compare(&op[2..], current as f64, n.parse()?)
        }
        Test::Parallel(paths) => {
            let mut result = false;
            for path in paths {
                let mut enabled = true;
                for t in path {
                    enabled &= contact(mem, t)?;
                }
                result |= enabled;
            }
            result
        }
        _ => bail!("invalid contact {t:?}"),
    })
}

impl Machine {
    fn step(&mut self, p: &Program) -> Result<()> {
        self.scan += 1;
        self.mem.put("M8125", 1);
        self.mem.put("M8120", (self.scan == 1) as u32);
        for (key, half) in [("M8121", 500), ("M8122", 50), ("M8123", 5)] {
            self.mem.put(key, ((self.elapsed / half) % 2) as u32);
        }
        self.elapsed = self
            .elapsed
            .checked_add(self.ms)
            .context("simulated time overflow")?;
        if let Some((done, status)) = self.completion.take() {
            self.mem.put(&done, 1);
            self.mem.put(&status, 0);
        }
        self.section(p, 0, 0)
            .with_context(|| format!("scan {} at {} ms", self.scan, self.elapsed))
    }

    fn section(&mut self, p: &Program, id: usize, depth: usize) -> Result<()> {
        ensure!(depth < 4, "excessive LCAL depth");
        let (name, body) = p.sections.get_index(id).context("missing subroutine")?;
        let mut skip = false;
        for (i, r) in body.iter().enumerate() {
            if skip && r.op != "JEND" {
                continue;
            }
            self.network(p, id, i, depth, r, &mut skip)
                .with_context(|| {
                    format!("{name}, rung {}, source {} ({})", i + 1, r.location(), r.op)
                })?;
        }
        Ok(())
    }

    fn network(
        &mut self,
        p: &Program,
        id: usize,
        i: usize,
        depth: usize,
        r: &Network,
        skip: &mut bool,
    ) -> Result<()> {
        let mut enabled = true;
        for (j, t) in r.tests.iter().enumerate() {
            match t {
                Test::Edge(op) => {
                    let last = self
                        .edges
                        .insert((id, i, j), enabled)
                        .unwrap_or(self.scan == 1 && enabled);
                    enabled = enabled != last && enabled == (op == "SOTU");
                }
                Test::Inputs(pins) => return self.counter(r, pins),
                _ => enabled &= contact(&self.mem, t)?,
            }
        }
        let op = r.op.as_str();
        let a = &r.args;
        match op {
            "JMP" => *skip = enabled,
            "JEND" => *skip = false,
            "fork" => {
                for (path, action, key) in &r.paths {
                    let mut power = enabled;
                    for t in path {
                        power &= contact(&self.mem, t)?;
                    }
                    self.coil(action, key, power);
                }
            }
            _ if COILS.contains(&op) => self.coil(op, &a[0], enabled),
            _ if TIMERS.contains(&op) => self.timer(r, enabled)?,
            _ if !enabled => {}
            "NOP" => {}
            "LCAL" => self.section(p, a[0].parse()?, depth + 1)?,
            "FIFOF" => self.fifo = Some((a[2].clone(), a[1].parse()?)),
            "FIEX" | "FOEX" => self.queue(op, &a[0])?,
            "DLOG" => {
                ensure!(self.completion.is_none(), "event writer busy");
                self.event = Some(self.mem.get(&a[1]) as u16);
                self.mem.put(&a[3], 32);
                self.completion = Some((a[2].clone(), a[3].clone()));
            }
            _ => numeric::execute(&mut self.mem, r)?,
        }
        Ok(())
    }

    fn coil(&mut self, op: &str, key: &str, enabled: bool) {
        let value = match op {
            "OUT" => enabled,
            "OUTN" => !enabled,
            "SET" | "RST" if !enabled => return,
            "SET" => true,
            "RST" => false,
            _ => unreachable!(),
        };
        self.mem.put(key, value as u32)
    }

    // Only the one-word FIFO owned by log(). Its pointers and records live
    // in the real allocated registers, including the single unused slot.
    fn queue(&mut self, op: &str, key: &str) -> Result<()> {
        let (base, count) = self.fifo.as_ref().context("log FIFO not initialized")?;
        let head = offset(base, 1)?;
        let (i, o) = (self.mem.get(base), self.mem.get(&head));
        ensure!(i < *count && o < *count, "invalid event FIFO pointers");
        if op == "FIEX" {
            let next = (i + 1) % count;
            if next != o {
                self.mem
                    .put(&offset(base, 2 + i as i64)?, self.mem.get(key));
                self.mem.put(base, next);
            }
        } else {
            ensure!(i != o, "event FIFO empty");
            self.mem
                .put(key, self.mem.get(&offset(base, 2 + o as i64)?));
            self.mem.put(&head, (o + 1) % count);
        }
        Ok(())
    }
}
