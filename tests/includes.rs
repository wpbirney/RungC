use rungc::{backend, compile_file};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rungc"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn error(path: &Path) -> String {
    backend::compile_file(path)
        .err()
        .expect("should fail")
        .to_string()
}

#[test]
fn nested_files_match_inline_source_for_both_apis_and_cli() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("program");
    fs::create_dir_all(root.join("lib")).unwrap();
    let entry = root.join("main.rc");
    fs::write(
        &entry,
        r#"target "idec.fc6a-c24p1ce";
#include "lib/count.rc"
scan {
    increment();
    Q0 = total > 0;
}"#
        .replace('\n', "\r\n"),
    )
    .unwrap();
    fs::write(
        root.join("lib/count.rc"),
        r#"import "../my devices.rc";
void increment() {
    // Count active scans
    if (enabled) total++;
}"#
        .replace('\n', "\r"),
    )
    .unwrap();
    fs::write(
        root.join("my devices.rc"),
        "bit enabled = I1;\nword total; // Retained count",
    )
    .unwrap();
    let inline = r#"target "idec.fc6a-c24p1ce";
bit enabled = I1;
word total; // Retained count
void increment() {
    // Count active scans
    if (enabled) total++;
}
scan {
    increment();
    Q0 = total > 0;
}"#;
    let (_, expected) = backend::compile(inline).unwrap();
    let (target, actual) = backend::compile_file(&entry).unwrap();
    assert_eq!(target.id, backend::DEFAULT.id);
    assert_eq!(actual.listing(), expected.listing());
    assert_eq!(actual.memory_map().unwrap(), expected.memory_map().unwrap());
    assert_eq!(actual.build().unwrap(), expected.build().unwrap());
    let typed = compile_file(&entry).unwrap();
    let inc = typed.networks().find(|r| r.op == "INC").unwrap();
    assert_eq!(inc.line, 4);
    assert!(inc.file.as_ref().unwrap().ends_with("lib/count.rc"));
    for (op, expected) in [
        ("map", expected.memory_map().unwrap()),
        ("list", &expected.listing()),
    ] {
        let out = run(dir.path(), &[op, "program/main.rc"]);
        assert_eq!(out.stdout, expected.as_bytes());
    }
    let built = run(dir.path(), &["build", "program/main.rc"]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert_eq!(
        fs::read(dir.path().join("build/main.pjw")).unwrap(),
        expected.build().unwrap()
    );
}

#[test]
fn statements_expand_on_every_use_and_comments_and_strings_are_inert() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("step.rc"),
        "/* Count */ import++; // no final newline",
    )
    .unwrap();
    fs::write(
        root.join("main.rc"),
        r##"/*
#include "missing.rc"
*/
word import;
// import "unreadable.rc";
scan {
    log("#include");
    #include "step.rc" // First
    import "step.rc";
    Q0 = import == 2;
}"##,
    )
    .unwrap();
    let program = compile_file(root.join("main.rc")).unwrap();
    let comments: Vec<_> = program
        .networks()
        .filter(|r| r.op == "INC")
        .map(|r| r.comment.as_str())
        .collect();
    assert_eq!(
        comments,
        ["First\nCount\nno final newline", "Count\nno final newline"]
    );
    let result = run(root, &["sim", "main.rc", "--watch", "import,Q0"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let trace = String::from_utf8(result.stdout).unwrap();
    assert!(
        trace.contains("import=2") && trace.contains("Q0=1"),
        "{trace}"
    );
}

#[test]
fn diagnostics_retain_local_lines_in_both_directions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let entry = root.join("main.rc");
    let child = root.join("logic.rc");
    fs::write(&entry, "scan {\n#include \"logic.rc\"\nQ0 = typo;\n}").unwrap();
    for (text, why) in [
        ("\n\nQ1 = missing;", "unknown name"),
        ("\n\nQ1 = missing", "unknown name"),
        ("\n\nQ1 = I0", "missing semicolon"),
        ("\n\nD0 = 5 / 0;", "division by zero"),
        ("\n\nwhen (I0) { when(I1) OUT(Q1); }", "parallel outputs"),
        (
            "\n\nfor (word i = 0; i < 0; i++) { D0 = 1 / (1-1); }",
            "division by zero",
        ),
    ] {
        fs::write(&child, text).unwrap();
        let err = error(&entry);
        assert!(
            err.contains("logic.rc: line 3:") && err.contains(why) && !err.contains("main.rc"),
            "{err}"
        );
    }
    fs::write(&child, "\n\n\nQ1 = I0;").unwrap();
    assert!(error(&entry).contains("main.rc: line 3: unknown name"));
    fs::write(&entry, "#include \"logic.rc\"\nscan { extra++; }").unwrap();
    fs::write(&child, "word low[7900]; word high[46000];\nword extra;").unwrap();
    assert!(error(&entry).contains("logic.rc: line 2: cannot allocate"));
}

#[test]
fn invalid_directives_and_nested_targets_fail_without_output() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let entry = root.join("main.rc");
    fs::write(root.join("part.rc"), "target \"idec.fc6a-c24p1ce\";").unwrap();
    for (line, why) in [
        ("#include <part.rc>", "expected #include"),
        ("#include \"\"", "expected #include"),
        ("#include \"part.rc\" extra", "unexpected text"),
        ("import \"part.rc\"", "missing semicolon"),
        (
            "#include \"part.rc\"",
            "part.rc: line 1: target must appear once",
        ),
        ("#include \"missing.rc\"", "line 2: include"),
    ] {
        fs::write(&entry, format!("\n{line}\nscan {{ Q0 = I0; }}")).unwrap();
        let err = error(&entry);
        assert!(err.contains(why), "{err}");
    }
    fs::write(&entry, "target \"unknown\";\n#include \"part.rc\"").unwrap();
    fs::write(root.join("part.rc"), "scan { Q0 = nonsense; }").unwrap();
    for op in ["build", "verify"] {
        let result = run(root, &[op, "main.rc"]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("unsupported target"));
    }
    assert!(!root.join("build").exists());
    for src in ["#include \"part.rc\"", "import \"part.rc\";"] {
        assert!(
            backend::compile(src)
                .err()
                .unwrap()
                .to_string()
                .contains("compile_file")
        );
    }
}

#[test]
fn aliases_cannot_hide_cycles_or_overwrite_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let entry = root.join("main.rc");
    let child = root.join("part.rc");
    fs::write(&entry, "#include \"part.rc\"").unwrap();
    fs::write(&child, "\nimport \"alias.rc\";").unwrap();
    std::os::unix::fs::symlink("main.rc", root.join("alias.rc")).unwrap();
    let err = error(&entry);
    for part in [
        "main.rc: line 1",
        "part.rc: line 2",
        "alias.rc",
        "circular include",
    ] {
        assert!(err.contains(part), "{err}");
    }
    let body = "scan { Q0 = I0; }";
    fs::write(&child, body).unwrap();
    fs::hard_link(&child, root.join("main.pjw")).unwrap();
    for out in [".", "new/.."] {
        let result = run(root, &["build", "main.rc", "-o", out]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("overwrite"));
        assert_eq!(fs::read_to_string(&child).unwrap(), body);
    }
}

#[test]
fn split_fan_example_runs_as_one_program() {
    let result = run(
        Path::new("examples/multifile"),
        &["sim", "fan.rc", "fan.sim"],
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("assertions=2"));
}

#[test]
fn bounds_deep_and_repeated_expansion() {
    let dir = tempfile::tempdir().unwrap();
    let path = |n| dir.path().join(format!("{n}.rc"));
    for i in 0..64 {
        fs::write(path(i), format!("#include \"{}.rc\"", i + 1)).unwrap();
    }
    fs::write(path(64), "scan { Q0 = I0; }").unwrap();
    assert!(error(&path(0)).contains("include nesting"));
    compile_file(path(1)).unwrap();
    for i in 0..13 {
        fs::write(path(i), format!("#include \"{}.rc\"\n", i + 1).repeat(2)).unwrap();
    }
    fs::write(path(13), "").unwrap();
    assert!(error(&path(0)).contains("4096 includes"));
}
