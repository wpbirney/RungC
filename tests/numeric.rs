use rungc::{compile, project};

fn single_move(kind: &str, expression: &str, expected: &str) {
    let src = format!("{kind} result=D420; scan {{ result={expression}; }}");
    let p = compile(&src).unwrap_or_else(|err| panic!("{src}: {err}"));
    assert_eq!(p.networks().count(), 1, "{src}");
    let r = p.networks().next().unwrap();
    assert_eq!(r.op, "MOV", "{src}");
    assert_eq!(r.mode, rungc::catalog::mode(kind), "{src}");
    assert_eq!(r.args, [expected, "D420"], "{src}");
    project::build(&p).unwrap();
}

#[test]
fn constant_modes_and_carry_boundaries() {
    for (k, expression, result) in [
        ("word", "65535+1", "0"),
        ("word", "0-1", "65535"),
        ("word", "(-1)/2", "32767"),
        ("word", "257*257", "513"),
        ("word", "(~0 & 31) << (2+1)", "248"),
        ("word", "(0x8000 >> 15) | (5 ^ 4)", "1"),
        ("int", "32767+1", "0"),
        ("int", "-32768-1", "-1"),
        ("int", "200*300", "-5536"),
        ("int", "-50/7", "-7"),
        ("int", "-50%7", "-1"),
        ("long", "2147483647+1", "0"),
        ("long", "-2147483648-1", "-1"),
        ("dword", "4294967295+2", "1"),
        ("dword", "~0", "4294967295"),
        ("long", "100000+2*50000", "200000"),
        ("word", "word(-5+10)", "5"),
        ("int", "int(-12.85)", "-12"),
        ("word", "word(100000)", "65535"),
        ("float", "(16777216.0 + 1.0) - 16777216.0", "0"),
        ("float", "42.7*64 + (-420*45) + 420 - (5+98)", "-15850.2"),
    ] {
        single_move(k, expression, result);
    }
}

#[test]
fn folding_keeps_scan_effects_guards_and_source_order() {
    let p = compile(
        "const size = 2*4; word data[size]=D20;
        word read() { D2++; return 2+4; }
        scan {
            const offset = size - 3;
            // Preserve the note
            if (I0) D1 = read() * (offset + 3);
            data[word(1+1)] = 4+5;
            Q0 = (4*3 == 12);
            ADD(1,2,D3);
        }",
    )
    .unwrap();
    let list = p.listing();
    assert!(
        list.contains("// Preserve the note\nLOD I0\nLCAL 1"),
        "{list}"
    );
    assert_eq!(list.matches("LCAL 1").count(), 1);
    assert!(
        list.contains(" 8 D79") && list.contains("MOV(W) 6 D79"),
        "{list}"
    );
    assert!(
        list.contains("MOV(L) 2 ") && list.contains("MOV(W) 9 D20:P15"),
        "{list}"
    );
    assert!(list.contains("LOD M8125\nOUT Q0"));
    assert!(list.contains("ADD(W) 1 2 D3"));
    project::build(&p).unwrap();
    let p = compile("bit carry=M8003; scan{ D0=65535+1; Q0=carry; }").unwrap();
    assert!(p.listing().contains("ADD(W) 65535 1 D0"));
}

#[test]
fn folding_preserves_distinct_subscript_calls_and_compound_snapshots() {
    let p = compile(
        "word a[4]=D10;
         word next(word x) { D0++; return x; }
         scan { D1=a[next(1+1)]+a[next(2+0)]; a[next(1+1)]++; }",
    )
    .unwrap();
    assert_eq!(p.listing().matches("LCAL 1").count(), 3);
    assert!(!p.listing().contains("ADD(W) 1 1"));
}

#[test]
fn folded_false_switch_cases_never_energize_a_coil() {
    for (case, default) in [("1+1==3", "0"), ("0", "1+1==3"), ("1+1==3", "4>5")] {
        let p = compile(&format!(
            "scan {{ switch(D0) {{ case 1: Q0=({case}); break; default: Q0=({default}); }} }}"
        ))
        .unwrap();
        assert_eq!(p.listing(), "LODN M8125\nOUT Q0\n");
    }
}

#[test]
fn constant_errors_include_the_statement_line() {
    for (expr, reason) in [
        ("for(word i=0;i<0;i++) D0=D1/(2-2);", "division by zero"),
        (
            "for(word i=0;i<0;i++) long n=2147483647*2;",
            "multiplication overflow",
        ),
        ("D0=D1/(2-2);", "division by zero"),
        ("D0=D1%word(0.5); Q0=M8003;", "division by zero"),
        ("long n=-2147483648 / -1;", "division overflow"),
        ("int n=-32768 % -1;", "division overflow"),
        ("long n=2147483647*2;", "multiplication overflow"),
        ("dword n=4294967295*4294967295;", "multiplication overflow"),
        (
            "float n=0.00000000000000000000000000000000000002/2;",
            "normal float range",
        ),
        (
            "float n=300000000000000000000000000000000000000.0*2;",
            "normal float range",
        ),
        ("const n=65535+1;", "expected word literal"),
    ] {
        let err = compile(&format!("scan {{\n {expr}\n}}"))
            .err()
            .unwrap()
            .to_string();
        assert!(
            err.starts_with("line 2:") && err.contains(reason),
            "{expr}: {err}"
        );
    }
}
