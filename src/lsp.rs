//! Single-document RungC language services over LSP 3.17 stdio.
//! The only input to the compiler is the open editor buffer.
mod document;
mod vocabulary;

use anyhow::{Context, Result, ensure};
use document::Document;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{BufRead, Read, Write},
};

fn read(input: &mut impl BufRead) -> Result<Option<Value>> {
    let mut length = None;
    let mut left = 8192;
    loop {
        let mut line = String::new();
        let n = input.by_ref().take(left).read_line(&mut line)?;
        if n == 0 && left == 8192 {
            return Ok(None);
        }
        ensure!(line.ends_with('\n'), "invalid LSP header");
        left -= n as u64;
        if line.trim().is_empty() {
            break;
        }
        let (key, value) = line.split_once(':').context("invalid LSP header")?;
        if key.eq_ignore_ascii_case("Content-Length") {
            length = Some(value.trim().parse::<usize>()?);
        }
    }
    let n = length.context("missing Content-Length")?;
    ensure!(n <= 16 * 1024 * 1024, "LSP message too large");
    let mut data = vec![0; n];
    input.read_exact(&mut data)?;
    Ok(Some(serde_json::from_slice(&data)?))
}

fn send(out: &mut impl Write, msg: Value) -> Result<()> {
    let data = serde_json::to_vec(&msg)?;
    write!(out, "Content-Length: {}\r\n\r\n", data.len())?;
    out.write_all(&data)?;
    out.flush()?;
    Ok(())
}

fn capabilities() -> Value {
    json!({"capabilities":{
        "positionEncoding":"utf-16",
        "textDocumentSync":{"openClose":true,"change":1},
        "hoverProvider":true,
        "completionProvider":{},
        "signatureHelpProvider":{"triggerCharacters":["(",","]},
        "definitionProvider":true,
        "referencesProvider":true,
        "renameProvider":{"prepareProvider":true},
        "documentSymbolProvider":true,
        "semanticTokensProvider":{"legend":{"tokenTypes":document::TYPES,"tokenModifiers":[]},"full":true}
    },"serverInfo":{"name":"rungc","version":env!("CARGO_PKG_VERSION")}})
}

pub fn serve(mut input: impl BufRead, mut out: impl Write) -> Result<()> {
    let mut docs = HashMap::<String, Document>::new();
    let mut initialized = false;
    let mut shutdown = false;
    while let Some(msg) = read(&mut input)? {
        let Some(method) = msg["method"].as_str() else {
            continue;
        };
        let p = &msg["params"];
        let td = &p["textDocument"];
        let uri = td["uri"].as_str().unwrap_or_default();
        if method == "exit" {
            ensure!(shutdown, "exit before shutdown");
            break;
        }
        if let Some(id) = msg.get("id") {
            let error = |code: i32, message: &str| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}});
            let response = if shutdown || (initialized && method == "initialize") {
                error(-32600, "invalid server state")
            } else if method == "initialize" {
                initialized = true;
                json!({"jsonrpc":"2.0","id":id,"result":capabilities()})
            } else if !initialized {
                error(-32002, "server not initialized")
            } else if method == "shutdown" {
                shutdown = true;
                json!({"jsonrpc":"2.0","id":id,"result":null})
            } else if !matches!(
                method,
                "textDocument/hover"
                    | "textDocument/completion"
                    | "textDocument/definition"
                    | "textDocument/references"
                    | "textDocument/rename"
                    | "textDocument/prepareRename"
                    | "textDocument/signatureHelp"
                    | "textDocument/documentSymbol"
                    | "textDocument/semanticTokens/full"
            ) {
                error(-32601, "method not found")
            } else if let Some(doc) = docs.get(uri) {
                match doc.request(method, p, uri) {
                    Ok(v) => json!({"jsonrpc":"2.0","id":id,"result":v}),
                    Err(e) => error(-32602, &e.to_string()),
                }
            } else {
                error(-32602, "document is not open")
            };
            send(&mut out, response)?;
            continue;
        }
        if !initialized || shutdown || uri.is_empty() {
            continue;
        }
        let text = match method {
            "textDocument/didOpen" => td["text"].as_str(),
            "textDocument/didChange" => {
                let Some(old) = docs.get(uri) else { continue };
                if td["version"].as_i64().is_some_and(|v| v <= old.version) {
                    continue;
                }
                p["contentChanges"]
                    .as_array()
                    .and_then(|a| a.last())
                    .filter(|v| v.get("range").is_none())
                    .and_then(|v| v["text"].as_str())
            }
            "textDocument/didClose" => {
                docs.remove(uri);
                send(
                    &mut out,
                    json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics",
                    "params":{"uri":uri,"diagnostics":[]}}),
                )?;
                continue;
            }
            _ => continue,
        };
        if let Some(text) = text {
            let doc = Document::new(text, td["version"].as_i64().unwrap_or(0));
            send(
                &mut out,
                json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics",
                "params":{"uri":uri,"version":doc.version,"diagnostics":doc.diagnostics()}}),
            )?;
            docs.insert(uri.to_owned(), doc);
        }
    }
    Ok(())
}
