use rungc::{compile, project};
use std::{fs, process::Command};

fn same_project(auto: &str, fixed: &str, body: &str) {
    let auto = compile(&format!("{auto}\n{body}")).unwrap();
    let fixed = compile(&format!("{fixed}\n{body}")).unwrap();
    assert_eq!(auto.tags, fixed.tags);
    assert_eq!(auto.listing(), fixed.listing());
    assert!(project::build(&auto).unwrap() == project::build(&fixed).unwrap());
}

#[test]
fn pinned_d10_wins_in_either_declaration_order() {
    let automatic = "word low[9]; float value; word gap; word next;";
    for declarations in [
        format!("word abx = d10; {automatic}"),
        format!("{automatic} word abx = d10;"),
    ] {
        // Even an unused alias reserves its device. A float can't straddle D10.
        let p = compile(&format!("{declarations} scan {{ value = 42.7; next++; }}")).unwrap();
        assert_eq!(p.tags["D0"], "low");
        assert_eq!(p.tags["D9"], "gap");
        assert_eq!(p.tags["D10"], "abx");
        assert_eq!(p.tags["D11"], "value");
        assert_eq!(p.tags["D13"], "next");
    }
}

#[test]
fn fixed_spans_and_raw_devices_win_even_in_later_functions() {
    same_project(
        "float result; word small; bit running; long values[2];",
        "float result = D2; word small = D0; bit running = M1; long values[2] = D9;",
        "word pinned = D1; float reserve[2] = D5;
         void sample() { result = 42.7 * 64 + (-420 * 45) + 420 - (5 + 98); running = M0; }
         scan { sample(); D4 = small; values[1] = long(pinned); }",
    );
}

#[test]
fn persistent_globals_keep_all_scalar_types_and_local_behavior() {
    same_project(
        "bit enabled; int delta; dword total; long signedCount; float volts; word count;",
        "bit enabled = M0; int delta = D0; dword total = D1; long signedCount = D3;
         float volts = D5; word count = D7;",
        "scan {
            word temp;
            enabled = I0;
            if (enabled) count++;
            delta = -1;
            total = dword(count);
            signedCount = long(delta);
            volts = float(count) * 0.1;
            temp = count;
         }",
    );
    let p = compile("word cycles; scan { cycles++; }").unwrap();
    assert_eq!(p.listing(), "LOD M8125\nINC(W) D0\n");
}

#[test]
fn arrays_indexes_aliases_and_function_arguments_are_relocated() {
    same_project(
        "const size = 4; word buffer[size]; word cursor; word last = buffer[3]; bit ready;",
        "const size = 4; word buffer[size] = D2; word cursor = D0; word last = buffer[3]; bit ready = M1;",
        "word twice(word x) { return x + x; }
         scan { buffer[cursor] = twice(D1); ready = M0 && buffer[cursor] > last; }",
    );
}

#[test]
fn array_offsets_are_not_checked_as_physical_special_registers() {
    same_project(
        "word memory[9000];",
        "word memory[9000] = D10000;",
        "scan { memory[8000]++; memory[8120] = 1; MOV(7, memory[8499]); }",
    );
    same_project(
        "float values[4500];",
        "float values[4500] = D10000;",
        "scan { values[4060] = 2.5; }",
    );
    assert!(compile("scan { D8120 = 1; }").is_err());
    assert!(compile("word memory[9000]; scan { memory[9000] = 1; }").is_err());
}

#[test]
fn instruction_work_areas_include_extra_results_and_repeated_operands() {
    same_project(
        "word quotient; word next; bit flag;",
        "word quotient = D14; word next = D16; bit flag = M3;",
        "scan { DIV(12, 3, quotient); next = quotient;
            MUL(2, 3, D0); MOV(D2[], D5[], 3); FIFOF(2, 2, D8, M0); flag = I1; }",
    );
    let p = compile("word first; word after; scan { BMOV(D0, 4, first); after = D3; }").unwrap();
    assert_eq!(p.tags["D4"], "first");
    assert_eq!(p.tags["D8"], "after");
    assert!(p.memory_map.contains("first\tword\tD4..D7\tauto"));
}

#[test]
fn multi_relay_operands_cannot_overwrite_adjacent_locals() {
    for src in [
        "scan { bit flags; bit allow=I1; when(I0) SCALE(D0,D10,I2,D20,flags); Q0=allow; }",
        "scan { bit busy; bit allow=I1; when(I0) PULS1(D10,I2,busy); Q0=allow; }",
        "void scale(bit flags) { SCALE(D0,D10,I2,D20,flags); } scan { scale(I1); }",
    ] {
        let err = compile(src).err().unwrap().to_string();
        assert!(err.contains("a local bit cannot provide"), "{err}");
    }
    let p = compile("bit flags; bit allow; scan { bit run=I0; when(run) SCALE(D0,D10,I2,D20,flags); Q0=allow; }").unwrap();
    assert_eq!(p.tags["M2"], "allow");
}

#[test]
fn relays_skip_invalid_digits_and_align_status_groups() {
    let p = compile("bit status; bit flag; scan { M0 = I0; RAMP1(D0, M1, status); flag = I1; }")
        .unwrap();
    assert_eq!(p.tags["M10"], "status");
    assert_eq!(p.tags["M2"], "flag");
    let p = compile("bit a; bit b; scan { DISP(D0, M0); a = M10; b = M11; }").unwrap();
    assert_eq!(p.tags["M12"], "a");
    assert_eq!(p.tags["M13"], "b");
    let declarations = (0..9).map(|i| format!("bit relay{i};")).collect::<String>();
    let p = compile(&format!("{declarations} scan {{ relay8 = relay7; }}")).unwrap();
    assert_eq!(p.tags["M10"], "relay8");
    assert_eq!(p.listing(), "LOD M7\nOUT M10\n");
}

#[test]
fn skip_reserved_banks_and_report_exhaustion_at_the_declaration() {
    let p = compile("word low[7900]; float high; scan { high = 1.5; }").unwrap();
    assert_eq!(p.tags["D0"], "low");
    assert_eq!(p.tags["D10000"], "high");
    let err = compile("word low[7900]; word high[46000];\nword extra;\nscan { extra++; }")
        .err()
        .unwrap();
    assert!(err.to_string().contains("line 2: cannot allocate 'extra'"));
    for src in [
        "word data[0]; scan { D0++; }",
        "bit flags[2]; scan { M1 = I0; }",
        "word data[2]; scan { DIV(1, 2, data[1]); }",
        "word data[2]; scan { data[2]++; }",
        "const size; scan { D0++; }",
        "word same; float same; scan { D0++; }",
    ] {
        assert!(compile(src).is_err(), "{src}");
    }
}

#[test]
fn pidst_reserves_the_set_and_all_three_reset_relays() {
    let p = compile(
        "bit controls; bit safe; scan { safe=I1; when(I2) PIDST(D100,controls,D180); Q0=safe; }",
    )
    .unwrap();
    assert!(p.memory_map.contains("controls\tbit\tM0..M3\tauto"));
    assert_eq!(p.tags["M4"], "safe");
    let p = compile(r#"scan { when(I0) PIDST(D100,M0,D180); if(I1) log("Armed"); }"#).unwrap();
    assert_eq!(p.tags["M4"], "rcLogFlags");
    for base in [7894, 17494] {
        let src = |n| format!("scan {{ PIDST(D100,M{n},D180); }}");
        compile(&src(base)).unwrap();
        assert!(compile(&src(base + 1)).is_err());
    }
    assert!(compile("scan { bit flags; PIDST(D100,flags,D180); }").is_err());
}

#[test]
fn map_command_shows_tag_addresses_without_writing_a_project() {
    let dir = tempfile::tempdir().unwrap();
    let src = "target \"idec.fc6a-c24p1ce\"; bit input = I0; float value; bit flag; word data[3]; scan { flag = input; }";
    fs::write(dir.path().join("example.rc"), src).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rungc"))
        .current_dir(dir.path())
        .args(["map", "example.rc"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Name\tType\tAddress\tBinding\ninput\tbit\tI0\tfixed\nvalue\tfloat\tD0..D1\tauto\nflag\tbit\tM0\tauto\ndata\tword[3]\tD2..D4\tauto\n"
    );
    assert!(!dir.path().join("build").exists());
}
