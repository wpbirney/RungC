//! Expand directives in source order. Lex each piece separately so a final
//! comment cannot swallow the next file, even without a trailing newline.
use crate::rungc::TOKEN;
use anyhow::{Context, Result, ensure};
use regex::Regex;
use std::{
    collections::HashSet,
    fmt, fs,
    io::Read,
    os::unix::fs::MetadataExt,
    path::Path,
    sync::{Arc, LazyLock},
};

#[derive(Clone, Debug, Default)]
pub(crate) struct Location {
    pub file: Option<Arc<Path>>,
    pub number: usize,
}

#[derive(Debug)]
struct Diagnostic(Location, anyhow::Error);

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.0, self.1)
    }
}

impl std::error::Error for Diagnostic {}

impl Location {
    // A nested check such as constant folding in a zero-trip loop may
    // already have identified the offending statement.
    pub fn error(&self, error: anyhow::Error) -> anyhow::Error {
        if error.is::<Diagnostic>() {
            error
        } else {
            Diagnostic(self.clone(), error).into()
        }
    }

    // Repeated includes have the same path but distinct allocations. Each
    // expansion starts on a new logical line, even for a one-line file.
    pub fn same_line(&self, other: &Self) -> bool {
        self.number == other.number
            && match (&self.file, &other.file) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(path) = &self.file {
            write!(f, "{}: ", path.display())?;
        }
        write!(f, "line {}", self.number)
    }
}

pub(crate) struct Piece {
    pub start: Location,
    pub text: String,
}

// Only inspect tokens identified by the shared lexer, never the contents of
// a comment or string. Keep 'import' usable as an ordinary identifier.
static DIRECTIVE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^(#\s*include|import)\s*"([^"\\]+)"\s*(;?)\s*"#).unwrap());

fn directive(line: &str, number: usize) -> Result<(&str, &str)> {
    let caps = DIRECTIVE.captures(line).with_context(|| {
        format!("line {number}: expected #include \"file.rc\" or import \"file.rc\";")
    })?;
    ensure!(
        &caps[1] != "import" || &caps[3] == ";",
        "line {number}: missing semicolon after import"
    );
    let comment = &line[caps[0].len()..];
    ensure!(
        TOKEN.find_iter(comment).all(|m| {
            let t = m.as_str();
            t.trim().is_empty() || t.starts_with("//") || t.starts_with("/*")
        }),
        "line {number}: unexpected text after include"
    );
    Ok((caps.get(2).unwrap().as_str(), comment))
}

// Device and inode identify aliases through symlinks and hard links alike.
type FileId = (u64, u64);

/// An entry file with all its includes, ready for controller selection.
#[derive(Default)]
pub struct SourceFiles {
    pub(crate) pieces: Vec<Piece>,
    inputs: HashSet<FileId>,
    stack: Vec<FileId>,
    includes: usize,
    bytes: u64,
}

impl SourceFiles {
    pub fn read(path: &Path) -> Result<Self> {
        let mut files = Self::default();
        files
            .expand(path)
            .map_err(|e| anyhow::anyhow!("{}: {e:#}", path.display()))?;
        Ok(files)
    }

    /// Check existing output paths against every input before overwriting them.
    pub fn contains(&self, path: &Path) -> Result<bool> {
        if !path.try_exists()? {
            return Ok(false);
        }
        let info = path.metadata()?;
        Ok(self.inputs.contains(&(info.dev(), info.ino())))
    }

    fn expand(&mut self, path: &Path) -> Result<()> {
        let info = path.metadata()?;
        let id = (info.dev(), info.ino());
        ensure!(
            !self.stack.contains(&id),
            "circular include of {}",
            path.display()
        );
        ensure!(self.stack.len() < 64, "include nesting exceeds 64 files");
        self.inputs.insert(id);
        self.stack.push(id);

        // Bound repeated, acyclic expansion as well as recursive includes.
        let text = if self.stack.len() == 1 {
            fs::read_to_string(path)?
        } else {
            self.includes += 1;
            ensure!(self.includes <= 4096, "more than 4096 includes");
            let mut text = String::new();
            const LIMIT: u64 = 16 * 1024 * 1024;
            ensure!(info.is_file(), "expected a regular file");
            self.bytes += fs::File::open(path)?
                .take(LIMIT - self.bytes + 1)
                .read_to_string(&mut text)? as u64;
            ensure!(self.bytes <= LIMIT, "included sources exceed 16 MiB");
            text
        };
        self.split(path, text.replace("\r\n", "\n").replace('\r', "\n"))?;
        self.stack.pop();
        Ok(())
    }

    fn split(&mut self, path: &Path, text: String) -> Result<()> {
        let mut start = Location {
            file: Some(path.into()),
            number: 1,
        };
        let mut offset = 0;
        if text.contains('#') || text.contains("import") {
            for token in TOKEN.find_iter(&text) {
                let at = token.start();
                if at < offset || !matches!(token.as_str(), "#" | "import") {
                    continue;
                }
                if token.as_str() == "import"
                    && !text[token.end()..]
                        .trim_start_matches([' ', '\t'])
                        .starts_with('"')
                {
                    continue;
                }
                let before = &text[offset..at];
                let number = start.number + before.matches('\n').count();
                ensure!(
                    before.rsplit('\n').next().unwrap().trim().is_empty(),
                    "line {number}: put the include directive on its own line"
                );
                let line = text[at..].lines().next().unwrap();
                let (name, comment) = directive(line, number)?;
                let child = path.with_file_name(name);
                self.pieces.push(Piece {
                    start: start.clone(),
                    text: format!("{before}{comment}"),
                });
                self.expand(&child)
                    .with_context(|| format!("line {number}: include {}", child.display()))?;
                offset = at + line.len();
                start.number = number;
            }
        }
        self.pieces.push(Piece {
            start,
            text: if offset == 0 {
                text
            } else {
                text[offset..].into()
            },
        });
        Ok(())
    }
}
