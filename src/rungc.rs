//! Shared RungC syntax. Device names and instruction calls belong to each controller.

use crate::include::{Location, SourceFiles};
use anyhow::{Result, bail, ensure};
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};

pub const MODES: &[&str] = &["word", "int", "dword", "long", "float"];

pub(crate) static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?s)"[^"\\\r\n]*"|"#,
        r"//[^\n]*|/\*.*?\*/|[ \t\r\n\x0b\x0c]+|",
        r"0[xX][a-fA-F0-9]+|[0-9]+\.[0-9]+|[0-9]+|",
        r"[A-Za-z_][A-Za-z_0-9]*(?:\.[0-9]+)?|",
        r"\+\+|--|&&|\|\||==|!=|<=|>=|<<|>>|[+*/%&|^\-]=|.",
    ))
    .unwrap()
});

pub fn ty(t: &str) -> Option<&'static str> {
    if t == "bit" {
        Some("bit")
    } else {
        MODES.iter().copied().find(|&k| k == t)
    }
}

pub fn digit(t: &str) -> bool {
    t.as_bytes().first().is_some_and(u8::is_ascii_digit)
}

pub fn precedence(op: &str) -> u8 {
    match op {
        "||" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" => 6,
        "!=" => 6,
        "<" => 7,
        "<=" => 7,
        ">" => 7,
        ">=" => 7,
        "<<" => 8,
        ">>" => 8,
        "+" => 9,
        "-" => 9,
        "*" => 10,
        "/" => 10,
        "%" => 10,
        _ => 0,
    }
}

/// Token positions include the source header, so comments and diagnostics keep
/// their original line numbers. The backend starts at the first declaration.
#[derive(Default)]
pub struct Source<'a> {
    target: Option<(&'a str, Location)>,
    tokens: Vec<(&'a str, Location)>,
    pub pos: usize,
    pub notes: HashMap<usize, Vec<String>>,
    pub pending: Vec<String>,
    pub nesting: usize,
}

impl<'a> Source<'a> {
    pub fn parse(src: &'a str) -> Result<Self> {
        let mut p = Self::default();
        let end = p.lex(
            src,
            Location {
                file: None,
                number: 1,
            },
        );
        let header = p.tokens.len();
        p.finish(header, end)
    }

    pub fn from_files(files: &'a SourceFiles) -> Result<Self> {
        let mut p = Self::default();
        // Only the entry file before its first directive may declare a target.
        let mut header = 0;
        let mut end = Location::default();
        for (i, piece) in files.pieces.iter().enumerate() {
            end = p.lex(&piece.text, piece.start.clone());
            if i == 0 {
                header = p.tokens.len();
            }
        }
        p.finish(header, end)
    }

    fn lex(&mut self, src: &'a str, mut line: Location) -> Location {
        for m in TOKEN.find_iter(src) {
            let t = m.as_str();
            if t.starts_with("//") || t.starts_with("/*") {
                let text = if let Some(line) = t.strip_prefix("//") {
                    line
                } else {
                    &t[2..t.len() - 2]
                };
                let note = text
                    .lines()
                    .map(|s| s.trim().strip_prefix('*').unwrap_or(s).trim())
                    .collect::<Vec<_>>()
                    .join("\n");

                let mut i = self.tokens.len();
                if i > 0
                    && self.tokens[i - 1].1.same_line(&line)
                    && matches!(self.tokens[i - 1].0, ";" | "}")
                {
                    i -= 1
                }
                if !note.trim().is_empty() {
                    self.notes
                        .entry(i)
                        .or_default()
                        .push(note.trim().to_owned())
                }
            } else if !t.trim().is_empty() {
                self.tokens.push((t, line.clone()))
            }
            line.number += t.matches('\n').count();
        }
        line
    }

    fn finish(mut self, header: usize, end: Location) -> Result<Self> {
        self.tokens.push(("", end));

        if header > 0 && self.token() == "target" {
            let line = self.line();
            self.take()?;
            let Some(id) = self.tokens[..header]
                .get(1)
                .and_then(|(t, _)| t.strip_prefix('"'))
                .and_then(|t| t.strip_suffix('"'))
                .filter(|id| !id.is_empty())
            else {
                bail!("{line}: expected a quoted controller ID after target");
            };
            self.take()?;
            ensure!(
                header >= 3 && self.accept(";"),
                "{line}: missing semicolon after target"
            );
            self.target = Some((id, line));
        }
        // 'target' remains a legal variable or function name in existing sources.
        for pair in self.tokens[self.pos..].windows(2) {
            if pair[0].0 == "target" && pair[1].0.starts_with('"') {
                bail!(
                    "{}: target must appear once, before declarations and includes in the entry file",
                    pair[0].1
                );
            }
            if pair[0].0 == "#" || (pair[0].0 == "import" && pair[1].0.starts_with('"')) {
                bail!("{}: use compile_file for file includes", pair[0].1);
            }
        }
        Ok(self)
    }

    pub fn target(&self) -> Option<(&'a str, Location)> {
        self.target.clone()
    }

    pub fn at(&self, offset: usize) -> &'a str {
        self.tokens.get(self.pos + offset).map_or("", |x| x.0)
    }

    pub fn token(&self) -> &'a str {
        self.at(0)
    }

    pub fn line(&self) -> Location {
        self.tokens[self.pos].1.clone()
    }

    pub fn previous_line(&self) -> &Location {
        &self.tokens[self.pos - 1].1
    }

    pub fn take(&mut self) -> Result<&'a str> {
        let t = self.token();
        ensure!(!t.is_empty(), "expected token, got end of file");
        if let Some(notes) = self.notes.get(&self.pos) {
            self.pending.extend_from_slice(notes)
        }
        self.pos += 1;
        Ok(t)
    }

    pub fn accept(&mut self, t: &str) -> bool {
        if self.token() != t {
            return false;
        }
        self.take().is_ok()
    }

    pub fn expect(&mut self, t: &str) -> Result<()> {
        if self.accept(t) {
            return Ok(());
        }
        if t == ";" && self.pos > 0 && !self.previous_line().same_line(&self.tokens[self.pos].1) {
            self.pos -= 1;
            bail!("missing semicolon")
        }
        bail!(
            "expected {t}, got {}",
            if self.token().is_empty() {
                "end of file"
            } else {
                self.token()
            }
        )
    }
}

/// Shared precedence climbing for controller-specific expression types.
/// Each backend resolves its atoms and checks operand types as it builds nodes.
pub trait Expressions<'a> {
    type Expr;

    fn input(&mut self) -> &mut Source<'a>;
    fn atom(&mut self) -> Result<Self::Expr>;
    fn unary(op: &str, value: Self::Expr) -> Result<Self::Expr>;
    fn binary(op: &str, left: Self::Expr, right: Self::Expr) -> Result<Self::Expr>;

    fn expr(&mut self, min: u8) -> Result<Self::Expr> {
        self.input().nesting += 1;
        ensure!(self.input().nesting <= 991, "program too deeply nested");
        let mut left = match self.input().token() {
            "(" => {
                self.input().take()?;
                let inner = self.expr(1)?;
                self.input().expect(")")?;
                inner
            }
            "!" | "~" | "-" => {
                let op = self.input().take()?;
                Self::unary(op, self.expr(11)?)?
            }
            _ => self.atom()?,
        };

        let mut chain = 0;
        while precedence(self.input().token()) >= min {
            chain += 1;
            ensure!(chain <= 990, "program too deeply nested");
            let op = self.input().take()?;
            left = Self::binary(op, left, self.expr(precedence(op) + 1)?)?;
        }
        self.input().nesting -= 1;
        Ok(left)
    }
}
