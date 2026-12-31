//! Independent single-scan interpreter for the arithmetic, indexing and
//! control-flow subset exercised by the original compiler tests.

use idec_cc::{
    compile,
    ladder::{Program, Test},
};
use serde_json::Value;
use std::{collections::BTreeMap, fs};

type Memory = BTreeMap<String, i64>;

fn address(mem: &Memory, key: &str) -> String {
    if let Some(base) = key.strip_suffix(":P15") {
        return format!("D{}", base[1..].parse::<i64>().unwrap() + mem["P15"]);
    }
    key.into()
}

fn read(mem: &Memory, key: &str) -> i64 {
    key.parse()
        .unwrap_or_else(|_| mem.get(&address(mem, key)).copied().unwrap_or(0))
}

fn energized(mem: &Memory, t: &Test) -> bool {
    match t {
        Test::Contact(a, neg) => (read(mem, a) != 0) != *neg,
        Test::Parallel(branches) => branches.iter().any(|p| p.iter().all(|t| energized(mem, t))),
        Test::Compare(op, a, b, _) => {
            let (x, y) = (read(mem, a), read(mem, b));
            match op.as_str() {
                "LC=" => x == y,
                "LC<>" => x != y,
                "LC>" => x > y,
                "LC>=" => x >= y,
                "LC<" => x < y,
                "LC<=" => x <= y,
                _ => panic!("{op}"),
            }
        }
        _ => panic!("unexpected test {t:?}"),
    }
}

fn run(p: &Program, section: usize, mem: &mut Memory) {
    for r in &p.sections[section] {
        let enabled = r.tests.iter().all(|t| energized(mem, t));
        let op = r.op.as_str();
        let args = &r.args;
        let dest = args.last().unwrap();
        if op == "LCAL" {
            if enabled {
                run(p, dest.parse().unwrap(), mem)
            }
            continue;
        }
        let value = |i: usize| read(mem, args[i].as_str());
        let v = match op {
            "OUT" => enabled as i64,
            _ if !enabled => continue,
            "SET" => 1,
            "RST" => 0,
            "MOV" | "CVDT" => value(0),
            "INC" => value(0) + 1,
            "DEC" => value(0) - 1,
            "ADD" => value(0) + value(1),
            "SUB" => value(0) - value(1),
            "MUL" => value(0) * value(1),
            _ => panic!("unexpected instruction {op}"),
        };
        mem.insert(address(mem, dest), v);
    }
}

#[test]
fn scan_results() {
    let mut programs = BTreeMap::new();
    for line in include_str!("fixtures/python.jsonl").lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        if let Some(id) = v["listing"].as_str() {
            let source = v["source"].as_str().map(str::to_owned).unwrap_or_else(|| {
                fs::read_to_string(format!("examples/{}", v["example"].as_str().unwrap())).unwrap()
            });
            programs.insert(id.to_owned(), source);
        }
    }
    let cases = include_str!("fixtures/scans.jsonl");
    assert_eq!(cases.lines().count(), 72);
    for (i, line) in cases.lines().enumerate() {
        let v: Value = serde_json::from_str(line).unwrap();
        let src = &programs[v["listing"].as_str().unwrap()];
        let mut mem: Memory = serde_json::from_value(v["initial"].clone()).unwrap();
        let expected: Memory = serde_json::from_value(v["final"].clone()).unwrap();
        mem.insert("M8125".into(), 1);
        if src.contains('[') {
            for i in 7900..8000 {
                mem.insert(format!("D{i}"), 17);
            }
        }
        run(&compile(src).unwrap(), 0, &mut mem);
        mem.retain(|k, _| {
            k != "M8125" && !(k.len() == 5 && (k.starts_with("D79") || k.starts_with("M79")))
        });
        assert_eq!(mem, expected, "scan {}\n{src}", i + 1);
    }
}
