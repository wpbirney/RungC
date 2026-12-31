use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, Read, Write},
};

const URI: &str = "file:///tmp/source%20name.rc";

fn call(id: usize, method: &str, line: usize, col: usize) -> Value {
    json!({"id":id, "method":format!("textDocument/{method}"),"params":{
        "textDocument":{"uri":URI},"position":{"line":line,"character":col}}})
}

fn open(src: &str) -> Value {
    json!({"method":"textDocument/didOpen","params":{"textDocument":{
        "uri":URI,"languageId":"rungc","version":1,"text":src}}})
}

fn session(msgs: Vec<Value>) -> Vec<Value> {
    let mut input = Vec::new();
    for mut msg in std::iter::once(json!({"id":"init","method":"initialize","params":{}}))
        .chain(msgs)
        .chain([
            json!({"method":"shutdown","id":999}),
            json!({"method":"exit"}),
        ])
    {
        msg["jsonrpc"] = json!("2.0");
        let data = msg.to_string();
        write!(input,"Content-Type: application/vscode-jsonrpc; charset=utf-8\r\ncontent-length: {}\r\n\r\n{}",data.len(),data).unwrap();
    }
    let mut out = vec![];
    rungc::lsp::serve(input.as_slice(), &mut out).unwrap();
    let mut out = out.as_slice();
    let mut results = vec![];
    while !out.is_empty() {
        let mut header = String::new();
        out.read_line(&mut header).unwrap();
        let size = header
            .strip_prefix("Content-Length: ")
            .unwrap()
            .trim()
            .parse::<usize>()
            .unwrap();
        assert_eq!(&out[..2], b"\r\n");
        out = &out[2..];
        let mut body = vec![0; size];
        out.read_exact(&mut body).unwrap();
        let response: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(response["jsonrpc"], "2.0");
        results.push(response);
    }
    let init = results.remove(0);
    assert_eq!(init["id"], "init");
    assert_eq!(
        init["result"]["capabilities"]["textDocumentSync"]["change"],
        1
    );
    let shutdown = results.pop().unwrap();
    assert_eq!(shutdown["id"], 999);
    assert_eq!(shutdown["result"], Value::Null);
    results
}

#[test]
fn diagnostics_are_versioned_and_cleared_on_edit_and_close() {
    let change = |version, src: &str| {
        json!({"method":"textDocument/didChange","params":{
            "textDocument":{"uri":URI,"version":version},"contentChanges":[{"text":src}]}
        })
    };
    let r = session(vec![
        open("scan {\r\n    M0 = typo;\r\n}"),
        change(2, "scan {M0 = I1;}"),
        change(1, "scan {M0 = stale;}"),
        json!({"id":2,"method":"unimplemented"}),
        json!({"method":"textDocument/didClose","params":{"textDocument":{"uri":URI}}}),
        call(3, "hover", 0, 2),
    ]);
    assert_eq!(r.len(), 5);
    let diag = &r[0]["params"]["diagnostics"][0];
    assert_eq!(diag["range"]["start"], json!({"line":1,"character":4}));
    assert!(diag["message"].as_str().unwrap().contains("typo"));
    assert_eq!(r[1]["params"]["version"], 2);
    assert_eq!(r[1]["params"]["diagnostics"], json!([]));
    assert_eq!(r[2]["error"]["code"], -32601);
    assert_eq!(r[3]["params"]["diagnostics"], json!([]));
    assert_eq!(r[4]["error"]["code"], -32602);
}

#[test]
fn scoped_navigation_rename_and_memory_hover_use_the_compiler() {
    let src = "float value;\nword clamp(word n){ return n; }\nword copy(word n){ return n; }\nscan { /*🧰*/ value = float(clamp(2)); }";
    let mut refs = call(2, "references", 1, 27);
    refs["params"]["context"] = json!({"includeDeclaration":true});
    let mut rename = call(3, "rename", 1, 27);
    rename["params"]["newName"] = json!("sample");
    let mut invalid = rename.clone();
    invalid["id"] = json!(4);
    invalid["params"]["newName"] = json!("value");
    let r = session(vec![
        open(src),
        call(1, "hover", 3, 15),
        refs,
        rename,
        invalid,
        call(5, "definition", 3, 29),
        call(6, "prepareRename", 1, 27),
        call(7, "documentSymbol", 0, 0),
        call(8, "semanticTokens/full", 0, 0),
    ]);
    assert_eq!(r[0]["params"]["diagnostics"], json!([]));
    let hover = &r[1]["result"];
    assert!(
        hover["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("D0..D1 (auto")
    );
    assert_eq!(hover["range"]["start"]["character"], 14);
    assert_eq!(r[2]["result"].as_array().unwrap().len(), 2);
    let edits = r[3]["result"]["changes"][URI].as_array().unwrap();
    assert_eq!(edits.len(), 2);
    assert!(
        edits
            .iter()
            .all(|e| e["range"]["start"]["line"] == 1 && e["newText"] == "sample")
    );
    assert!(
        r[4]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("rename rejected")
    );
    assert_eq!(r[5]["result"]["range"]["start"]["line"], 1);
    assert_eq!(r[6]["result"]["start"]["character"], 27);
    assert_eq!(r[7]["result"].as_array().unwrap().len(), 5);
    let data = r[8]["result"]["data"].as_array().unwrap();
    assert!(data.len() > 10 && data.len().is_multiple_of(5));
}

#[test]
fn completions_and_signature_help_work_on_unfinished_calls() {
    let src = "word sensor;\nword addTwo(word a, word b) {return a+b;}\nscan {sensor = addTwo(addTwo(1,2), ";
    let r = session(vec![
        open(src),
        call(1, "completion", 2, 100),
        call(2, "signatureHelp", 2, 100),
        open("target \"other\";\nscan {"),
        call(3, "completion", 1, 6),
        open("scan{when(I0) TIM(T1, "),
        call(4, "signatureHelp", 0, 90),
    ]);
    let labels = |i: usize, name: &str| {
        r[i]["result"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == name)
    };
    for name in ["sensor", "addTwo", "log", "TIM", "CMP_EQ", "CC_GE", "SFTL"] {
        assert!(labels(1, name), "{name}")
    }
    for name in ["a", "b", "RAMPL", "LRET", "LOD", "END"] {
        assert!(!labels(1, name), "{name}")
    }
    assert_eq!(r[2]["result"]["activeParameter"], 1);
    assert_eq!(
        r[2]["result"]["signatures"][0]["label"],
        "word addTwo(word a, word b)"
    );
    assert!(!labels(4, "TIM"));
    assert_eq!(
        r[6]["result"]["signatures"][0]["label"],
        "TIM(timer, preset)"
    );
}

#[test]
fn rename_deduplicates_expansion_and_excludes_text_and_other_loops() {
    let src =
        "scan {\nfor(word i=0;i<3;i++){D0+=i;}\nfor(word i=0;i<2;i++){D1+=i;}\nlog(\"i\"); // i\n}";
    let mut rename = call(1, "rename", 1, 9);
    rename["params"]["newName"] = json!("idx");
    let r = session(vec![
        open(src),
        rename,
        call(2, "hover", 3, 6),
        call(3, "completion", 3, 14),
    ]);
    assert_eq!(r[0]["params"]["diagnostics"], json!([]));
    let edits = r[1]["result"]["changes"][URI].as_array().unwrap();
    assert_eq!(edits.len(), 4);
    assert!(edits.iter().all(|e| e["range"]["start"]["line"] == 1));
    assert!(r[2]["result"].is_null() && r[3]["result"].is_null());
}

#[test]
fn editor_uses_parser_context_for_logger_names_and_case_insensitive_actions() {
    let r = session(vec![
        open("scan {word rcLogDone=5; log(\"test\"); D0=rcLogDone;}"),
        call(1, "hover", 0, 42),
        open("scan {when (I0) tim(T1, 50);}"),
        call(2, "hover", 0, 17),
        call(3, "signatureHelp", 0, 24),
        open("float v; scan {v=sin(0.0); when(I0) sin(D0,D2);}"),
        call(4, "signatureHelp", 0, 21),
        call(5, "signatureHelp", 0, 43),
    ]);
    for i in [0, 2, 5] {
        assert_eq!(r[i]["params"]["diagnostics"], json!([]));
    }
    assert_eq!(r[1]["result"]["contents"]["value"], "word rcLogDone");
    assert!(
        r[3]["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("100 ms")
    );
    assert_eq!(
        r[4]["result"]["signatures"][0]["label"],
        "tim(timer, preset)"
    );
    assert_eq!(r[6]["result"]["signatures"][0]["label"], "sin(value)");
    assert_eq!(
        r[7]["result"]["signatures"][0]["label"],
        "sin(register, destination)"
    );
}

#[test]
fn variadic_signature_tracks_the_final_destination() {
    let indexed = "word history[4]; scan {NSET(history[(1 + 1)], 20, 30, D0);}";
    let r = session(vec![
        open("scan {NSET(10, 20, 30, D0);}"),
        call(1, "signatureHelp", 0, 19),
        call(2, "signatureHelp", 0, 24),
        open(indexed),
        call(3, "signatureHelp", 0, indexed.find("30").unwrap()),
    ]);
    assert_eq!(
        r[1]["result"]["signatures"][0]["label"],
        "NSET(value1, value2, value3, destination)"
    );
    assert_eq!(r[1]["result"]["activeParameter"], 2);
    assert_eq!(r[2]["result"]["activeParameter"], 3);
    assert_eq!(r[3]["params"]["diagnostics"], json!([]));
    assert_eq!(r[4]["result"], r[1]["result"]);
}

#[test]
fn every_example_opens_without_diagnostics() {
    for dir in ["examples", "examples/logging"] {
        for f in fs::read_dir(dir).unwrap() {
            let path = f.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "rc") {
                continue;
            }
            let src = fs::read_to_string(&path).unwrap();
            let r = session(vec![
                open(&src),
                call(1, "documentSymbol", 0, 0),
                call(2, "semanticTokens/full", 0, 0),
            ]);
            assert_eq!(r[0]["params"]["diagnostics"], json!([]), "{path:?}");
            assert!(r[1]["result"].is_array() && r[2]["result"]["data"].is_array());
        }
    }
}
