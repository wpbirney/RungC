use rungc::backend::{self, Simulation};
use serde_json::Value;
use std::{collections::HashMap, fs, process::Command};

fn simulate(src: &str, script: &str, ms: u32) -> anyhow::Result<String> {
    let (_, p) = backend::compile(src)?;
    let mut out = Vec::new();
    p.simulate(
        &Simulation {
            scan_ms: ms,
            scans: 1,
            scenario: Some(script),
            set: &[],
            watch: &[],
        },
        &mut out,
    )?;
    Ok(String::from_utf8(out)?)
}

#[test]
fn scenarios_replay_all_historical_scan_results() {
    let programs: HashMap<_, _> = include_str!("fixtures/python.jsonl")
        .lines()
        .filter_map(|line| {
            let v: Value = serde_json::from_str(line).unwrap();
            let id = v["listing"].as_str()?;
            let source = v["source"].as_str().map(str::to_owned).unwrap_or_else(|| {
                fs::read_to_string(format!("examples/{}", v["example"].as_str().unwrap())).unwrap()
            });
            Some((id.to_string(), source))
        })
        .collect();
    let cases = include_str!("fixtures/scans.jsonl");
    assert_eq!(cases.lines().count(), 72);
    for (i, line) in cases.lines().enumerate() {
        let v: Value = serde_json::from_str(line).unwrap();
        let src = &programs[v["listing"].as_str().unwrap()];
        let assignments = |key: &str| {
            v[key]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, n)| {
                    // Raw D registers expose unsigned 16-bit words.
                    let n = n.as_i64().unwrap();
                    let value = if k.starts_with('D') {
                        n as u16 as i64
                    } else {
                        n
                    };
                    format!("{k}={value}")
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let script = format!(
            "set {}\nscan\nexpect {}",
            assignments("initial"),
            assignments("final")
        );
        simulate(src, &script, 10)
            .unwrap_or_else(|e| panic!("case {}: {e:#}\n{src}\n{script}", i + 1));
    }
}

#[test]
fn cli_runs_examples_and_returns_a_failing_status_for_a_bad_expectation() {
    let cli = env!("CARGO_BIN_EXE_rungc");
    for name in ["coils", "timer"] {
        let output = Command::new(cli)
            .args([
                "sim",
                &format!("examples/{name}.rc"),
                &format!("examples/{name}.sim"),
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("OK  scans="));
    }
    let out = Command::new(cli)
        .args([
            "simulate",
            "examples/count.rc",
            "--set",
            "enable=1,count=98",
            "--watch",
            "count,I0",
            "--scans",
            "3",
            "--scan-ms",
            "5",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "scan 1 @ 5 ms count=99 I0=1\nscan 2 @ 10 ms count=100 I0=1\nscan 3 @ 15 ms count=100 I0=1\nOK  scans=3 elapsed_ms=15 assertions=0\n"
    );
    let dir = tempfile::tempdir().unwrap();
    let scenario = dir.path().join("fail.sim");
    fs::write(&scenario, "set enable=1\nscan 3\nexpect count=4\n").unwrap();
    let out = Command::new(cli)
        .args(["sim", "examples/count.rc"])
        .arg(scenario)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.contains("scenario line 3: scan 3 at 30 ms: expected count=4, got 3"),
        "{err}"
    );
}

#[test]
fn startup_clocks_edges_and_latch_order() {
    let src = "word count; bit run=I0;
      void start() { count++; set(M1); }
      init { count=100; }
      scan { if(rising(run)) start(); if(falling(run)) reset(M1);
             Q0=run; Q1=M1; Q2=M8120; Q3=M8122; }";
    let script = "set run=1
        scan
        expect count=100 M1=0 Q0=1 Q2=1 Q3=0
        set run=0
        scan
        expect Q0=0 Q2=0 Q3=0
        set run=1
        scan
        expect count=101 Q1=1 Q3=1
        scan 2
        expect count=101 Q1=1 Q3=0
        set run=0
        scan
        expect count=101 Q1=0";
    simulate(src, script, 25).unwrap();
    simulate(
        "scan{ if(I0) {Q0=I1; if(I2) reset(Q0);} else Q0=I3; }",
        "set I0=1 I1=1 I2=1\nscan\nexpect Q0=0\nset I0=0 I3=1\nscan\nexpect Q0=1",
        10,
    )
    .unwrap();
}

#[test]
fn timer_ticks_remainders_reset_off_delay_and_changed_presets() {
    simulate(
        include_str!("../examples/native.rc"),
        "scan
        expect M13=0 M14=0
        set I0=1 I1=1
        scan 9
        expect M13=0 M14=1 TC0=1 TC1=1 TC2=10 TC3=100
        scan
        expect M13=1 T0=1 T1=1 T2=1 T3=1
        set I0=0 I1=0
        scan 9
        expect M13=0 M14=1 TC4=1 TC5=1 TC6=10 TC7=100
        scan
        expect M14=0 TC7=0",
        100,
    )
    .unwrap();
    simulate(
        "when(I0) TIM(T0,D0);",
        "set I0=1 D0=2
         scan 2
         expect TC0=1 T0=0
         set D0=20
         scan
         expect TC0=0 T0=1 TP0=20
         set I0=0
         scan
         expect TC0=20 T0=0
         set I0=1 D0=0
         scan
         expect T0=1",
        70,
    )
    .unwrap();
}

#[test]
fn counters_use_independent_pins_and_rising_pulses() {
    simulate(
        "scan { CNT(C0,2,I0,I1); CDP(C1,1,I0,I1,I2); CUDD(C2,70000,I0,I1,I3);
                    Q0=CC_GE(C0,2); }",
        "set I0=1
        scan
        expect C0=0 CC0=0 CC1=1 CC2=70000
        set I0=0 I1=1
        scan 3
        expect CC0=1 C0=0 CC1=2 CC2=69999
        set I1=0 I2=1
        scan
        expect CC1=1
        set I1=1 I2=0 I3=1
        scan
        expect CC0=2 C0=1 Q0=1 CC2=70000
        set I0=1
        scan
        expect C0=0 CC0=0 CC1=1",
        10,
    )
    .unwrap();
}

#[test]
fn typed_memory_indexing_promotions_products_and_remainders() {
    simulate("word sensor=D0; float temp=D2; int delta=D4; dword mask=D6; long total=D8;
             float readings[2]=D20;
             scan{ temp=sensor*0.125+32.0; readings[D1]=temp; total=sensor+delta;
                   D10=D1<<3; D11=sensor*sensor; DIV(delta,3,delta); mask=mask^1; }",
       "set sensor=32768 delta=-50 D1=1 mask=0xffffffff
        scan
        expect temp=4128.0 readings[1]=4128.0 total=32718 delta=-16 D5=65534 mask=4294967294 D10=8 D11=0
        set readings[0]=1.5 D1=5
        scan
        expect D20=0x3fc0 D21=0 readings[1]=4128.0",10).unwrap();
    simulate(
        "scan{ MUL(65535,2,D0); D2=65535+1; Q0=M8003; }",
        "scan\nexpect D0=1 D1=65534 D2=0 Q0=1",
        10,
    )
    .unwrap();
}

#[test]
fn repeat_transfers_branches_and_skip() {
    simulate(
        include_str!("../examples/transfers.rc"),
        "set I0=1\nscan\nexpect deltas[0]=-1 samples[5]=6.5 ticks[0]=65536 positions[0]=-50000
         set I0=0 I1=1 I2=1\nscan\nexpect samples[0]=-1 samples[1]=2 samples[2]=-5 ticks[7]=100000",
        10,
    )
    .unwrap();
    simulate(
        include_str!("../examples/branches.rc"),
        "set I0=1 I1=1 I2=0 I3=0\nscan\nexpect M1=1 M2=0 M3=1",
        10,
    )
    .unwrap();
    simulate(
        "scan{skip_if(I0){Q0=I1;}}",
        "set I1=1\nscan\nset I0=1 I1=0\nscan\nexpect Q0=1\nset I0=0\nscan\nexpect Q0=0",
        10,
    )
    .unwrap();
}

#[test]
fn simulated_log_writer_reports_events_in_fifo_order() {
    let out = simulate(
        include_str!("../examples/logging/pump.rc"),
        "scan
        set running=1 overload=1
        scan
        expect rcLogStatus[0]=32 rcLogWaiting=1
        set running=0
        scan 5
        expect rcLogOverflow=0 rcLogWaiting=0",
        10,
    )
    .unwrap();
    let messages: Vec<_> = out.lines().filter(|l| l.contains(" event ")).collect();
    assert_eq!(
        messages,
        [
            "scan 2 event 38966 Pump started",
            "scan 4 event 42 Motor overload",
            "scan 6 event 52510 Pump stopped"
        ]
    );
}

#[test]
fn global_aliases_use_their_actual_backing_device() {
    simulate(
        "word P15=D0; word left=TC1; word limit=TP1;
              when(I0) TIM(T1,10); scan { P15=123; }",
        "set I0=1\nscan\nexpect P15=123 D0=123 left=9 limit=10",
        100,
    )
    .unwrap();
    let err = simulate("bit flag=D0.1; scan { D0=2; }", "scan\nexpect flag=0", 10).unwrap_err();
    assert!(format!("{err:#}").contains("bit selectors"));
    let (_, p) = backend::compile("scan { R1=I1; }").unwrap();
    let mut out = vec![];
    p.simulate(
        &Simulation {
            scan_ms: 10,
            scans: 1,
            scenario: None,
            set: &["I1=1".into()],
            watch: &[],
        },
        &mut out,
    )
    .unwrap();
    assert!(String::from_utf8(out).unwrap().contains(" R1=1"));
}

#[test]
fn shifts_report_the_last_bit_shifted_out() {
    simulate(
        "scan { D1=D0<<3; Q0=M8003; D2=D0>>2; Q1=M8003; }",
        "set D0=0x2002\nscan\nexpect Q0=1 Q1=1 D1=16 D2=0x0800
        set D0=0x8001\nscan\nexpect Q0=0 Q1=0 D1=8 D2=0x2000",
        10,
    )
    .unwrap();
}

#[test]
fn reset_calls_do_not_consume_the_first_timing_tick() {
    simulate(
        "void delay(bit run){when(run) TMH(T0,1); when(run) TMHO(T1,1);}
        scan{delay(0);delay(1);Q0=T0;delay(0);Q1=T1;}",
        "scan\nexpect Q0=1 Q1=0\nscan\nexpect Q0=1 Q1=0",
        10,
    )
    .unwrap();
}

#[test]
fn compare_contacts_reject_both_halves_of_double_counters() {
    for test in ["CC_GE(C0,5000)", "CC_EQ(C1,0)"] {
        let src = format!("scan{{ Q0=I3 && {test}; CUDD(C0,70000,I0,I1,I2); }}");
        let error = format!("{:#}", simulate(&src, "scan", 10).unwrap_err());
        assert!(error.contains("double-word counter"), "{error}");
    }
}

#[test]
fn bad_scenarios_and_unmodeled_hardware_never_silently_pass() {
    for (src, script, reason) in [
        (
            "scan{Q0=I0;}",
            "scan # test\rexpect Q0=1\r",
            "scenario line 2",
        ),
        (
            "float a; scan{a=pow(0.0,0.0);}",
            "scan",
            "positive exponent",
        ),
        ("float a; scan{a=pow(0.1,1000.0);}", "scan", "underflow"),
        ("float a; scan{a=exp(-1000.0);}", "scan", "underflow"),
        ("scan{ D0=D1/D2; }", "scan", "division by zero"),
        ("scan{ Q0=M8000; }", "scan", "unsupported system device"),
        (
            include_str!("../examples/motion.rc"),
            "scan",
            "simulator does not support",
        ),
        ("scan{Q0=I0;}", "set M8120=1\nscan", "simulator-controlled"),
        ("scan{Q0=I0;}", "scan 0", "positive"),
        ("scan{Q0=I0;}", "set I0=3\nscan", "needs 0 or 1"),
        ("scan{Q0=I0;}", "set I0=1", "no scans"),
        ("scan{Q0=I0;}", "watch typo\nscan", "unknown"),
        ("word data[2]; scan{D5=1;}", "set data[2]=1\nscan", "index"),
        ("float v; scan{D5=1;}", "set v=NaN\nscan", "invalid"),
        ("float v; scan{D5=1;}", "set v=1e-1000\nscan", "underflow"),
    ] {
        let error = format!("{:#}", simulate(src, script, 10).unwrap_err());
        assert!(error.contains(reason), "{error}");
    }
}
