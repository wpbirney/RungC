use rungc::{backend, compile};
use std::{fs, process::Command};

#[test]
fn zero_trip_loops_validate_without_registering_events_or_reserving_storage() {
    let dead = r#"for (word i=0; i<0; i++) {
        D0++;
        M0=I1;
        MUL(2,3,cycles);
        log(9,"ghost");
    }"#;
    let program =
        |body: &str| format!("word cycles; word next; bit flag; scan {{ {body} cycles++; }}");
    let (_, p) = backend::compile(&program(dead)).unwrap();
    assert!(p.event_viewer().is_none());
    assert_eq!(
        p.memory_map().unwrap(),
        compile(&program("")).unwrap().memory_map
    );
    assert_eq!(p.listing(), "LOD M8125\nINC(W) D0\n");

    let p = compile(&program(&format!(
        r#"log(9,"live"); {dead} log(10,"after");"#
    )))
    .unwrap();
    assert_eq!(p.events.len(), 2);
    assert_eq!(p.events[&9], "live");
    assert_eq!(p.events[&10], "after");
    assert!(compile(&program("for (word i=0; i<0; i++) unknown++;")).is_err());
}

#[test]
fn codes_are_stable_and_conflicts_are_diagnostics() {
    let p = compile(r#"scan { log("Pump started"); log("Pump started"); }"#).unwrap();
    assert_eq!(p.events.len(), 1);
    assert_eq!(p.events[&38966], "Pump started");
    let p = compile(
        r#"const old = 42;
        scan { log("Another"); log(old, "Overload"); log("Pump started"); }"#,
    )
    .unwrap();
    assert_eq!(p.events[&38966], "Pump started");
    assert_eq!(p.events[&42], "Overload");
    for (src, why) in [
        (
            r#"log(38966, "Other"); log("Pump started");"#,
            "already means",
        ),
        (r#"log(0, "Start");"#, "1..65535"),
        (r#"log(65536, "Stop");"#, "65535"),
        (r#"log("  ");"#, "nonblank"),
        (r#"log(21,D0);"#, "quoted"),
        (r#"log("Alarm"); DLOG("events",D0,M0,D1);"#, "reserved"),
    ] {
        let err = compile(&format!("scan {{\n{src}\n}}"))
            .err()
            .unwrap()
            .to_string();
        assert!(err.contains("line 2") && err.contains(why), "{err}");
    }
    let too_many = format!(
        r#"scan {{ log("A"); {} }}"#,
        r#"DLOG("x",D0,M0,D1);"#.repeat(48)
    );
    assert!(
        compile(&too_many)
            .err()
            .unwrap()
            .to_string()
            .contains("48 DLOG")
    );
}

#[test]
fn startup_work_is_in_init_even_when_only_a_function_logs() {
    let p = compile(
        r#"
        void record() { log(10, "Started"); }
        scan { if (I0) record(); }
    "#,
    )
    .unwrap();
    let runtime = &p.sections["0 RungC Runtime"];
    let init = &p.sections["1 RungC Init"];
    assert_eq!(runtime[0].listing(), ["LOD M8120", "LCAL 1"]);
    assert_eq!(runtime[1].listing(), ["LOD I0", "LCAL 2"]);
    assert!(runtime.iter().all(|r| r.op != "FIFOF"));
    assert!(runtime.iter().any(|r| r.op == "DLOG"));
    assert_eq!(init.last().unwrap().op, "FIFOF");
    assert!(init.iter().all(|r| r.listing()[0] == "LOD M8125"));
    assert!(p.sections["2 record"].iter().any(|r| r.op == "FIEX"));
    assert_eq!(p.listing().matches("M8120").count(), 1);

    let p = compile(r#"init { log(1, "Ready"); } scan { D0++; }"#).unwrap();
    let init = &p.sections["1 RungC Init"];
    let setup = init.iter().position(|r| r.op == "FIFOF").unwrap();
    let enqueue = init.iter().position(|r| r.op == "FIEX").unwrap();
    assert!(setup < enqueue);
    assert_eq!(p.sections.len(), 2);
}

#[test]
fn reserved_storage_and_fifo_number_are_distinct() {
    let p = compile(
        r#"word first; bit relay;
        scan {
            when (M8120) FIFOF(1, 8, D1, M1);
            when (I0) FIEX(D11);
            when (I1) log(1, "Queued");
            when (I2) FOEX(D12);
        }"#,
    )
    .unwrap();
    assert_eq!(p.tags["D0"], "first");
    assert_eq!(p.tags["M0"], "relay");
    assert_eq!(p.tags["D13"], "rcLogFIFO");
    assert_eq!(p.tags["M4"], "rcLogFlags");
    let fifos: Vec<_> = p
        .networks()
        .filter(|r| r.op == "FIEX")
        .map(|r| r.instance)
        .collect();
    assert_eq!(fifos, [0, 1]);
    assert_eq!(p.networks().filter(|r| r.op == "DLOG").count(), 1);
    assert!(p.listing().contains("// Log 1 - Queued"));
    assert!(compile(r#"word rcLogEvent; scan { log("Start"); }"#).is_err());
    let (_, p) = backend::compile("void log() { D0++; } scan { log(); }").unwrap();
    assert!(p.event_viewer().is_none());
    assert!(!p.listing().contains("FIEX"));
}

#[test]
fn standalone_viewer_escapes_messages_and_respects_output_directory() {
    let dir = tempfile::tempdir().unwrap();
    let build = |src: &str| {
        fs::write(dir.path().join("line.rc"), src).unwrap();
        Command::new(env!("CARGO_BIN_EXE_rungc"))
            .current_dir(dir.path())
            .env("PATH", "")
            .args(["build", "line.rc", "-o", "out"])
            .output()
            .unwrap()
            .status
            .success()
    };
    let viewer = dir.path().join("out/line.events.html");
    assert!(build("scan { D0++; }"));
    assert!(!viewer.exists());
    assert!(build(
        r#"scan { log(5,"</script><script>alert(1)</script>"); }"#
    ));
    let html = fs::read_to_string(&viewer).unwrap();
    assert!(html.contains(r#"\u003c/script>"#));
    assert!(!html.contains("</script><script>"));
    assert!(dir.path().join("out/line.pjw").exists());
    assert!(build(r#"scan { log(88, "Motor °C"); }"#));
    assert!(
        fs::read_to_string(&viewer)
            .unwrap()
            .contains(r#""88":"Motor °C""#)
    );
    fs::write(&viewer, "personal notes").unwrap();
    assert!(!build(r#"scan { log("New"); }"#));
    assert_eq!(fs::read_to_string(viewer).unwrap(), "personal notes");
}
