use crate::{catalog::*, memory::Memory};
use anyhow::{Result, bail, ensure};
use regex::Regex;
use std::{fmt, sync::LazyLock};

#[derive(Clone, Copy, Default)]
pub enum Cpu {
    C16,
    #[default]
    C24,
    C40,
    D16,
    D32,
}

#[derive(Clone, Copy, Default)]
pub struct Target {
    pub cpu: Cpu,
    pub expansion: bool,
}

static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(TC|TP|CC|CP|[IQMDRTC])([0-9]{1,6})(?:\.([0-9]{1,2}))?$").unwrap()
});

pub fn address(name: &str) -> bool {
    ADDRESS.is_match(&name.to_ascii_uppercase())
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Device {
    pub bank: String,
    pub n: i64,
    pub bit: Option<i64>,
    pub numeric: Option<&'static str>,
    pub remaining: Option<i64>,
    pub index: Option<Box<Expr>>,
    pub internal: bool,
    pub slot: Option<usize>,
}

impl Device {
    pub fn new(bank: &str, n: i64) -> Self {
        Self {
            bank: bank.into(),
            n,
            ..Self::default()
        }
    }

    pub fn parse(name: &str, target: Target) -> Result<Self> {
        let upper = name.to_ascii_uppercase();
        let Some(m) = ADDRESS.captures(&upper) else {
            bail!("unknown name or device '{name}'")
        };
        let bank = &m[1];
        let n = m[2].parse::<i64>()?;
        let bit = m.get(3).map(|v| v.as_str().parse::<i64>().unwrap());
        ensure!(
            !matches!(bank, "I" | "Q" | "M") || n % 10 <= 7,
            "{name} must end in 0..7"
        );
        ensure!(
            bit.is_none_or(|v| bank == "D" && v <= 15),
            "invalid bit selector in {name}"
        );
        use Cpu::*;
        let (cpu, i, q, plus) = match target.cpu {
            C16 => ("C16", 10, 6, false),
            C24 => ("C24", 15, 11, false),
            C40 => ("C40", 27, 17, false),
            D16 => ("D16", 7, 7, true),
            D32 => ("D32", 17, 17, true),
        };
        let valid = match bank {
            "I" | "Q" => {
                n <= if bank == "I" { i } else { q }
                    || target.expansion
                        && ((30..=if cpu == "C16" { 507 } else { 627 }).contains(&n)
                            || (630..=if plus {
                                643
                            } else if cpu == "C40" {
                                637
                            } else {
                                633
                            })
                                .contains(&n)
                            || plus && (1000..=10597).contains(&n) && n % 1000 <= 597)
            }
            "M" => {
                if plus {
                    n <= 21247
                } else {
                    n <= 8317 || (10000..=17497).contains(&n)
                }
            }
            "D" => {
                n <= if plus { 8899 } else { 8499 }
                    || (10000..=if plus { 61999 } else { 55999 }).contains(&n)
                    || plus && (70000..=269999).contains(&n)
            }
            "T" | "TP" | "TC" => n <= if plus { 1999 } else { 1023 },
            "R" => n <= 255,
            _ => n <= 511,
        };
        ensure!(
            valid,
            "{name} outside FC6A-{cpu} range{}",
            if matches!(bank, "I" | "Q") && !target.expansion {
                " (expansion disabled)"
            } else {
                ""
            }
        );
        Ok(Self {
            bit,
            ..Self::new(bank, n)
        })
    }

    pub fn kind(&self) -> &'static str {
        self.numeric.unwrap_or(
            if self.bit.is_some() || matches!(self.bank.as_str(), "I" | "Q" | "M" | "R" | "T" | "C")
            {
                "bit"
            } else {
                "word"
            },
        )
    }

    pub fn writable(&self) -> bool {
        // An unbound register's n is a word offset, not a PLC address.
        // Memory::layout places the whole slot in writable user memory.
        if self.slot.is_some() {
            return true;
        }
        match self.bank.as_str() {
            "M" => !(8000..10000).contains(&self.n),
            "D" => !(8000..=8499).contains(&self.n),
            "Q" | "R" | "A" => true,
            _ => false,
        }
    }

    pub fn bind(&mut self, bases: &[i64]) {
        if let Some(slot) = self.slot.take() {
            self.n += bases[slot];
        }
    }

    pub fn span(&self, size: i64, memory: &mut Memory) -> Result<()> {
        // Local bits and bit parameters each own just one scratch relay.
        // Only a global can grow to accommodate a wider instruction result.
        ensure!(
            !(self.internal && self.bank == "M" && size > 1),
            "a local bit cannot provide {size} consecutive relays, use a global bit"
        );
        memory.reserve(self, size);
        if self.bank != "D" {
            return Ok(());
        }
        if let Some(rem) = self.remaining {
            ensure!(
                size <= rem,
                "{size} words at {self} exceed array bounds ({rem} available)"
            )
        }
        ensure!(
            size >= 1
                && (self.slot.is_some()
                    || self.internal
                    || self.n + size <= 7900
                    || self.n >= 10000 && self.n + size <= 56000),
            "unsupported D register range at {self} for {size} words"
        );
        Ok(())
    }
}

impl fmt::Display for Device {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{}", self.bank, self.n)?;
        if let Some(b) = self.bit {
            write!(f, ".{b}")?
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Value {
    Dev(Device),
    Int(i64),
    Text(String),
    #[default]
    None,
}

impl Value {
    pub fn dev(&self) -> Option<&Device> {
        if let Self::Dev(d) = self {
            Some(d)
        } else {
            None
        }
    }

    pub fn int(&self) -> Option<i64> {
        if let Self::Int(n) = self {
            Some(*n)
        } else {
            None
        }
    }

    pub fn span(&self, n: i64, memory: &mut Memory) -> Result<()> {
        if let Some(d) = self.dev() {
            d.span(n, memory)?
        }
        Ok(())
    }

    pub fn zero(&self) -> bool {
        match self {
            Self::Int(0) => true,
            Self::Text(v) => v.chars().all(|c| matches!(c, '0' | '.' | '-')),
            _ => false,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Dev(d) => d.fmt(f),
            Self::Int(v) => v.fmt(f),
            Self::Text(t) => t.fmt(f),
            Self::None => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Function {
    pub name: String,
    pub index: usize,
    pub depth: usize,
    pub params: Vec<Device>,
    pub result: Option<Device>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Expr {
    pub op: String,
    pub kind: &'static str,
    pub args: Vec<Expr>,
    pub value: Value,
    pub function: Option<Box<Function>>,
}

impl Expr {
    pub fn new(op: &str, kind: &'static str, args: Vec<Self>) -> Self {
        Self {
            op: op.into(),
            kind,
            args,
            ..Self::default()
        }
    }

    pub fn from_value(value: Value) -> Self {
        let (op, kind) = if let Some(d) = value.dev() {
            ("device", d.kind())
        } else {
            ("literal", "literal")
        };
        Self {
            value,
            ..Self::new(op, kind, vec![])
        }
    }

    pub fn lit(n: i64) -> Self {
        Self::from_value(Value::Int(n))
    }

    pub fn text(&self) -> String {
        let a: Vec<_> = self.args.iter().map(Self::text).collect();
        let op = &self.op;
        match op.as_str() {
            "literal" => self.value.to_string(),
            "device" => format!("[{}]", self.value),
            "call" => format!("{}(...)", self.function.as_ref().unwrap().name),
            _ if !math(op).is_empty() || !mode(op).is_empty() => format!("{op}({})", a.join(", ")),
            _ if a.len() == 1 => format!("({op}{})", a[0]),
            _ => format!("({})", a.join(&format!(" {op} "))),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Stmt {
    pub line: crate::include::Location,
    pub op: String,
    pub dest: Device,
    pub expr: Expr,
    pub body: Vec<Stmt>,
    pub other: Vec<Stmt>,
    pub args: Vec<Value>,
    pub repeat: i64,
    pub mask: u8,
    pub mode: String,
    pub comment: String,
}

impl Stmt {
    pub fn new(line: crate::include::Location, op: &str) -> Self {
        Self {
            line,
            op: op.into(),
            mode: "W".into(),
            ..Self::default()
        }
    }

    pub fn bit_write(&self) -> bool {
        self.op == "=" && self.dest.kind() == "bit"
    }
}

pub fn words(m: &str) -> i64 {
    if matches!(m, "D" | "L" | "F") { 2 } else { 1 }
}

pub fn result_words(op: &str, m: &str) -> i64 {
    match op {
        "MUL" | "SUM" => 2,
        "DIV" if m != "F" => 2 * words(m),
        _ => words(m),
    }
}

#[derive(Default, Clone)]
pub struct Storage {
    pub bits: i64,
    pub regs: i64,
    pub peak_bits: i64,
    pub peak_regs: i64,
}

impl Storage {
    pub fn alloc(&mut self, k: &'static str) -> Result<Device> {
        let mut d = if k == "bit" {
            ensure!(self.bits < 80, "out of internal relays for locals");
            let n = self.bits;
            self.bits += 1;
            self.peak_bits = self.bits.max(self.peak_bits);
            Device::new("M", 7900 + n / 8 * 10 + n % 8)
        } else {
            let w = words(mode(k));
            ensure!(self.regs + w <= 100, "out of data registers for locals");
            let n = 7900 + self.regs;
            self.regs += w;
            self.peak_regs = self.regs.max(self.peak_regs);
            Device {
                numeric: Some(k),
                remaining: Some(w),
                ..Device::new("D", n)
            }
        };
        d.internal = true;
        Ok(d)
    }

    pub fn next(&mut self) {
        self.bits = self.peak_bits;
        self.regs = self.peak_regs
    }
}

#[test]
fn addresses() {
    for name in ["I15", "Q11", "M17497", "T1023", "C511", "D55999.15"] {
        assert_eq!(
            Device::parse(name, Target::default()).unwrap().to_string(),
            name
        );
    }
    for name in [
        "I8", "I16", "Q12", "Q19", "M19", "M17500", "T1024", "D56000", "I30",
    ] {
        assert!(Device::parse(name, Target::default()).is_err());
    }
}
