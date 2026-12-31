//! Independent single-scan interpreter for the arithmetic, indexing and
//! control-flow subset exercised by the original compiler tests.

use rungc::{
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
    for (index, r) in p.sections[section].iter().enumerate() {
        let mut enabled = true;
        for t in &r.tests {
            if let Test::Edge(op) = t {
                let key = format!("edge {section} {index}");
                let last = mem.insert(key, enabled as i64).unwrap_or_default() != 0;
                enabled = enabled != last && enabled == (op == "SOTU");
            } else {
                enabled &= energized(mem, t);
            }
        }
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
            "FIFOF" => {
                assert_eq!((r.instance, value(0)), (1, 1));
                mem.insert("records".into(), value(1));
                mem.insert("fifo".into(), args[2][1..].parse().unwrap());
                continue;
            }
            "FIEX" | "FOEX" => {
                assert_eq!(r.instance, 1);
                let base = mem["fifo"];
                let input = format!("D{base}");
                let output = format!("D{}", base + 1);
                let (i, o) = (mem[&input], mem[&output]);
                let next = (i + 1) % mem["records"];
                if op == "FIEX" {
                    if next != o {
                        mem.insert(format!("D{}", base + 2 + i), value(0));
                        mem.insert(input, next);
                    }
                    continue;
                }
                assert_ne!(i, o, "dequeued empty FIFO");
                mem.insert(output, (o + 1) % mem["records"]);
                mem[&format!("D{}", base + 2 + o)]
            }
            "DLOG" => {
                assert_ne!(value(3), 32, "launched while busy");
                assert_eq!(value(2), 0, "stale completion");
                mem.insert("sent".into(), value(1));
                32 // test drives completion relay and final status on later scans
            }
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

fn tag<'a>(p: &'a Program, tag: &str) -> &'a str {
    p.tags.iter().find(|(_, name)| *name == tag).unwrap().0
}

fn scan(p: &Program, m: &mut Memory, inputs: &[&str], result: Option<i64>) -> Option<i64> {
    for bit in ["M8120", "M8121", "I0", "I1", "I2"] {
        m.insert(bit.into(), inputs.contains(&bit) as i64);
    }
    if let Some(code) = result {
        assert_eq!(m[tag(p, "rcLogStatus")], 32);
        m.insert(tag(p, "rcLogStatus").into(), code);
        m.insert(tag(p, "rcLogDone").into(), 1);
    }
    run(p, 0, m);
    m.remove("sent")
}

#[test]
fn shared_coils_apply_latches_in_source_order() {
    for op in ["set", "reset", "toggle", "SET", "RST"] {
        let p = compile(&format!(
            "scan {{ if (I0) {{ Q0=I1; if (I2) {op}(Q0); }} else Q0=I3; Q1=Q0; }}"
        ))
        .unwrap();
        for bits in 0..32 {
            let mut m = Memory::from([("M8125".into(), 1)]);
            for (i, key) in ["I0", "I1", "I2", "I3", "Q0"].iter().enumerate() {
                m.insert(key.to_string(), (bits >> i) & 1);
            }
            let expected = if m["I0"] == 0 {
                m["I3"]
            } else if m["I2"] == 0 {
                m["I1"]
            } else {
                match op {
                    "set" | "SET" => 1,
                    "reset" | "RST" => 0,
                    _ => 1 - m["I1"],
                }
            };
            run(&p, 0, &mut m);
            assert_eq!((m["Q0"], m["Q1"]), (expected, expected), "{op} {bits}");
        }
    }
}

#[test]
fn calls_observe_and_modify_the_selected_coil() {
    let p = compile(
        "void mirror() { Q0=M0; toggle(M0); }
         void indirect() { mirror(); }
         scan {
            if (I0) { M0=I1; indirect(); }
            else { M0=I2; mirror(); }
            Q1=M0;
         }",
    )
    .unwrap();
    for bits in 0..16 {
        let mut m = Memory::from([("M8125".into(), 1)]);
        for (i, key) in ["I0", "I1", "I2", "M0"].iter().enumerate() {
            m.insert(key.to_string(), (bits >> i) & 1);
        }
        let selected = if m["I0"] == 1 { m["I1"] } else { m["I2"] };
        run(&p, 0, &mut m);
        assert_eq!(m["Q0"], selected, "{bits}");
        assert_eq!((m["M0"], m["Q1"]), (1 - selected, 1 - selected), "{bits}");
    }
}

#[test]
fn a_false_guard_inside_the_selected_arm_drives_off_before_a_call() {
    for guarded in [
        "if (I1) M0=1;",
        "if (I1) M0=1; else D0++;",
        "if (I1) { if (I2) M0=1; else D0++; }",
        "if (I1) { if (I2) { M0=1; D0++; } else M0=1; }",
    ] {
        let p = compile(&format!(
            "void mirror() {{ Q0=M0; }}
         scan {{ if (I0) {{ {guarded} mirror(); }} else M0=I2; }}",
        ))
        .unwrap();
        let mut m = Memory::from([("M8125".into(), 1), ("I0".into(), 1), ("M0".into(), 1)]);
        run(&p, 0, &mut m);
        assert_eq!((m["M0"], m["Q0"]), (0, 0));
    }

    let pure = compile("scan { if (I0) M0=I1; else M0=I2; }").unwrap();
    assert_eq!(pure.networks().count(), 1);
    assert!(pure.listing().trim_end().ends_with("OUT M0"));
}

#[test]
fn a_call_before_the_first_assignment_can_be_the_only_writer() {
    for control in [
        "if (I0) { if (I1) turn_on(); else M0=I2; } else M0=I3;",
        "switch (D0) { case 0: turn_on(); break; case 1: M0=I2; break; default: M0=I3; }",
    ] {
        let p = compile(&format!(
            "void turn_on() {{ set(M0); }} scan {{ {control} Q0=M0; }}"
        ))
        .unwrap();
        let mut m = Memory::from([("M8125".into(), 1), ("I0".into(), 1), ("I1".into(), 1)]);
        run(&p, 0, &mut m);
        assert_eq!((m["M0"], m["Q0"]), (1, 1), "{control}");
    }
}

#[test]
fn a_third_arm_keeps_only_executed_callee_writes() {
    let p = compile(
        "void turn_on() { if (I4) set(M0); }
         void observe() { Q1=M0; turn_on(); }
         scan { if(I0) M0=I1; else if(I2) M0=I3; else observe(); Q0=M0; }",
    )
    .unwrap();
    for bits in 0..64 {
        let mut m = Memory::from([("M8125".into(), 1)]);
        for (i, key) in ["I0", "I1", "I2", "I3", "I4", "M0"].iter().enumerate() {
            m.insert(key.to_string(), (bits >> i) & 1);
        }
        let prior = m["M0"];
        let expected = if m["I0"] == 1 {
            m["I1"]
        } else if m["I2"] == 1 {
            m["I3"]
        } else {
            m["I4"]
        };
        run(&p, 0, &mut m);
        if m["I0"] == 0 && m["I2"] == 0 {
            assert_eq!(m["Q1"], prior);
        }
        assert_eq!((m["M0"], m["Q0"]), (expected, expected), "{bits}");
    }
}

#[test]
fn switch_calls_preserve_fallthrough_and_unmatched_coils_turn_off() {
    let p = compile(
        "void mirror() { Q0=M0; }
         scan { if (I0) switch (D0) {
             case 1: M0=1; mirror();
             case 2: M0=I1; toggle(M0); break;
         } }",
    )
    .unwrap();
    let mut m = Memory::from([("M8125".into(), 1)]);
    for (enable, case, input, expected) in [(1, 1, 1, 0), (1, 2, 0, 1), (1, 3, 0, 0), (0, 1, 0, 0)]
    {
        m.insert("I0".into(), enable);
        m.insert("D0".into(), case);
        m.insert("I1".into(), input);
        m.insert("Q0".into(), 0);
        m.insert("M0".into(), 1);
        run(&p, 0, &mut m);
        assert_eq!(m["Q0"], i64::from(enable == 1 && case == 1));
        assert_eq!(m["M0"], expected);
    }
}

#[test]
fn nested_alternatives_read_the_incoming_coil_until_their_own_write() {
    for tail in ["Q0=I4;", "Q0=0;", ""] {
        let program = compile(&format!(
            "scan {{
            if (I0) Q0=I1;
            else if (I2) Q0=I3;
            else {{ if (Q0) D0++; {tail} }}
        }}"
        ))
        .unwrap();
        for bits in 0..64 {
            let mut m = Memory::from([("M8125".into(), 1)]);
            for (i, key) in ["I0", "I1", "I2", "I3", "I4", "Q0"].iter().enumerate() {
                m.insert(key.to_string(), (bits >> i) & 1);
            }
            let last = m["I0"] == 0 && m["I2"] == 0;
            let expected = if m["I0"] == 1 {
                m["I1"]
            } else if m["I2"] == 1 {
                m["I3"]
            } else if tail == "Q0=I4;" {
                m["I4"]
            } else {
                0
            };
            let increment = last && m["Q0"] == 1;
            run(&program, 0, &mut m);
            assert_eq!(read(&m, "D0"), i64::from(increment), "{tail} {bits}");
            assert_eq!(m["Q0"], expected, "{tail} {bits}");
        }
    }
}

#[test]
fn nested_siblings_keep_writes_from_before_their_branch() {
    let p = compile(
        "scan { if (I0) { M0=I1; if (I2) M0=0; else { if(M0) D0++; M0=I3; } } else M0=I4; }",
    )
    .unwrap();
    let mut m = Memory::from([("M8125".into(), 1), ("I0".into(), 1), ("I1".into(), 1)]);
    run(&p, 0, &mut m);
    assert_eq!(read(&m, "D0"), 1);
    assert_eq!(m["M0"], 0);
}

#[test]
fn init_runs_once_per_run_before_when_and_scan() {
    let p = compile(
        r#"
        word count;
        bit enabled;
        void increment() { count++; }
        // Load the starting value
        init {
            word initial = 40;
            count = initial;
            increment();
            enabled = 1;
        }
        when (enabled) INC(count);
        scan { D10 = count; }
        "#,
    )
    .unwrap();
    assert!(
        p.listing()
            .starts_with("// 0 RungC Runtime\n\nLOD M8120\nLCAL 1\n")
    );
    assert_eq!(
        p.sections["1 RungC Init"][0].comment,
        "Load the starting value"
    );
    let mut m = Memory::from([("M8125".into(), 1)]);
    for (first, expected) in [(true, 42), (false, 43), (false, 44), (true, 42)] {
        scan(&p, &mut m, if first { &["M8120"] } else { &[] }, None);
        assert_eq!(m["D10"], expected);
        assert_eq!(m[tag(&p, "enabled")], 1);
    }
}

#[test]
fn init_can_queue_a_startup_event_without_a_scan_block() {
    let p = compile(r#"init { log(10, "Startup"); }"#).unwrap();
    let mut m = Memory::from([("M8125".into(), 1)]);
    assert_eq!(scan(&p, &mut m, &["M8120"], None), Some(10));
    assert_eq!(scan(&p, &mut m, &[], Some(0)), None);
    assert_eq!(scan(&p, &mut m, &[], None), None);
}

#[test]
fn init_scope_placement_and_call_depth() {
    for (source, reason) in [
        ("init { D0++; } init { D1++; }", "only one init"),
        ("scan { D0++; } init { D1++; }", "before when and scan"),
        ("scan { init { D1++; } }", "top-level"),
        ("init { word local = 1; } scan { D1 = local; }", "local"),
        ("init { D0++; } scan { LABEL(1); }", "reserved label"),
    ] {
        let err = compile(source).err().unwrap().to_string();
        assert!(err.contains(reason), "{err}");
    }
    let functions = "void a() { D0++; } void b() { a(); } void c() { b(); }";
    compile(&format!("{functions} init {{ b(); }} scan {{ c(); }}")).unwrap();
    let err = compile(&format!("{functions} init {{ c(); }}"))
        .err()
        .unwrap();
    assert!(err.to_string().contains("LCAL depth"));
    // Older programs may use init as an ordinary identifier.
    compile("void init() { D0++; } scan { init(); }").unwrap();
    compile("word init; scan { init++; }").unwrap();
}

#[test]
fn rapid_and_repeated_calls_remain_ordered_through_busy_and_retry() {
    let p = compile(
        r#"
        void alarm() { log(93,"Alarm"); }
        scan {
            if (I0) { log(12,"Start"); alarm(); alarm(); }
            when (I1) log(74,"Stop");
        }"#,
    )
    .unwrap();
    let mut m = Memory::from([("M8125".into(), 1)]);
    assert_eq!(scan(&p, &mut m, &["M8120", "I0", "I1"], None), Some(12));
    for _ in 0..2 {
        assert_eq!(scan(&p, &mut m, &["I1"], None), None);
        assert_eq!(m[tag(&p, "rcLogEvent")], 12);
    }
    assert_eq!(scan(&p, &mut m, &[], Some(6)), None);
    assert_eq!(scan(&p, &mut m, &[], None), None);
    assert_eq!(scan(&p, &mut m, &["M8121"], None), Some(12));
    for id in [93, 93, 74, 74, 74] {
        assert_eq!(scan(&p, &mut m, &[], Some(0)), None);
        assert_eq!(scan(&p, &mut m, &[], None), Some(id));
    }
    assert_eq!(scan(&p, &mut m, &[], Some(0)), None);
    assert_eq!(scan(&p, &mut m, &[], None), None);
    assert_eq!(m[tag(&p, "rcLogOverflow")], 0);
}

#[test]
fn fifo_wraparound_overflow_and_restart() {
    let p = compile(r#"scan { if (I0) log(1,"A"); if (I1) log(2,"B"); }"#).unwrap();
    let mut m = Memory::from([("M8125".into(), 1)]);
    assert_eq!(scan(&p, &mut m, &["M8120", "I0"], None), Some(1));
    for _ in 0..127 {
        assert_eq!(scan(&p, &mut m, &["I0", "I1"], None), None);
    }
    let loss = tag(&p, "rcLogOverflow");
    assert_eq!(m[loss], 0);
    assert_eq!(scan(&p, &mut m, &["I1"], None), None);
    assert_eq!(m[loss], 1);
    for n in 0..254 {
        assert_eq!(scan(&p, &mut m, &[], Some(0)), None);
        assert_eq!(scan(&p, &mut m, &[], None), Some(1 + n % 2));
    }
    assert_eq!(scan(&p, &mut m, &[], Some(0)), None);
    assert_eq!(scan(&p, &mut m, &[], None), None);
    assert_eq!(m[loss], 1);
    assert_eq!(scan(&p, &mut m, &["I1"], None), Some(2));
    assert_eq!(scan(&p, &mut m, &["M8120"], None), None);
    assert_eq!(m[loss], 0);
}

#[test]
fn sample_pump_edges_match_csv() {
    let p = compile(include_str!("../examples/logging/pump.rc")).unwrap();
    let mut m = Memory::from([("M8125".into(), 1)]);
    let mut output = vec![];
    let mut step = |inputs: &[&str], result| output.extend(scan(&p, &mut m, inputs, result));
    step(&["M8120"], None);
    step(&["I0"], None);
    step(&["I0", "I1", "I2"], None);
    step(&["I1", "I2"], Some(0));
    for _ in 0..3 {
        step(&[], None);
        step(&[], Some(0));
    }
    step(&["I0"], None);
    let sample: Vec<i64> = include_str!("../examples/logging/sample.csv")
        .lines()
        .filter_map(|row| row.split_once(',')?.1.parse().ok())
        .collect();
    assert_eq!(output, sample);
}
