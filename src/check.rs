//! Expression types, numeric footprints and instruction operand checks.

use crate::{catalog::*, memory::Memory, model::*};
use anyhow::{Result, bail, ensure};

pub fn literal(v: &Value, k: &str) -> Result<()> {
    if k == "float" {
        if let Some(n) = v.int() {
            ensure!(
                n as f32 as i64 == n,
                "{n} loses precision as float, use {n}.0 to accept rounding"
            );
        }
        let s = v.to_string();
        let s = s.trim_start_matches('-');
        let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
        let digits = format!("{whole}{frac}");
        let trimmed = digits.trim_start_matches('0');
        if !trimmed.is_empty() {
            // Compare the source decimal exactly at the normal float limits.
            let e = trimmed.len() as i64 - frac.len() as i64 - 1;
            let sig = trimmed.trim_end_matches('0');
            ensure!(
                e > -38 && e < 38
                    || e == -38 && sig >= "117549435"
                    || e == 38 && sig <= "340282346",
                "{v} outside normal float range"
            );
        }
        return Ok(());
    }

    let (lo, hi) = limits(k)?;
    ensure!(
        v.int().is_some_and(|n| (lo..=hi).contains(&n)),
        "expected {k} literal in {lo}..{hi}, got {v}"
    );
    Ok(())
}

pub fn limits(k: &str) -> Result<(i64, i64)> {
    Ok(match k {
        "word" => (0, 65535),
        "int" => (-32768, 32767),
        "dword" => (0, 4294967295),
        "long" => (-2147483648, 2147483647),
        _ => bail!("expected numeric type"),
    })
}

pub fn operator(op: &str, k: &str) -> Result<()> {
    ensure!(
        !matches!(op, "<<" | ">>") || k == "word",
        "shifts require word operands"
    );
    ensure!(
        !matches!(op, "&" | "|" | "^" | "~") || matches!(k, "word" | "dword"),
        "bitwise expressions require word or dword operands"
    );
    ensure!(op != "%" || k != "float", "float division has no remainder");
    Ok(())
}

pub fn require(e: &Expr, k: &str) -> Result<()> {
    if e.kind == k {
        return Ok(());
    }
    if e.kind == "literal" {
        if !mode(k).is_empty() {
            if k == "word"
                && let Some(n) = e.value.int()
                && n < 0
            {
                return literal(&Value::Int(-n), k);
            }
            return literal(&e.value, k);
        }
        if matches!(e.value, Value::Int(0 | 1)) {
            return Ok(());
        }
    }
    if e.kind == "number" && !mode(k).is_empty() {
        operator(&e.op, k)?;
        for a in &e.args {
            require(a, k)?
        }
        return Ok(());
    }
    bail!("expected {k}, got {}", e.text())
}

pub fn cast_source(e: &Expr) -> &'static str {
    if !mode(e.kind).is_empty() {
        return e.kind;
    }
    literal_kind(std::slice::from_ref(e))
}

fn literal_kind(args: &[Expr]) -> &'static str {
    let mut source = "word";
    let mut pending: Vec<_> = args.iter().collect();
    while let Some(a) = pending.pop() {
        if a.op == "literal" {
            match a.value {
                Value::Text(_) => return "float",
                Value::Int(n) if n < 0 => source = "long",
                Value::Int(n) if n > 65535 && source == "word" => source = "dword",
                _ => {}
            }
        }
        pending.extend(&a.args);
    }
    source
}

pub fn comparison(op: &str) -> bool {
    matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=")
}

// By lowering time both sides of a comparison have one common mode.
pub fn comparison_kind(args: &[Expr]) -> &'static str {
    args.iter()
        .map(|x| x.kind)
        .find(|k| !mode(k).is_empty())
        .unwrap_or_else(|| literal_kind(args))
}

pub fn cast(e: Expr, src: &str, dest: &'static str) -> Expr {
    Expr {
        value: Value::Text(src.into()),
        ..Expr::new(dest, dest, vec![e])
    }
}

// Only conversions that preserve every value of the source type are implicit.
fn widens(src: &str, dest: &str) -> bool {
    matches!(
        (src, dest),
        ("word", "dword" | "long" | "float") | ("int", "long" | "float")
    )
}

pub fn promote(e: Expr, dest: &'static str) -> Result<Expr> {
    let src = e.kind;
    if src != dest && !mode(src).is_empty() && !mode(dest).is_empty() {
        ensure!(
            widens(src, dest),
            "implicit {src} to {dest} conversion may lose range or precision, use {dest}(...) explicitly"
        );
        return Ok(cast(e, src, dest));
    }
    require(&e, dest)?;
    Ok(e)
}

fn common_kind(args: &[Expr; 2], cmp: bool) -> Result<&'static str> {
    let [a, b] = args;
    let (x, y) = (a.kind, b.kind);
    Ok(match (mode(x).is_empty(), mode(y).is_empty()) {
        (true, true) if !cmp => "number",
        (true, true) => literal_kind(args),
        (true, false) | (false, true) => {
            let (literal, typed) = if mode(x).is_empty() { (a, y) } else { (b, x) };
            if cast_source(literal) == "float" {
                "float"
            } else {
                typed
            }
        }
        _ if x == y || widens(y, x) => x,
        _ if widens(x, y) => y,
        _ if matches!((x, y), ("int", "word") | ("word", "int")) => "long",
        _ => bail!("no lossless common type for {x} and {y}, use an explicit cast"),
    })
}

pub fn binary(op: &str, a: Expr, mut b: Expr) -> Result<Expr> {
    let cmp = comparison(op);
    let bits = a.kind == "bit" || b.kind == "bit";
    if matches!(op, "&&" | "||") || cmp && bits {
        require(&a, "bit")?;
        require(&b, "bit")?;
        return Ok(Expr::new(op, "bit", vec![a, b]));
    }
    ensure!(!bits, "expected numeric operands");
    if matches!(op, "<<" | ">>") && b.kind == "number" {
        require(&b, "word")?;
        b = Expr::lit(index(&b)?);
    }
    let inputs = [a, b];
    let k = common_kind(&inputs, cmp)?;
    let [a, b] = inputs;
    let args = if k != "number" {
        operator(op, k)?;
        vec![promote(a, k)?, promote(b, k)?]
    } else {
        vec![a, b]
    };
    let b = &args[1];
    ensure!(
        !matches!(op, "/" | "%") || b.op != "literal" || !b.value.zero(),
        "division by zero"
    );
    ensure!(
        !matches!(op, "<<" | ">>") || matches!(b.value, Value::Int(0..=15)),
        "word shift must be a constant in 0..15"
    );
    Ok(Expr::new(op, if cmp { "bit" } else { k }, args))
}

pub fn index(e: &Expr) -> Result<i64> {
    let n = match &e.args[..] {
        [] => e
            .value
            .int()
            .ok_or_else(|| anyhow::anyhow!("expected integer index"))?,
        [a] => {
            if e.op == "~" {
                65535 ^ index(a)?
            } else {
                -index(a)?
            }
        }
        [a, b] => {
            let (a, b) = (index(a)?, index(b)?);
            match e.op.as_str() {
                "+" => a + b,
                "-" => a - b,
                "*" => a * b,
                "/" | "%" if b == 0 => bail!("division by zero in index"),
                "/" => a / b,
                "%" => a % b,
                "&" => a & b,
                "|" => a | b,
                "^" => a ^ b,
                "<<" => a << b,
                ">>" => a >> b,
                _ => bail!("invalid constant subscript"),
            }
        }
        _ => bail!("invalid constant subscript"),
    };
    literal(&Value::Int(n), "word")?;
    Ok(n)
}

pub fn word_call(
    memory: &mut Memory,
    op: &str,
    args: &[Value],
    d: &Device,
    mask: u8,
    count: i64,
) -> Result<()> {
    let k = d.kind();
    let m = mode(k);
    ensure!(
        !m.is_empty() && supported(op).contains(m),
        "unsupported {op} destination {d} ({k})"
    );
    if count != 0 || mask != 0 {
        ensure!(
            REPEAT.contains(&op) && mask != 0 && (1..=99).contains(&count),
            "{op} repeat needs [] on a register and a count of 1..99"
        )
    }

    if op == "XCHG" {
        ensure!(
            args[0].dev().is_some_and(Device::writable),
            "XCHG needs two writable D registers"
        )
    }
    if op == "RNDM" {
        ensure!(
            matches!(args, [Value::Int(a), Value::Int(b)] if *a >= 0 && a < b && *b <= 32767),
            "RNDM needs two increasing constants in 0..32767"
        )
    }
    if op == "SUM" {
        ensure!(
            args[0].dev().is_some() && matches!(args[1], Value::Int(1..=65535)),
            "invalid SUM source range"
        );
        args[0].span(words(m) * args[1].int().unwrap(), memory)?
    }
    for (i, v) in args.iter().chain([&Value::Dev(d.clone())]).enumerate() {
        if op == "SUM" && i == 1 {
            continue;
        }
        let advance = mask & (1 << i) != 0;
        if let Some(dev) = v.dev() {
            let size = if i == args.len() {
                result_words(op, m)
            } else {
                words(m)
            };
            if dev.bank == "A" && i == args.len() && size == 1 && !advance {
                continue;
            }
            ensure!(
                dev.bank == "D" && dev.kind() == k,
                "{op} expects {k} D registers"
            );
            if size > 1 || advance {
                dev.span(size * if advance { count } else { 1 }, memory)?
            }
        } else {
            ensure!(!advance, "only registers can advance");
            literal(v, k)?;
            ensure!(op != "DIV" || i != 1 || !v.zero(), "division by zero")
        }
    }
    Ok(())
}

pub fn transfer(
    memory: &mut Memory,
    op: &str,
    args: &[Value],
    mask: u8,
    count: i64,
) -> Result<String> {
    let Some(d) = args
        .last()
        .and_then(Value::dev)
        .filter(|d| d.bank == "D" && d.writable() && !mode(d.kind()).is_empty())
    else {
        bail!("{op} requires a writable D destination")
    };
    let mut m = mode(d.kind());

    if op == "CVDT" {
        let Some(src) = args[0]
            .dev()
            .filter(|s| s.bank == "D" && !mode(s.kind()).is_empty())
        else {
            bail!("CVDT requires a numeric D source")
        };
        ensure!(
            mask == 0 || (1..=99).contains(&count),
            "CVDT repeat must be 1..99"
        );
        if d.numeric.is_none() {
            m = "F"
        }
        let source = mode(src.kind());
        src.span(
            words(source) * if mask & 1 != 0 { count } else { 1 },
            memory,
        )?;
        d.span(words(m) * if mask & 2 != 0 { count } else { 1 }, memory)?;
        return Ok(format!("{source}TO{m}"));
    }

    let (n, sources) = if op == "NRS" {
        ensure!(
            args.len() == 3 && matches!(args[0], Value::Int(1..=65535)),
            "NRS requires a positive word count, a value and a destination"
        );
        (args[0].int().unwrap(), &args[1..2])
    } else {
        ensure!(
            (2..=7).contains(&args.len()),
            "NSET requires 1..6 values and a destination"
        );
        ((args.len() - 1) as i64, &args[..args.len() - 1])
    };
    d.span(n * words(m), memory)?;
    for v in sources {
        if let Some(s) = v.dev() {
            ensure!(
                s.bank == "D" && s.kind() == d.kind(),
                "{op} expects {} D registers",
                d.kind()
            );
            s.span(words(m), memory)?
        } else {
            literal(v, d.kind())?
        }
    }
    Ok(m.into())
}

pub fn compare(memory: &mut Memory, op: &str, args: &[Value], dest: &Device) -> Result<String> {
    ensure!(
        matches!(dest.bank.as_str(), "Q" | "M"),
        "{op} requires an M or Q output"
    );
    let k = args
        .iter()
        .find_map(Value::dev)
        .map_or("word", Device::kind);
    for v in args {
        if let Some(d) = v.dev() {
            ensure!(
                d.bank == "D" && !mode(k).is_empty() && d.kind() == k,
                "{op} expects matching numeric D registers"
            );
            d.span(words(mode(k)), memory)?
        } else {
            literal(v, k)?
        }
    }
    Ok(mode(k).into())
}

pub fn advanced(memory: &mut Memory, op: &str, f: &Form, args: &[Value]) -> Result<()> {
    for (k, v) in f.sig.chars().zip(args) {
        let dev = v.dev();
        let b = dev.map_or("", |d| &d.bank[..]);
        let writable = dev.is_some_and(Device::writable);
        let valid = match k {
            'x' => {
                matches!(
                    v,
                    Value::Text(t)
                        if (1..=1023).contains(&t.len())
                            && t.bytes().all(|b| (32..127).contains(&b))
                )
            }
            'k' => v.int().is_some(),
            'r' => matches!(b, "I" | "M"),
            'p' => matches!(b, "I" | "Q"),
            'q' => b == "Q",
            'm' => b == "M" && writable,
            'i' => b == "I",
            't' => b == "T",
            'b' => writable && matches!(b, "Q" | "M"),
            _ => {
                k == 's' && v.int().is_some()
                    || dev.is_some_and(|d| {
                        b == "D"
                            && (d.kind() == "word" || d.kind() == "float" && f.kind == "F")
                            && (k != 'D' || writable)
                    })
            }
        };
        ensure!(valid, "invalid {op} operand {v}");
    }

    let mut widths = if f.spans.is_empty() {
        vec![1; args.len()]
    } else {
        f.spans.to_vec()
    };
    let n = |i: usize| {
        args[i]
            .dev()
            .map_or_else(|| args[i].int().unwrap_or(0), |d| d.n)
    };
    let last = || n(args.len() - 1);
    let text = || args[0].to_string();
    let alnum = || text().bytes().all(|x| x.is_ascii_alphanumeric());

    match op {
        "MACRO" => {
            ensure!(
                alnum() && text().len() <= 24,
                "MACRO supports up to 24 alphanumeric characters"
            );
            widths[1] = (text().len() as i64 + 1) / 2
        }
        "CWRD" | "CWWT" => {
            widths[3] = 2;
            ensure!(
                !matches!(n(3), 7897 | 17497),
                "communication macro needs two adjacent completion relays"
            );
            ensure!(n(2) <= 55999, "remote register exceeds 55999")
        }
        "MSG" => ensure!(text().len() <= 24, "MSG supports one line of 24 characters"),
        "MOVC" => widths[1] = (text().len() as i64 + 2) / 2,
        "DLOG" | "TRACE" => ensure!(
            alnum() && text().len() <= 8,
            "expected 1..8 alphanumeric folder characters"
        ),
        "PIDST" => ensure!(
            n(1) <= 17494 && !(7895..10000).contains(&n(1)),
            "PIDST needs four consecutive control relays"
        ),
        "PIDA" | "PIDD" => {
            let end = n(2) + if op == "PIDA" { 10 } else { 30 };
            widths[2] = if op == "PIDA" { 16 } else { 32 };
            memory.align_relay(args[2].dev().unwrap());
            ensure!(
                n(2) % 10 == 0 && end <= 17490 && !(n(2) < 7900 && end >= 7900),
                "invalid {op} control relay range"
            );
            ensure!(
                op != "PIDD"
                    || args[0].dev().unwrap().slot != args[3].dev().unwrap().slot
                    || !(n(0) - 1..n(0) + 100).contains(&n(3)),
                "PIDD process variable overlaps its control registers"
            )
        }
        "LABEL" | "LJMP" | "DJNZ" => ensure!(last() <= 255, "label must be 0..255"),
        "SCRPT" => ensure!(
            args[0].int().is_none_or(|x| (1..=255).contains(&x)),
            "script ID must be 1..255"
        ),
        "HSCRF" | "FRQRF" => ensure!((1..=6).contains(&n(0)), "refresh group must be 1..6"),
        "XYFS" | "CVXTY" | "CVYTX" => {
            ensure!(n(0) <= 29, "invalid XY format number");
            ensure!(
                op != "XYFS" || n(1) < n(3),
                "XYFS needs increasing X values"
            )
        }
        "SCALE" => {
            widths[4] = 2;
            ensure!(
                !matches!(last(), 7897 | 17497),
                "SCALE needs two consecutive status relays"
            )
        }
        "DISP" => {
            widths[1] = 8;
            ensure!(
                !(args[1].dev().unwrap().bank == "Q" && n(1) > 2
                    || (7891..8000).contains(&n(1))
                    || n(1) > 17490),
                "DISP needs eight consecutive outputs"
            )
        }
        "DGRD" => ensure!(
            n(0) <= 12 && n(1) <= 6,
            "DGRD needs four consecutive inputs and outputs"
        ),
        "DI" | "EI" => ensure!(
            matches!(n(0), 1 | 2),
            "only interrupt group 1 or 2 supported"
        ),
        "ROTL" | "ROTR" | "BCDLS" => ensure!(
            (1..=if op == "BCDLS" { 7 } else { 15 }).contains(&n(1)),
            "invalid {op} distance"
        ),
        "FIFOF" => {
            ensure!(
                (1..=255).contains(&n(0)) && (2..=255).contains(&n(1)),
                "invalid FIFO size or record count"
            );
            ensure!(
                n(3) <= 17495 && !(7896..10000).contains(&n(3)),
                "FIFO needs three consecutive status bits"
            );
            widths[3] = 3;
            widths[2] = n(0) * n(1) + 2
        }
        "BMOV" => widths = vec![n(1), 1, n(1)],
        "WSFT" => {
            ensure!(n(1) > 0, "WSFT requires a positive block count");
            widths[2] = n(1) + 1
        }
        "NDSRC" => widths = vec![1, n(2), 1, 2],
        "HTOA" | "ATOH" | "BTOA" | "ATOB" => {
            ensure!(
                (1..=if op.contains('H') { 4 } else { 5 }).contains(&n(1)),
                "invalid {op} digit count"
            );
            widths[if op.starts_with('A') { 0 } else { 2 }] = n(1)
        }
        "SFTL" | "SFTR" => {
            ensure!(
                n(1) <= 1 && (1..=n(2).min(15)).contains(&n(3)),
                "invalid shift fill, length or distance"
            );
            widths[0] = (n(2) + 15) / 16
        }
        "BCNT" | "ENCO" => {
            ensure!((1..=256).contains(&n(1)), "{op} count must be 1..256");
            widths[0] = (n(1) + 15) / 16
        }
        _ if !op.ends_with("ST")
            && ["PULS", "PWM", "RAMP", "ZRN", "ARAMP", "JOG"]
                .iter()
                .any(|s| op.starts_with(s)) =>
        {
            *widths.last_mut().unwrap() = 8;
            memory.align_relay(args.last().unwrap().dev().unwrap());
            ensure!(last() % 10 == 0, "motion status must start at Mxxx0")
        }
        _ => {}
    }

    for (v, w) in args.iter().zip(widths) {
        v.span(w, memory)?
    }
    Ok(())
}
