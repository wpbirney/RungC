//! FC6A constant expressions. Run after type checking so each operation
//! uses the same mode as its ladder counterpart, including inside casts.

use crate::{
    catalog::{math, mode},
    check::{cast_source, comparison, comparison_kind, limits},
    model::{Expr, Stmt, Value},
};
use anyhow::{Result, anyhow, bail, ensure};

pub fn block(body: &mut [Stmt], carry: bool) -> Result<()> {
    for s in body {
        let kind = match s.op.as_str() {
            "=" => s.dest.kind(),
            "switch" => cast_source(&s.expr),
            _ => "bit",
        };
        // Even when arithmetic must remain observable via M8003,
        // diagnose invalid constants such as a computed zero divisor.
        let result = if carry {
            expression(&mut s.expr.clone(), kind)
        } else {
            expression(&mut s.expr, kind)
        };
        result.map_err(|err| anyhow!("line {}: {err}", s.line))?;
        block(&mut s.body, carry)?;
        block(&mut s.other, carry)?;
    }
    Ok(())
}

pub fn expression(e: &mut Expr, kind: &str) -> Result<()> {
    if e.args.is_empty() {
        return Ok(());
    }
    if let Some(f) = &e.function {
        for (a, p) in e.args.iter_mut().zip(&f.params) {
            expression(a, p.kind())?;
        }
        return Ok(());
    }
    let op = e.op.as_str();
    let cast = !mode(op).is_empty();
    let src = if cast {
        let Value::Text(k) = &e.value else {
            unreachable!()
        };
        k.as_str()
    } else if comparison(op) && e.args.iter().all(|a| a.kind != "bit") {
        comparison_kind(&e.args)
    } else {
        kind
    };
    for a in &mut e.args {
        expression(a, src)?;
    }
    if matches!(op, "/" | "%") && e.args[1].op == "literal" {
        ensure!(!e.args[1].value.zero(), "division by zero");
    }
    // Keep calls, contacts, native math functions and bit logic intact.
    if src == "bit" || !math(op).is_empty() || e.args.iter().any(|a| a.op != "literal") {
        return Ok(());
    }

    let left = &e.args[0].value;
    let right = e.args.get(1).map(|a| &a.value);
    let result = if cast {
        convert(left, src, op)?
    } else if src == "float" {
        let a = float(left)?;
        let b = right.map(float).transpose()?.unwrap_or_default();
        if comparison(op) {
            compare(op, a, b)
        } else {
            let n = match op {
                "+" => a + b,
                "-" if right.is_none() => 0.0 - a,
                "-" => a - b,
                "*" => a * b,
                "/" => a / b,
                _ => bail!("unsupported float operator {op}"),
            };
            ensure!(
                !(matches!(op, "*" | "/") && n == 0.0 && a != 0.0 && b != 0.0),
                "float underflow"
            );
            decimal(n)?
        }
    } else {
        let a = integer(left, src)?;
        let b = right
            .map(|v| integer(v, src))
            .transpose()?
            .unwrap_or_default();
        if comparison(op) {
            compare(op, a, b)
        } else {
            calculate(src, op, a, b, right.is_none())?
        }
    };
    let mut folded = Expr::from_value(result);
    // Preserve typed operands for comparisons and enclosing casts.
    if !mode(e.kind).is_empty() {
        folded.kind = e.kind;
    }
    *e = folded;
    Ok(())
}

fn compare<T: PartialOrd>(op: &str, a: T, b: T) -> Value {
    Value::Int(i64::from(match op {
        "==" => a == b,
        "!=" => a != b,
        "<" => a < b,
        ">" => a > b,
        "<=" => a <= b,
        ">=" => a >= b,
        _ => unreachable!(),
    }))
}

fn float(v: &Value) -> Result<f32> {
    Ok(v.to_string().parse()?)
}

fn decimal(n: f32) -> Result<Value> {
    ensure!(
        n == 0.0 || n.is_normal(),
        "constant outside normal float range"
    );
    // The shortest round-trip spelling of MAX exceeds WindLDR's decimal limit.
    let text = if n.abs() == f32::MAX {
        format!("{}340282346{:030}", if n < 0.0 { "-" } else { "" }, 0)
    } else {
        n.to_string()
    };
    Ok(Value::Text(text))
}

fn integer(v: &Value, k: &str) -> Result<i64> {
    let n = v.int().ok_or_else(|| anyhow!("expected integer operand"))?;
    Ok(if k == "word" { n & 65535 } else { n })
}

fn convert(v: &Value, src: &str, dest: &str) -> Result<Value> {
    // FC6A CVDT truncates fractions, then saturates to the destination range.
    if dest == "float" {
        return decimal(if src == "float" {
            float(v)?
        } else {
            integer(v, src)? as f32
        });
    }
    let n = if src == "float" {
        float(v)? as i64
    } else {
        integer(v, src)?
    };
    let (min, max) = limits(dest)?;
    Ok(Value::Int(n.clamp(min, max)))
}

pub(crate) fn calculate(k: &str, op: &str, a: i64, b: i64, unary: bool) -> Result<Value> {
    let (min, max) = limits(k)?;
    let n = match op {
        "+" | "-" => {
            let n = if op == "+" {
                a + b
            } else if unary {
                -a
            } else {
                a - b
            };
            // FC6A Ladder Programming Manual, 7-2 and 7-3. Signed
            // carry/borrow adjusts by 2^(width-1), not 2^width.
            if n > max {
                n - (max + 1)
            } else if n < min {
                n + (max + 1)
            } else {
                n
            }
        }
        "*" if k == "word" => (a * b) & 65535,
        "*" if k == "int" => (a * b) as i16 as i64,
        "*" => a
            .checked_mul(b)
            .filter(|n| (min..=max).contains(n))
            .ok_or_else(|| anyhow!("{k} multiplication overflow"))?,
        "/" | "%" => {
            ensure!(b != 0, "division by zero");
            ensure!(a != min || b != -1, "{k} division overflow");
            if op == "/" { a / b } else { a % b }
        }
        "&" => a & b,
        "|" => a | b,
        "^" => a ^ b,
        "~" => !a & max,
        "<<" => (a << b) & max,
        ">>" => a >> b,
        _ => bail!("unsupported integer operator {op}"),
    };
    Ok(Value::Int(n))
}
