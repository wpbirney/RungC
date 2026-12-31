//! Editable ladder networks shared by the listing and project backends.

use crate::catalog::*;
use indexmap::IndexMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Test {
    Contact(String, bool), // normally closed when true
    Parallel(Vec<Vec<Test>>),
    Inputs(Vec<Test>),
    Edge(String),
    Compare(String, String, String, String),
    Preset(String, String, String),
}

use Test::*;

impl Test {
    pub fn width(&self) -> usize {
        match self {
            Parallel(p) => p.iter().map(Vec::len).max().unwrap_or(1),
            Inputs(p) => p.len().max(1),
            Compare(..) | Preset(..) => 2,
            _ => 1,
        }
    }

    pub fn inverse(&self) -> Self {
        match self {
            Contact(a, n) => Contact(a.clone(), !*n),
            Compare(op, a, b, m) => Compare(
                match op.as_str() {
                    "LC=" => "LC<>",
                    "LC<>" => "LC=",
                    "LC>" => "LC<=",
                    "LC<=" => "LC>",
                    "LC<" => "LC>=",
                    "LC>=" => "LC<",
                    _ => unreachable!(),
                }
                .into(),
                a.clone(),
                b.clone(),
                m.clone(),
            ),
            _ => unreachable!("complex tests must be captured before inversion"),
        }
    }

    pub fn rename(&mut self, old: &str, new: &str) {
        match self {
            Contact(a, _) if a == old => *a = new.into(),
            Inputs(v) => {
                for t in v {
                    t.rename(old, new)
                }
            }
            Parallel(v) => {
                for t in v.iter_mut().flatten() {
                    t.rename(old, new)
                }
            }
            _ => {}
        }
    }

    fn contact_line(&self, op: &str) -> String {
        let Contact(a, n) = self else { unreachable!() };
        format!("{op}{} {a}", if *n { "N" } else { "" })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Network {
    pub line: usize,
    pub file: Option<std::sync::Arc<std::path::Path>>,
    pub tests: Vec<Test>,
    pub op: String,
    pub args: Vec<String>,
    pub paths: Vec<(Vec<Test>, String, String)>,
    pub instance: u8,
    pub mode: String,
    pub repeat: i64,
    pub mask: u8,
    pub comment: String,
}

impl Network {
    pub(crate) fn location(&self) -> crate::include::Location {
        crate::include::Location {
            file: self.file.clone(),
            number: self.line,
        }
    }

    pub fn listing(&self) -> Vec<String> {
        let mut out = vec![];
        for (i, t) in self.tests.iter().enumerate() {
            match t {
                Inputs(cs) => out.extend(cs.iter().map(|c| c.contact_line("LOD"))),
                Edge(op) => out.push(op.clone()),
                Contact(..) => out.push(t.contact_line(if i == 0 { "LOD" } else { "AND" })),
                Preset(op, a, b) => out.push(format!("{op} {a} {b}")),
                Compare(op, a, b, m) => {
                    out.push(format!("{op}({m}) {a} {b}"));
                    if i > 0 {
                        out.push("ANDLOD".into())
                    }
                }
                Parallel(paths) => {
                    for (j, path) in paths.iter().enumerate() {
                        if j > 0 && path.len() == 1 {
                            out.push(path[0].contact_line("OR"))
                        } else {
                            for (k, c) in path.iter().enumerate() {
                                out.push(c.contact_line(if k == 0 { "LOD" } else { "AND" }))
                            }
                            if j > 0 {
                                out.push("ORLOD".into())
                            }
                        }
                    }
                    if i > 0 {
                        out.push("ANDLOD".into())
                    }
                }
            }
        }
        let op = self.op.as_str();
        if op == "fork" {
            for (i, (path, action, addr)) in self.paths.iter().enumerate() {
                out.push(
                    if i == 0 {
                        "BPS"
                    } else if i + 1 == self.paths.len() {
                        "BPP"
                    } else {
                        "BRD"
                    }
                    .into(),
                );
                out.extend(path.iter().map(|c| c.contact_line("AND")));
                out.push(format!("{action} {addr}"))
            }
            return out;
        }
        let f = form(op);
        let k = if TYPED.contains(&op) || arity(op) > 0 {
            &self.mode[..]
        } else {
            f.as_ref().map_or("", |f| f.kind)
        };
        let mut args = self.args.clone();
        if matches!(op, "FIFOF" | "FIEX" | "FOEX") && self.instance != 0 {
            args.insert(0, format!("#{}", self.instance));
        }
        if self.repeat != 0 {
            for (i, v) in args.iter_mut().enumerate() {
                if self.mask & (1 << i) != 0 {
                    v.push_str("[]")
                }
            }
            args.push(self.repeat.to_string())
        }
        if f.is_some_and(|f| f.sig.starts_with('x')) {
            args[0] = format!("\"{}\"", args[0])
        }
        let name = if op == "CVDT" {
            format!("CVDT {k}")
        } else if k.is_empty() {
            op.into()
        } else {
            format!("{op}({k})")
        };
        args.insert(0, name);
        out.push(args.join(" "));
        out
    }
}

pub struct Variable {
    pub address: String,
    pub kind: &'static str,
    pub length: Option<i64>,
}

#[derive(Default)]
pub struct Program {
    pub variables: IndexMap<String, Variable>,
    pub sections: IndexMap<String, Vec<Network>>,
    pub tags: IndexMap<String, String>,
    pub memory_map: String,
    pub events: std::collections::BTreeMap<u16, String>,
}

impl Program {
    pub fn listing(&self) -> String {
        let mut parts = vec![];
        for (title, rs) in &self.sections {
            if self.sections.len() > 1 {
                parts.push(format!("// {title}"))
            }
            for r in rs {
                parts.push(
                    r.comment
                        .lines()
                        .map(|l| format!("// {l}"))
                        .chain(r.listing())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            }
        }
        parts.join("\n\n") + "\n"
    }

    pub fn networks(&self) -> impl Iterator<Item = &Network> {
        self.sections.values().flatten()
    }

    pub fn links(&self) -> (bool, bool) {
        (
            self.networks()
                .any(|r| matches!(r.op.as_str(), "TXD" | "RXD" | "CWRD" | "CWWT")),
            self.networks()
                .any(|r| matches!(r.op.as_str(), "ETXD" | "ERXD")),
        )
    }
}
