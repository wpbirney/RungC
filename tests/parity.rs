//! Reference CLI outputs captured from the last Python revision, e4d5268.

use rungc::compile;
use sha2::{Digest, Sha256};
use std::fs;

fn hash(data: impl AsRef<[u8]>) -> String {
    Sha256::digest(data)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

#[test]
fn python_reference() {
    let mut failures = vec![];
    let mut ok = 0;
    let mut errors = 0;
    for (i, line) in include_str!("fixtures/python.jsonl").lines().enumerate() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let name = v["example"].as_str().unwrap_or("inline");
        let src = v["source"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| fs::read_to_string(format!("examples/{name}")).unwrap());
        let label = format!("{} {name}", i + 1);
        match compile(&src) {
            Ok(mut p) => {
                if let Some(e) = v["error"].as_str() {
                    failures.push(format!("{label} accepted, expected {e}"));
                    continue;
                }
                // The reference predates the scan title. Restore only its name
                // before comparing the complete listing and project hashes.
                assert_eq!(
                    p.sections.replace_index(0, "0 Subroutine".into()).unwrap(),
                    "0 RungC Runtime"
                );
                if hash(p.listing()) != v["listing"] {
                    failures.push(format!("{label} listing mismatch"))
                }
                let bytes = rungc::project::build(&p).unwrap();
                if hash(&bytes) != v["pjw"] {
                    failures.push(format!("{label} PJW mismatch"));
                }
                ok += 1;
            }
            Err(e) => {
                if v["error"].as_str() != Some(e.to_string().as_str()) {
                    failures.push(format!("{label}: {e}, expected {}", v["error"]))
                }
                errors += 1;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!((ok, errors), (127, 176));
}
