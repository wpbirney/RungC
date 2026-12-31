use super::vocabulary::{FC6A, KEYWORDS};
use crate::{
    backend, model,
    rungc::{Source, Symbols, TOKEN},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
};

pub(super) const TYPES: &[&str] = &[
    "variable", "function", "keyword", "type", "property", "number", "string",
];

pub(super) struct Document {
    pub version: i64,
    text: String,
    lines: Vec<usize>,
    tokens: Vec<Range<usize>>,
    positions: Vec<(usize, usize)>,
    comments: Vec<Range<usize>>,
    index: Symbols,
    error: Option<String>,
    target: Option<String>,
    memory: HashMap<String, String>,
}

impl Document {
    pub fn new(text: &str, version: i64) -> Self {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let lines: Vec<_> = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        let mut tokens = Vec::new();
        let mut positions = Vec::new();
        let (mut line, mut col, mut previous) = (0, 0, 0);
        let mut comments = Vec::new();
        for m in TOKEN.find_iter(&text) {
            let t = m.as_str();
            if t.starts_with("//") || t.starts_with("/*") {
                comments.push(m.range());
            } else if !t.trim().is_empty() {
                // Compute UTF-16 columns once, even on long generated lines.
                while lines.get(line + 1).is_some_and(|&n| n <= m.start()) {
                    line += 1;
                    previous = lines[line];
                    col = 0;
                }
                col += text[previous..m.start()].encode_utf16().count();
                previous = m.start();
                positions.push((line, col));
                tokens.push(m.range());
            }
        }
        let mut index = Symbols::default();
        let mut memory = HashMap::new();
        let mut target = None;
        let result = Source::parse(&text).and_then(|mut src| {
            target = Some(src.target().map_or(backend::DEFAULT.id, |v| v.0).to_owned());
            src.symbols = Some(&mut index);
            let (_, program) = backend::compile_input(src, backend::TARGETS)?;
            if let Ok(map) = program.memory_map() {
                for row in map.lines().skip(1) {
                    let mut fields = row.split('\t');
                    if let (Some(name), Some(kind), Some(address), Some(binding)) =
                        (fields.next(), fields.next(), fields.next(), fields.next())
                    {
                        memory.insert(name.into(), format!("{kind} {name}\n{address} ({binding})"));
                    }
                }
            }
            Ok(())
        });
        Self {
            version,
            text,
            lines,
            tokens,
            positions,
            comments,
            index,
            memory,
            target,
            error: result.err().map(|e| format!("{e:#}")),
        }
    }

    fn token(&self, i: usize) -> &str {
        self.tokens.get(i).map_or("", |r| &self.text[r.clone()])
    }

    fn line(&self, i: usize) -> &str {
        let end = self.lines.get(i + 1).map_or(self.text.len(), |n| n - 1);
        &self.text[self.lines[i]..end]
    }

    fn offset(&self, p: &Value) -> Result<usize> {
        let line = p["line"].as_u64().context("missing line")? as usize;
        let start = *self.lines.get(line).context("line outside buffer")?;
        let mut col = p["character"].as_u64().context("missing character")? as usize;
        for (i, c) in self.line(line).char_indices() {
            if col == 0 {
                return Ok(start + i);
            }
            col = col
                .checked_sub(c.len_utf16())
                .context("split UTF-16 character")?;
        }
        Ok(start + self.line(line).len())
    }

    fn range(&self, i: usize) -> Value {
        let (line, start) = self.positions[i];
        let end = start + self.token(i).encode_utf16().count();
        json!({"start":{"line":line,"character":start},"end":{"line":line,"character":end}})
    }

    pub fn diagnostics(&self) -> Value {
        let Some(message) = &self.error else {
            return json!([]);
        };
        let line = message
            .strip_prefix("line ")
            .and_then(|s| s.split(':').next()?.parse::<usize>().ok())
            .unwrap_or(1)
            .saturating_sub(1)
            .min(self.lines.len() - 1);
        let text = self.line(line);
        let end = text.encode_utf16().count();
        let start = end - text.trim_start().encode_utf16().count();
        json!([{"range":{"start":{"line":line,"character":start},"end":{"line":line,"character":end}},
            "severity":1,"source":"rungc","message":message}])
    }

    fn fc6a(&self) -> bool {
        self.target.as_deref() == Some(crate::fc6a::C24.id)
    }

    fn declarations(&self) -> impl Iterator<Item = usize> + '_ {
        self.index
            .bindings
            .iter()
            .filter_map(|(&i, &def)| (i == def).then_some(i))
    }

    fn callable(&self, i: usize) -> bool {
        self.token(i + 1) == "("
    }

    fn params(&self, i: usize) -> Vec<String> {
        let mut cursor = i + 2;
        let mut result = Vec::new();
        while !matches!(self.token(cursor), "" | ")" | "{") && self.tokens.get(cursor + 1).is_some()
        {
            result.push(format!("{} {}", self.token(cursor), self.token(cursor + 1)));
            cursor += 2;
            if self.token(cursor) != "," {
                break;
            }
            cursor += 1;
        }
        result
    }

    fn detail(&self, def: usize) -> String {
        let name = self.token(def);
        let kind = self.token(def - 1);
        if self.callable(def) {
            format!("{kind} {name}({})", self.params(def).join(", "))
        } else if !self.index.ends.contains_key(&def)
            && crate::rungc::ty(kind).is_some()
            && let Some(info) = self.memory.get(name)
        {
            format!("{info}\n{}", self.target.as_deref().unwrap_or_default())
        } else {
            format!("{kind} {name}")
        }
    }

    fn builtin(&self, i: usize) -> Option<&'static super::vocabulary::Entry> {
        if !self.fc6a() {
            return None;
        }
        let name = self.token(i);
        if self.index.actions.contains(&i) && name != "log" {
            // A guarded action is case-insensitive, even when the same spelling
            // is a distinct function in a numeric expression (e.g. sin).
            return FC6A.get(name.to_ascii_uppercase().as_str());
        }
        FC6A.get(name)
    }

    fn hover(&self, i: usize) -> Option<String> {
        let word = self.token(i);
        if let Some(&def) = self.index.bindings.get(&i) {
            return Some(self.detail(def));
        }
        if !self.fc6a() {
            return None;
        }
        if let Some(entry) = self.builtin(i) {
            return Some(format!(
                "{word}({})\n{}",
                entry.args.join(", "),
                entry.description
            ));
        }
        if model::address(word) {
            let dev = model::Device::parse(word, crate::Target::default()).ok()?;
            return Some(format!("{} {dev}\n{}", dev.kind(), crate::fc6a::C24.id));
        }
        None
    }

    fn completions(&self, at: usize) -> Value {
        let mut items = BTreeMap::new();
        for &k in KEYWORDS {
            items.insert(k, json!({"label":k,"kind":14}));
        }
        if self.fc6a() {
            for (&label, entry) in FC6A.iter() {
                items.insert(
                    label,
                    json!({"label":label,"kind":3,
                    "detail":format!("{label}({})",entry.args.join(", ")),
                    "documentation":entry.description}),
                );
            }
        }
        for def in self.declarations() {
            if def >= at || self.index.ends.get(&def).is_some_and(|&end| end <= at) {
                continue;
            }
            let name = self.token(def);
            let kind = if self.callable(def) {
                3
            } else if self.token(def - 1) == "const" {
                21
            } else {
                6
            };
            items.insert(
                name,
                json!({"label":name,"kind":kind,"detail":self.detail(def)}),
            );
        }
        Value::Array(items.into_values().collect())
    }

    fn signature(&self, at: usize) -> Option<Value> {
        let (mut depth, mut active) = (0, 0usize);
        for i in (0..at).rev() {
            match self.token(i) {
                ")" => depth += 1,
                "(" if depth > 0 => depth -= 1,
                "," if depth == 0 => active += 1,
                ";" | "{" | "}" => break,
                "(" if i > 0 => {
                    let name = self.token(i - 1);
                    let (label, args) = if let Some(def) = self
                        .declarations()
                        .find(|&d| d < i && self.token(d) == name && self.callable(d))
                    {
                        (self.detail(def), self.params(def))
                    } else {
                        if !self.fc6a() {
                            return None;
                        }
                        let entry = self.builtin(i - 1)?;
                        let args = if name.eq_ignore_ascii_case("NSET") {
                            self.nset_parameters(i + 1)
                        } else if name == "log" && self.token(i + 1).starts_with('"') {
                            vec!["message".to_owned()]
                        } else {
                            entry.args.clone()
                        };
                        (format!("{name}({})", args.join(", ")), args)
                    };
                    let params: Vec<_> = args.iter().map(|arg| json!({"label":arg})).collect();
                    return Some(json!({"signatures":[{"label":label,"parameters":params}],
                        "activeSignature":0,"activeParameter":active.min(args.len().saturating_sub(1))}));
                }
                _ => {}
            }
        }
        None
    }

    // The final operand of NSET is the destination. The preceding one to six
    // operands are scalar values or register references.
    fn nset_parameters(&self, first: usize) -> Vec<String> {
        let mut count = 1;
        let mut depth = 0;
        for i in first..self.tokens.len() {
            match self.token(i) {
                "(" | "[" => depth += 1,
                ")" | "]" if depth > 0 => depth -= 1,
                "," if depth == 0 => count += 1,
                ")" | ";" | "}" => break,
                _ => {}
            }
        }
        let mut args: Vec<_> = (1..count.clamp(2, 7))
            .map(|i| format!("value{i}"))
            .collect();
        args.push("destination".into());
        args
    }

    fn references(&self, def: usize) -> impl Iterator<Item = usize> + '_ {
        self.index
            .bindings
            .iter()
            .filter_map(move |(&i, &d)| (d == def).then_some(i))
    }

    fn rename(&self, uri: &str, def: usize, new: &str) -> Result<Value> {
        ensure!(self.error.is_none(), "fix compiler errors before renaming");
        ensure!(
            !new.is_empty()
                && !new.as_bytes()[0].is_ascii_digit()
                && new.bytes().all(|b| b == b'_' || b.is_ascii_alphanumeric()),
            "invalid identifier"
        );
        let mut updated = String::new();
        let mut last = 0;
        let mut edits = Vec::new();
        for i in self.references(def) {
            updated.push_str(&self.text[last..self.tokens[i].start]);
            updated.push_str(new);
            last = self.tokens[i].end;
            edits.push(json!({"range":self.range(i),"newText":new}));
        }
        updated.push_str(&self.text[last..]);
        let check = Self::new(&updated, self.version);
        if let Some(message) = check.error {
            bail!("rename rejected: {message}")
        }
        ensure!(
            check.index.bindings == self.index.bindings,
            "rename would change symbol resolution"
        );
        Ok(json!({"changes":{(uri):edits}}))
    }

    fn semantic_tokens(&self) -> Value {
        let mut data = Vec::new();
        let (mut line, mut col) = (0, 0);
        for i in 0..self.tokens.len() {
            let word = self.token(i);
            let kind = if let Some(&d) = self.index.bindings.get(&i) {
                if self.callable(d) { 1 } else { 0 }
            } else if word.starts_with('"') {
                6
            } else if crate::rungc::digit(word) {
                5
            } else if crate::rungc::ty(word).is_some() {
                3
            } else if KEYWORDS.contains(&word) {
                2
            } else if self.builtin(i).is_some() {
                1
            } else if self.fc6a() && model::address(word) {
                4
            } else {
                continue;
            };
            let (l, c) = self.positions[i];
            data.extend([
                l - line,
                if l == line { c - col } else { c },
                word.encode_utf16().count(),
                kind,
                0,
            ]);
            (line, col) = (l, c);
        }
        json!({"data":data})
    }

    pub fn request(&self, method: &str, p: &Value, uri: &str) -> Result<Value> {
        let location = |i| json!({"uri":uri,"range":self.range(i)});
        if method == "textDocument/semanticTokens/full" {
            return Ok(self.semantic_tokens());
        }
        if method == "textDocument/documentSymbol" {
            return Ok(Value::Array(self.declarations().map(|i|json!({
                "name":self.token(i),"kind":if self.callable(i){12}else{13},"location":location(i)
            })).collect()));
        }
        let pos = self.offset(&p["position"])?;
        let at = self.tokens.partition_point(|r| r.start < pos);
        let in_comment = self
            .comments
            .iter()
            .any(|r| r.contains(&pos) || (pos == r.end && self.text[r.clone()].starts_with("//")));
        let inside_string =
            at > 0 && self.token(at - 1).starts_with('"') && self.tokens[at - 1].end > pos;
        if in_comment || inside_string {
            return Ok(Value::Null);
        }
        if method == "textDocument/completion" {
            return Ok(self.completions(at));
        }
        if method == "textDocument/signatureHelp" {
            return Ok(json!(self.signature(at)));
        }
        let i = if self.tokens.get(at).is_some_and(|r| {
            r.start == pos
                && self
                    .token(at)
                    .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        }) {
            at
        } else if at > 0 && pos <= self.tokens[at - 1].end {
            at - 1
        } else {
            return Ok(Value::Null);
        };
        if method == "textDocument/hover" {
            return Ok(self.hover(i).map_or(Value::Null, |value|json!({"contents":{"kind":"plaintext","value":value},"range":self.range(i)})));
        }
        let Some(&def) = self.index.bindings.get(&i) else {
            return Ok(Value::Null);
        };
        Ok(match method {
            "textDocument/definition" => location(def),
            "textDocument/prepareRename" if self.error.is_none() => self.range(i),
            "textDocument/rename" => {
                self.rename(uri, def, p["newName"].as_str().context("missing newName")?)?
            }
            "textDocument/references" => Value::Array(
                self.references(def)
                    .filter(|&j| j != def || p["context"]["includeDeclaration"] == true)
                    .map(location)
                    .collect(),
            ),
            _ => Value::Null,
        })
    }
}
