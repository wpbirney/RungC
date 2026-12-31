//! FC6A completion and signature information in source spelling.
use crate::{catalog, coverage};
use std::{collections::BTreeMap, sync::LazyLock};

pub struct Entry {
    pub args: Vec<String>,
    pub description: String,
}

pub const KEYWORDS: &[&str] = &[
    "target", "bit", "word", "int", "dword", "long", "float", "const", "void", "macro", "init",
    "scan", "return", "when", "if", "else", "switch", "case", "default", "break", "continue",
    "for", "master", "skip_if",
];

fn operands(op: &str) -> Vec<String> {
    let args = match op {
        "CNT" | "CNTD" => "counter, preset, reset, pulse",
        "CDP" | "CDPD" => "counter, preset, load, up, down",
        "CUD" | "CUDD" => "counter, preset, load, pulse, direction",
        "SFR" | "SFRN" => "register, length, input1, input2, input3",
        "CC=" | "CC>=" => "counter, value",
        "DC=" | "DC>=" => "register, value",
        "NSET" => "values..., destination",
        "NRS" => "count, value, destination",
        "DLOG" | "TRACE" => "folder, source, done, status",
        "XCHG" => "left, right",
        "ADD" | "SUB" | "MUL" | "DIV" | "ANDW" | "ORW" | "XORW" => "left, right, destination",
        "CMP=" | "CMP<>" | "CMP<" | "CMP>" | "CMP<=" | "CMP>=" => "left, right, coil",
        _ if catalog::TIMERS.contains(&op) => "timer, preset",
        _ if catalog::COILS.contains(&op) => "coil",
        _ => {
            return coverage::signature(op)
                .chars()
                .map(|code| {
                    match code {
                        's' => "source",
                        'd' => "register",
                        'D' => "destination",
                        'k' => "constant",
                        'b' => "coil",
                        'm' => "relay",
                        'i' => "input",
                        'q' => "output",
                        'p' => "I/O",
                        'r' => "input or relay",
                        'x' => "text",
                        't' => "timer",
                        _ => "operand",
                    }
                    .to_owned()
                })
                .collect();
        }
    };
    args.split(", ").map(str::to_owned).collect()
}

pub static FC6A: LazyLock<BTreeMap<&'static str, Entry>> = LazyLock::new(|| {
    let mut items = BTreeMap::new();
    for op in coverage::explicit() {
        let name = coverage::source(op);
        if !name.as_bytes()[0].is_ascii_uppercase()
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || name == "I0"
        {
            continue;
        }
        let mut args = operands(op);
        if catalog::REPEAT.contains(&op) || op == "CVDT" {
            args.push("[repeat]".into())
        }
        let detail = match op {
            "OUT" => "Drive the coil from the rung condition, including when false.",
            "OUTN" => "Drive the coil from the inverted rung condition.",
            "SET" => "Latch the coil on when enabled.",
            "RST" => "Clear the coil when enabled.",
            "MOV" => "Copy a value to a register.",
            "ADD" => "Add the two sources and store the result.",
            "SUB" => "Subtract the second source from the first.",
            "MUL" => "Multiply the sources. A word product uses two registers.",
            "DIV" => {
                "Divide the first source by the second. Integer division also writes the remainder."
            }
            "CVDT" => "Convert between declared numeric types.",
            "TIM" | "TIMO" => "Timer with a 100 ms time base.",
            "TMS" | "TMSO" => "Timer with a 1 ms time base.",
            "TMH" | "TMHO" => "Timer with a 10 ms time base.",
            "TML" | "TMLO" => "Timer with a 1 s time base.",
            "CNT" | "CNTD" => "Count rising pulses until reset or completion.",
            "DLOG" => "Record numeric data to the SD card.",
            "SCRPT" => "Invoke a script registered in WindLDR.",
            _ => "",
        };
        items.insert(
            name,
            Entry {
                args,
                description: format!("FC6A {op}. {detail}").trim_end().into(),
            },
        );
    }
    for (name, args, description) in [
        ("set", "coil", "Latch a bit on."),
        ("reset", "coil", "Clear a latched bit."),
        ("toggle", "coil", "Invert the bit on every enabled scan."),
        ("SOTU", "condition", "Pulse for one scan on a rising edge."),
        ("SOTD", "condition", "Pulse for one scan on a falling edge."),
        (
            "rising",
            "condition",
            "Pulse for one scan on a rising edge.",
        ),
        (
            "falling",
            "condition",
            "Pulse for one scan on a falling edge.",
        ),
        (
            "log",
            "[code], message",
            "Queue an event on each execution. The numeric code is optional.",
        ),
        ("pow", "base, exponent", "Raise a float to a power."),
    ] {
        items.insert(
            name,
            Entry {
                args: args.split(", ").map(str::to_owned).collect(),
                description: description.into(),
            },
        );
    }
    for name in [
        "sqrt", "sin", "cos", "tan", "asin", "acos", "atan", "loge", "log10", "exp", "rad", "deg",
    ] {
        items.insert(
            name,
            Entry {
                args: vec!["value".into()],
                description: format!("Float expression using {}.", catalog::math(name)),
            },
        );
    }
    items
});
