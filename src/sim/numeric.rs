//! Execute the same typed operands and result footprints as the project writer.
use super::memory::{Memory, kind, normal, offset};
use crate::{
    catalog::form,
    check::limits,
    fold,
    ladder::Network,
    model::{result_words, words},
};
use anyhow::{Result, bail, ensure};

pub(super) fn supports(r: &Network) -> bool {
    match r.op.as_str() {
        "MOV" | "MOVN" | "ADD" | "SUB" | "MUL" | "DIV" | "INC" | "DEC" | "ANDW" | "ORW"
        | "XORW" | "XCHG" | "CVDT" | "NSET" | "NRS" | "CMP=" | "CMP<>" | "CMP<" | "CMP>"
        | "CMP<=" | "CMP>=" => true,
        "SFTL" | "SFTR" => {
            r.args[1] == "0" && r.args[2] == "16" && r.args[3].parse::<u32>().is_ok_and(|n| n < 16)
        }
        "ROOT" => r.mode == "F",
        "POW" | "RAD" | "DEG" | "SIN" | "COS" | "TAN" | "ASIN" | "ACOS" | "ATAN" | "LOG10"
        | "LOGE" | "EXP" => true,
        _ => false,
    }
}

pub(super) fn compare(op: &str, a: f64, b: f64) -> bool {
    match op {
        "=" => a == b,
        "<>" => a != b,
        ">" => a > b,
        "<" => a < b,
        ">=" => a >= b,
        "<=" => a <= b,
        _ => unreachable!(),
    }
}

pub(super) fn execute(mem: &mut Memory, r: &Network) -> Result<()> {
    let op = r.op.as_str();
    let mode = if form(op).is_some_and(|f| f.kind == "F") {
        "F"
    } else {
        &r.mode
    };
    let (src, dest) = mode.split_once("TO").unwrap_or((mode, mode));
    for i in 0..r.repeat.max(1) {
        if i == 0 {
            once(mem, op, &r.args, src, dest)?;
        } else {
            let mut args = r.args.clone();
            let last = args.len() - 1;
            for (j, a) in args.iter_mut().enumerate() {
                if r.mask & (1 << j) != 0 {
                    let stride = if j == last {
                        result_words(op, dest)
                    } else {
                        words(src)
                    };
                    *a = offset(a, i * stride)?;
                }
            }
            once(mem, op, &args, src, dest)?;
        }
    }
    Ok(())
}

fn once(mem: &mut Memory, op: &str, args: &[String], src: &str, dest: &str) -> Result<()> {
    let out = args.last().unwrap();
    let a = mem.read(&args[0], src)?;
    let b = if args.len() == 3 {
        mem.read(&args[1], src)?
    } else {
        0.0
    };
    if let Some(cmp) = op.strip_prefix("CMP") {
        mem.put(out, compare(cmp, a, b) as u32);
        return Ok(());
    }
    match op {
        "MOV" => return mem.write(out, dest, a),
        "XCHG" => {
            let old = mem.read(out, dest)?;
            mem.write(&args[0], src, old)?;
            return mem.write(out, dest, a);
        }
        "CVDT" => {
            let value = if dest == "F" {
                a
            } else {
                let (lo, hi) = limits(kind(dest))?;
                a.trunc().clamp(lo as f64, hi as f64)
            };
            return mem.write(out, dest, value);
        }
        "NSET" => {
            for (i, arg) in args[..args.len() - 1].iter().enumerate() {
                let value = mem.read(arg, src)?;
                mem.write(&offset(out, i as i64 * words(dest))?, dest, value)?;
            }
            return Ok(());
        }
        "NRS" => {
            for i in 0..args[0].parse::<i64>()? {
                mem.write(&offset(out, i * words(dest))?, dest, b)?;
            }
            return Ok(());
        }
        "SFTL" | "SFTR" => {
            let n = args[3].parse::<u32>()?;
            let v = a as u16;
            let carry_bit = if op == "SFTL" { 16 - n } else { n - 1 };
            mem.put("M8003", ((v >> carry_bit) & 1).into());
            return mem.write(
                &args[0],
                "W",
                if op == "SFTL" { v << n } else { v >> n } as f64,
            );
        }
        _ => {}
    }
    if src == "F" {
        let (a, b) = (a as f32, b as f32);
        let n = match op {
            "ADD" => a + b,
            "SUB" => a - b,
            "MUL" => a * b,
            "DIV" => {
                ensure!(b != 0.0, "division by zero");
                a / b
            }
            "ROOT" => a.sqrt(),
            "POW" => {
                ensure!(
                    a != 0.0 || b > 0.0,
                    "zero base requires a positive exponent"
                );
                a.powf(b)
            }
            "RAD" => a.to_radians(),
            "DEG" => a.to_degrees(),
            "SIN" => a.sin(),
            "COS" => a.cos(),
            "TAN" => a.tan(),
            "ASIN" => a.asin(),
            "ACOS" => a.acos(),
            "ATAN" => a.atan(),
            "LOG10" => a.log10(),
            "LOGE" => a.ln(),
            "EXP" => a.exp(),
            _ => bail!("unsupported float instruction {op}"),
        };
        ensure!(
            n != 0.0
                || match op {
                    "MUL" => a == 0.0 || b == 0.0,
                    "DIV" | "POW" => a == 0.0,
                    "EXP" => false,
                    _ => true,
                },
            "float underflow"
        );
        mem.put("M8003", 0);
        return mem.write(out, dest, normal(n)? as f64);
    }
    let (a, b) = (a as i64, b as i64);
    let k = kind(src);
    let calc = |op, b| -> Result<i64> { Ok(fold::calculate(k, op, a, b, false)?.int().unwrap()) };
    let n = match op {
        "ADD" | "SUB" | "INC" | "DEC" => {
            let b = if args.len() == 1 { 1 } else { b };
            let plus = matches!(op, "ADD" | "INC");
            let n = calc(if plus { "+" } else { "-" }, b)?;
            mem.put("M8003", (n != if plus { a + b } else { a - b }) as u32);
            n
        }
        "MUL" => {
            mem.put("M8003", 0);
            if words(src) == 1 {
                return mem.write(out, if src == "W" { "D" } else { "L" }, (a * b) as f64);
            }
            calc("*", b)?
        }
        "DIV" => {
            let quotient = calc("/", b)?;
            mem.write(&offset(out, words(src))?, dest, (a % b) as f64)?;
            mem.put("M8003", 0);
            quotient
        }
        "MOVN" => !a,
        "ANDW" => a & b,
        "ORW" => a | b,
        "XORW" => a ^ b,
        _ => bail!("unsupported numeric instruction {op}"),
    };
    mem.write(out, dest, n as f64)
}
