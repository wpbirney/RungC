use flate2::{Compression, write::GzEncoder};
use rungc::{
    compile, coverage,
    project::{self, Members, SUB},
    verify,
};
use std::{fs, io::Write, path::Path, process::Command};

fn archive(payload: &[u8]) -> Vec<u8> {
    let mut z = GzEncoder::new(vec![], Compression::best());
    z.write_all(payload).unwrap();
    z.finish().unwrap()
}

#[test]
fn corrupt_projects() {
    for raw in [
        b"".as_slice(),
        b"0,a,,3\nxy",
        b"1,x,,1\nx\n",
        b"0,a,,0\n\n1,a,,1\nx\n",
        b"0,a,,67108865\n",
    ] {
        assert!(project::members(&archive(raw)[..]).is_err());
    }
    assert!(project::members(&b"invalid"[..]).is_err());
    let mut files = Members::new();
    assert!(project::code(&files).is_err());
    files.insert("x.cod".into(), vec![]);
    assert!(project::code(&files).is_err());
    files.insert("x.cod".into(), vec![1]);
    files.insert(SUB.into(), b"no cache".to_vec());
    assert!(
        verify::check(&files, &compile("scan{M0=I0;}").unwrap())
            .unwrap_err()
            .to_string()
            .contains("mismatch")
    );
    files.insert("another.COD".into(), vec![1]);
    assert!(project::code(&files).is_err());
}

fn build(src: &str) -> Members {
    project::members(&project::build(&compile(src).unwrap()).unwrap()[..]).unwrap()
}

#[test]
fn editable_ladder_only() {
    let template = project::members(project::TEMPLATE).unwrap();
    for entry in fs::read_dir("examples").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|s| s != "rc") {
            continue;
        }
        let src = fs::read_to_string(&path).unwrap();
        let files = build(&src);
        assert!(
            template
                .keys()
                .filter(|k| !k.starts_with("Subroutines/"))
                .all(|k| files.contains_key(k))
        );
        assert_eq!(files["build.bmk"], template["build.bmk"]);
        assert_eq!(files["Subroutines/0 RungC Runtime.bmk"], [0, 0]);
        assert_eq!(&files[SUB][119..135], b"\x0f0 RungC Runtime");
        assert_eq!(
            files
                .keys()
                .filter(|k| k.starts_with("Subroutines/0 "))
                .count(),
            2
        );
        assert!(
            !files
                .keys()
                .any(|k| [".sip", ".cod", ".cmt"].iter().any(|s| k.ends_with(s)))
        );
        assert_eq!(
            compile(&src)
                .unwrap()
                .networks()
                .filter(|r| r.op == "SCRPT")
                .count(),
            src.matches("SCRPT(").count()
        );
    }
}

#[test]
fn geometry_and_comments() {
    let files = build("scan{M0=I0;}");
    let data = &files[SUB];
    assert_eq!(data.len(), 324);
    assert_eq!(&data[135..139], &1u32.to_le_bytes());
    assert_eq!(&data[162..166], &11u32.to_le_bytes());
    assert_eq!(&data[320..], &85u32.to_le_bytes());
    let files = build("scan{M0=I0 || I1;}");
    let data = &files[SUB];
    assert_eq!(&data[data.len() - 4..], &153u32.to_le_bytes());
    let files = build("bit fan=Q1; scan{ /* a & b < c */ if(I4 && I1 && Q4)fan=1; }");
    assert!(String::from_utf8_lossy(&files[SUB]).contains("a &amp; b &lt; c</KEY>"));
    assert!(String::from_utf8_lossy(&files["build.tag"]).contains("Name=\"Q0001\" Tag=\"fan\""));
}

#[test]
fn coverage_matches_documentation() {
    assert_eq!(
        coverage::report(Path::new("examples")).unwrap(),
        include_str!("../docs/coverage.md")
    );
    assert_eq!(
        coverage::catalog()
            .lines()
            .nth(1)
            .unwrap()
            .split_whitespace()
            .count(),
        186
    );
}

#[test]
fn standalone_cli() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_rungc"))
            .env("PATH", "")
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap()
    };
    let src = "scan{if(I4 && I1 && Q4) Q1=1;}";
    fs::write(dir.path().join("sample.rc"), src).unwrap();
    let list = run(&["list", "sample.rc"]);
    assert_eq!(list.stdout, b"LOD I4\nAND I1\nAND Q4\nOUT Q1\n");
    for op in ["compile", "build"] {
        let res = run(&[op, "sample.rc", "-o", "out"]);
        assert!(res.status.success());
        assert_eq!(res.stdout, b"out/sample.pjw (rungs 1, sections 1)\n")
    }
    assert!(run(&["inspect", "out/sample.pjw"]).status.success());
    let input = dir.path().join("out/source.pjw");
    fs::write(&input, src).unwrap();
    let conflict = run(&["build", "out/source.pjw", "-o", "out"]);
    assert!(!conflict.status.success());
    assert_eq!(
        conflict.stderr,
        b"rungc: output would overwrite the source\n"
    );
    assert_eq!(fs::read_to_string(input).unwrap(), src);
    let pjw = archive(b"0,a.cod,,3\nabc\n");
    fs::write(dir.path().join("test.pjw"), pjw).unwrap();
    let args = ["inspect", "test.pjw", "--extract-cod", "test.cod"];
    assert!(run(&args).status.success());
    assert_eq!(fs::read(dir.path().join("test.cod")).unwrap(), b"abc");
    assert!(!run(&args).status.success());
}

#[test]
fn deep_expressions() {
    let src = |n| format!("scan{{Q1={}I1;}}", "!".repeat(n));
    assert_eq!(compile(&src(989)).unwrap().listing(), "LODN I1\nOUT Q1\n");
    assert_eq!(
        compile(&src(990)).err().unwrap().to_string(),
        "line 1: program too deeply nested"
    );
}

#[test]
fn call_reserves_two_columns_and_splits_only_when_needed() {
    for count in [7, 8] {
        let gate = (0..count)
            .map(|i| format!("I{i}"))
            .collect::<Vec<_>>()
            .join(" && ");
        let p = compile(&format!(
            "void enable() {{ Q1=1; }} scan {{ if ({gate}) enable(); }}"
        ))
        .unwrap();
        let runtime = &p.sections[0];
        assert_eq!(runtime.len(), count - 6);
        assert_eq!(runtime.last().unwrap().op, "LCAL");
        assert_eq!(runtime.last().unwrap().tests.len(), 7);
        if count == 8 {
            assert_eq!(runtime[0].listing(), ["LOD I0", "AND I1", "OUT M7997"]);
            assert!(p.listing().contains("LOD M7997\nAND I2"));
        }
        project::build(&p).unwrap();
    }
}

#[test]
fn split_at_preset_contacts() {
    let src = "scan{if (I0 && I1 && I2 && CC_GE(C1,2)) D0=D1+8;}";
    assert_eq!(
        compile(src).unwrap().listing(),
        "LOD I0\nAND I1\nOUT M7997\n\nLOD M7997\nAND I2\nCC>= C1 2\nADD(W) D1 8 D0\n"
    );
    assert_eq!(
        compile("scan{if(10ising(I0)) Q1=1;}")
            .err()
            .unwrap()
            .to_string(),
        "line 1: expected ), got ising"
    );
}
