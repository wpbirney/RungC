//! WindLDR 9.5 drawing records. Conversion supplies the compiled offsets,
//! mnemonic cache and state IDs, which are absent in editable projects.

use crate::{
    catalog::*,
    ladder::{Network, Test, Test::*},
};
use anyhow::{Result, bail, ensure};
use std::collections::HashMap;

type Bytes = Vec<u8>;

trait Fields {
    fn u32(&mut self, n: usize);

    fn u16(&mut self, n: usize);

    fn ints(&mut self, v: &[usize]);

    fn text(&mut self, s: &str);

    fn field(&mut self, s: &str);

    fn strings(&mut self, s: &[String]);
}

impl Fields for Bytes {
    fn u32(&mut self, n: usize) {
        self.extend((n as u32).to_le_bytes())
    }

    fn u16(&mut self, n: usize) {
        self.extend((n as u16).to_le_bytes())
    }

    fn ints(&mut self, v: &[usize]) {
        for &n in v {
            self.u32(n)
        }
    }

    fn text(&mut self, s: &str) {
        self.u32(s.len());
        self.extend(s.as_bytes())
    }

    fn field(&mut self, s: &str) {
        self.text(&padded(s))
    }

    fn strings(&mut self, s: &[String]) {
        self.u32(s.len());
        for v in s {
            self.field(v)
        }
    }
}

macro_rules! values {
    ($($v:expr),* $(,)?) => { [$(($v).to_string()),*] };
}

macro_rules! fields {
    ($($v:expr),* $(,)?) => { Vec::from(values![$($v),*]) };
}

pub fn padded(s: &str) -> String {
    if let Some(d) = s.strip_prefix('D').and_then(|s| s.strip_suffix(":P15")) {
        return format!("D{d:0>4}:P15");
    }
    if s == "P15" {
        return s.into();
    }
    if let Some(d) = s.strip_prefix("TC") {
        return format!("TC{d:0>4}");
    }
    if let Some(d) = s.strip_prefix("CC") {
        return format!("CC{d:0>3}");
    }
    if s.len() > 1
        && s.as_bytes()[0].is_ascii_alphabetic()
        && s[1..].bytes().all(|b| b.is_ascii_digit())
    {
        let width = if s.starts_with(['C', 'R']) { 3 } else { 4 };
        return format!("{}{:0>width$}", &s[..1], &s[1..]);
    }
    s.into()
}

fn cell(id: u32, x: usize, end: usize, y: usize, height: usize) -> Bytes {
    let mut data = Vec::with_capacity(24);
    data.extend(id.to_le_bytes());
    for k in [x, y, end, y + height] {
        data.u16(k)
    }
    data
}

fn element(id: u32, x: usize, end: usize, args: &[String]) -> Bytes {
    let mut b = cell(id, x, end, 0, 0);
    for v in args {
        b.field(v)
    }
    b
}

fn block(id: u32, x: usize, end: usize, args: &[String], ty: u8, mask: u8) -> Bytes {
    let mut b = cell(id, x, end, 0, 0);
    b.u32(1);
    b.strings(args);
    b.extend([ty, mask]);
    b
}

#[derive(Default)]
pub struct Drawing {
    pub converted: bool,
    edge: usize,
    ids: HashMap<String, usize>,
}

impl Drawing {
    pub fn converted() -> Self {
        Self {
            converted: true,
            ..Self::default()
        }
    }

    fn advanced(&mut self, r: &Network, f: &Form, start: usize) -> Result<Bytes> {
        let a = &r.args;

        let op = r.op.as_str();
        let mut b = cell(f.id, start, 9, 0, 0);
        if op != "JOG" {
            b.u32(1)
        }
        match op {
            "MSG" => {
                let n = a[0].len();
                b.strings(&values!["", "0"]);
                b.ints(&[1, 0, 8, n, 0, 0, n - 1, 0]);
                b.push(0);
                b.text(&a[0]);
                return Ok(b);
            }
            "MOVC" => {
                b.u32(4);
                b.field("0");
                b.text(&a[0]);
                b.field(&a[1]);
                b.field(&(a[0].len() + 1).to_string());
                return Ok(b);
            }
            "DLOG" | "TRACE" => {
                b.u32(7);
                b.field("");
                b.text(&a[0]);
                for v in [&a[2][..], &a[3], "1", &a[1], "DECW", "1"] {
                    b.field(v)
                }
                b.u16(4096);
                b.u32(0);
                return Ok(b);
            }
            _ => {}
        }

        let reg = |i: usize| a[i][1..].parse::<usize>();
        let mut fields = fields![f.option];
        fields.extend_from_slice(a);
        match op {
            "LABEL" | "HSCRF" | "FRQRF" => fields = a.clone(),
            "FIFOF" | "FIEX" | "FOEX" => fields[0] = r.instance.to_string(),
            "ENCO" => fields = fields![a[1], a[0], a[2]],
            "TCCST" => *fields.last_mut().unwrap() = format!("TC{}", &a[1][1..]),
            "DISP" => fields.push("L   L".into()),
            "WEEK" | "YEAR" => fields.insert(3, "1".into()),
            "PIDA" => fields.push(format!("D{}", reg(0)? + 7)),
            "PIDD" => {
                let base = reg(0)?;
                fields = fields![
                    r.instance,
                    a[0],
                    a[1],
                    a[2],
                    format!("D{}", base + 2),
                    a[0],
                    format!("D{}", base + 16),
                    a[3],
                    ""
                ]
            }
            "TXD" | "RXD" | "ETXD" | "ERXD" => fields = fields![1, 1, a[1], a[2]],
            "CWRD" | "CWWT" => fields = fields![1, a[0], a[1], 1, a[2], a[3], a[4]],
            "MACRO" => {
                fields = fields![
                    "",
                    a[0].len(),
                    a[1],
                    format!("D{}", reg(1)? + (a[0].len() - 1) / 2)
                ]
            }
            _ => {}
        }
        if f.repeat {
            fields.push(String::new())
        }
        b.strings(&fields);
        match op {
            "JOG" => {
                b.push(0);
                b.strings(&values![0, 100, 100, 100, 100, 0, 0, "", ""])
            }
            "PIDD" | "PIDA" | "WEEK" | "YEAR" => {
                let mut extra = settings(op).to_vec();
                if op == "PIDD" {
                    extra[6] = r.instance
                }
                b.extend(extra)
            }
            _ if op.starts_with("ARAMP") => {
                b.ints(&[0, 0, 1, 1, 1, 1, 1, 100, 100, 100000000, 0, 0, 1])
            }
            "FLWA" => b.strings(&values!["", 0, "0.1", 1]),
            "FLWP" => b.strings(&values![0, 0, 5, "0.01", 1]),
            _ => {
                b.u16(data_type(f.kind) as usize);
                let defaults = initial(f.id);
                if !defaults.is_empty() {
                    b.u32(1);
                    b.strings(
                        &defaults
                            .split_whitespace()
                            .map(str::to_owned)
                            .collect::<Vec<_>>(),
                    )
                } else {
                    match op {
                        "CWRD" | "CWWT" => b.u32((op == "CWWT") as usize),
                        "MACRO" => {
                            b.u32(1);
                            b.strings(&values![format!("\"{}\"", a[0])])
                        }
                        "TXD" | "RXD" | "ETXD" | "ERXD" => {
                            b.u32(1);
                            b.strings(&values![format!("<D{:04} -1 01>", reg(0)?)])
                        }
                        "AVRG" | "DGRD" | "DISP" | "PID" => {
                            b.u32(1);
                            if self.converted && op != "AVRG" {
                                let id = self.ids.entry(op.into()).or_default();
                                b.strings(&values![id]);
                                *id += 1
                            } else {
                                b.u32(0)
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(b)
    }

    pub fn cells(&mut self, r: &Network) -> Result<(Bytes, usize, usize)> {
        let mut height = 1;
        for t in &r.tests {
            match t {
                Parallel(p) => height = height.max(p.len()),
                Inputs(p) => height = height.max(p.len()),
                _ => {}
            }
        }
        if !r.paths.is_empty() {
            height = r.paths.len()
        }

        let mut cells = vec![cell(1036, 0, 0, 0, height)];
        let mut lower = vec![];
        let mut x = 0;
        for t in &r.tests {
            match t {
                Contact(..) => {
                    cells.push(contact_cell(t, x, 0));
                    x += 1
                }
                Inputs(cs) => {
                    for (y, c) in cs.iter().enumerate() {
                        let row = if y == 0 { &mut cells } else { &mut lower };
                        row.push(contact_cell(c, 0, y))
                    }
                    x = 1
                }
                Edge(op) => {
                    let mut b = cell(if op == "SOTU" { 1012 } else { 1013 }, x, x + 1, 0, 0);
                    b.ints(&[1, self.converted as usize]);
                    if self.converted {
                        b.field(&self.edge.to_string());
                        self.edge += 1
                    }
                    cells.push(b);
                    x += 1
                }
                Parallel(paths) => {
                    let end = x + paths.iter().map(Vec::len).max().unwrap_or(0);
                    if x > 0 {
                        cells.push(cell(1035, x, x, 0, height - 1))
                    }
                    for (y, p) in paths.iter().enumerate() {
                        let row = if y == 0 { &mut cells } else { &mut lower };
                        wires(row, p, x, end, y)
                    }
                    x = end;
                    cells.push(cell(1035, x, x, 0, height - 1))
                }
                Preset(op, a, b) => {
                    let first = if op.starts_with("CC") {
                        format!("C{a}")
                    } else {
                        a.clone()
                    };
                    cells.push(element(
                        crate::catalog::element(op),
                        x,
                        x + 1,
                        &values![first, b],
                    ));
                    x += 1
                }
                Compare(op, a, b, m) => {
                    cells.push(block(
                        crate::catalog::element(op),
                        x,
                        x + 2,
                        &values![a, b],
                        data_type(m),
                        0,
                    ));
                    x += 2
                }
            }
        }

        let op = r.op.as_str();
        let a = &r.args;
        let id = crate::catalog::element(op);
        let rep = if r.repeat == 0 {
            String::new()
        } else {
            r.repeat.to_string()
        };

        let (start, output) = match op {
            "UMACRO" => (
                6,
                block(
                    1500,
                    6,
                    9,
                    &values!["", 10000 + a[0].parse::<usize>()?, a[1]],
                    0,
                    0,
                ),
            ),
            "LCAL" => (
                LCAL_START,
                block(1130, LCAL_START, 9, &values!["", a[0]], 0, 0),
            ),
            "fork" => {
                cells.push(cell(1035, x, x, 0, height - 1));
                for (y, (p, action, addr)) in r.paths.iter().enumerate() {
                    let row = if y == 0 { &mut cells } else { &mut lower };
                    wires(row, p, x, 8, y);
                    let mut c = cell(crate::catalog::element(action), 8, 9, y, 0);
                    c.field(addr);
                    row.push(c)
                }
                (x, vec![])
            }
            _ if COUNTERS.contains(&op) => {
                let mut out = cell(id, x, x, 0, 1);
                if height == 3 {
                    out.u16(x);
                    out.u16(2)
                }
                out.u32(x + 1);
                for v in a {
                    out.field(v)
                }
                (x, out)
            }
            _ if TIMERS.contains(&op) => (x, element(id, x, x + 1, a)),
            _ if COILS.contains(&op)
                || matches!(op, "MCS" | "MCR" | "JMP" | "JEND" | "NOP" | "COMRF") =>
            {
                (8, element(id, 8, 9, a))
            }
            _ if form(op).is_some() => {
                let f = form(op).unwrap();
                let start = 9 - f.width(a.len());
                let out = if TYPED.contains(&op) {
                    let mut fields = vec![if op == "CVDT" {
                        r.mode.clone()
                    } else {
                        String::new()
                    }];
                    fields.extend_from_slice(a);
                    if f.repeat {
                        fields.push(rep)
                    }
                    block(f.id, start, 9, &fields, data_type(&r.mode[..1]), r.mask)
                } else {
                    self.advanced(r, &f, start)?
                };
                (start, out)
            }
            _ if arity(op) > 0 => {
                let mut fields = fields![if op == "SUM" { "ADD" } else { "" }];
                fields.extend_from_slice(a);
                if REPEAT.contains(&op) {
                    fields.push(rep)
                }
                let start = 9 - fields.len();
                (
                    start,
                    block(id, start, 9, &fields, data_type(&r.mode), r.mask),
                )
            }
            _ => bail!("{}: unsupported block {op}", r.location()),
        };
        ensure!(
            x <= start && x < 9,
            "{}: rung exceeds nine columns",
            r.location()
        );
        wires(&mut cells, &[], x, start, 0);
        if !output.is_empty() {
            cells.push(output)
        }
        cells.push(cell(1037, 9, 9, 0, height));
        cells.extend(lower);
        Ok((cells.concat(), height, cells.len()))
    }
}

fn contact_cell(t: &Test, x: usize, y: usize) -> Bytes {
    let Contact(a, n) = t else { unreachable!() };
    let mut b = cell(if *n { 1002 } else { 1001 }, x, x + 1, y, 0);
    b.field(a);
    b
}

fn wires(cells: &mut Vec<Bytes>, path: &[Test], x: usize, end: usize, y: usize) {
    for (k, t) in path.iter().enumerate() {
        cells.push(contact_cell(t, x + k, y))
    }
    for k in x + path.len()..end {
        cells.push(cell(1016, k, k + 1, y, 0))
    }
}

pub fn comment(s: &str) -> Bytes {
    let mut b = vec![];
    if s.is_empty() {
        b.u32(0)
    } else {
        let text = s
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
            .replace('\n', "\r\n");
        b.text(&format!("<KEY CLR=\"#000000\" >{text}</KEY>"))
    }
    b
}

pub fn subroutine(header: &[u8], title: &str, rs: &[Network]) -> Result<Bytes> {
    ensure!((1..=65535).contains(&rs.len()), "invalid ladder rung count");
    let mut b = vec![];
    if let Some(name) = title.strip_prefix("macro ") {
        b.extend(&header[..39]);
        b.u32(3);
        b.extend(&header[43..73]);
        b.ints(&[1, 6]);
        b.extend([0; 25]);
        b.extend(&header[93..119]);
        b.text(name);
    } else {
        b.extend(&header[..119]);
        b.push(title.len() as u8);
        b.extend(title.as_bytes())
    }
    b.u32(rs.len());
    let (mut line, mut pixel) = (1, 0);

    let mut drawing = Drawing::default();
    for (i, r) in rs.iter().enumerate() {
        let (cells, height, count) = drawing.cells(r)?;
        let lines = r.comment.lines().count();
        ensure!(lines <= 65535, "too many lines in rung comment");
        b.extend(comment(&r.comment));
        b.u16(i + 1);
        b.ints(&[line, pixel]);
        b.push(4);
        b.u32(0);
        b.u16(lines);
        b.u16(8);
        b.u32(count);
        b.extend(cells);
        line += height;
        pixel += height * 68 + 17 + 17 * lines
    }

    b.ints(&[1018, pixel]);
    Ok(b)
}
