use idec_cc::{Cpu, Target, backend, compile, compile_for, project};
use std::{fs, process::Command};

const HEADER: &str = "target \"idec.fc6a-c24p1ce\";";

#[test]
fn explicit_controller_preserves_existing_projects() {
    for entry in fs::read_dir("examples").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "rc") {
            continue;
        }
        let src = fs::read_to_string(&path).unwrap();
        let body = src
            .strip_prefix(HEADER)
            .unwrap_or_else(|| panic!("{} missing target", path.display()));
        let legacy = compile(body).unwrap();
        let (backend, selected) = backend::compile(&src).unwrap();
        assert_eq!(backend.id, "idec.fc6a-c24p1ce");
        assert_eq!(backend.extension, "pjw");
        assert_eq!(legacy.listing(), selected.listing(), "{}", path.display());
        assert_eq!(
            project::build(&legacy).unwrap(),
            selected.build().unwrap(),
            "{}",
            path.display()
        );
    }
}

#[test]
fn comments_lines_and_legacy_identifiers() {
    let src = format!("// header\n{HEADER} // note\nword target = D0;\nscan {{ target++; }}");
    let (_, program) = backend::compile(&src).unwrap();
    assert_eq!(
        program.listing(),
        "// header\n// note\nLOD M8125\nINC(W) D0\n"
    );

    let failed = format!("{HEADER}\nscan {{\n    Q1 = unknown;\n}}");
    assert_eq!(
        backend::compile(&failed).err().unwrap().to_string(),
        "line 3: unknown name or device 'unknown'"
    );
    let target = Target {
        cpu: Cpu::C16,
        expansion: false,
    };
    assert!(compile_for(&src, target).is_err());
}

#[test]
fn malformed_and_unsupported_targets_are_errors() {
    for (prefix, diagnostic) in [
        ("target controller;", "quoted controller ID"),
        ("target \"\";", "quoted controller ID"),
        ("target \"idec.fc6a-c24p1ce\"", "missing semicolon"),
        (
            "// header\ntarget \"unknown.plc\";",
            "line 2: unsupported target 'unknown.plc'",
        ),
        (
            &format!("{HEADER}\n{HEADER}"),
            "line 2: target must appear once",
        ),
        (
            &format!("bit start = I0;\n{HEADER}"),
            "line 2: target must appear once",
        ),
    ] {
        let src = format!("{prefix}\nscan {{ Q1 = I0; }}");
        let error = backend::compile(&src).err().expect(prefix).to_string();
        assert!(error.contains(diagnostic), "{error}");
        assert!(compile(&src).is_err());
    }
}

#[test]
fn cli_lists_targets_and_rejects_unknown_before_output() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_idec-cc"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap()
    };
    let targets = run(&["targets"]);
    assert!(targets.status.success());
    assert!(
        String::from_utf8(targets.stdout)
            .unwrap()
            .contains("idec.fc6a-c24p1ce")
    );
    fs::write(
        dir.path().join("unknown.rc"),
        "target \"unknown.plc\"; scan { Q1 = I0; }",
    )
    .unwrap();
    for action in ["build", "list", "verify"] {
        let res = run(&[action, "unknown.rc"]);
        assert!(!res.status.success());
        assert!(
            String::from_utf8(res.stderr)
                .unwrap()
                .contains("unsupported target")
        );
    }
    assert!(!dir.path().join("build").exists());
}
