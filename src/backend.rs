//! Select a controller before interpreting device names or instructions.

pub use crate::include::SourceFiles;
use crate::{fc6a, rungc::Source};
use anyhow::{Result, bail};
use std::{io::Write, path::Path};

/// A deterministic run with optional scripted scan boundaries.
pub struct Simulation<'a> {
    pub scan_ms: u32,
    pub scans: u64,
    pub scenario: Option<&'a str>,
    pub set: &'a [String],
    pub watch: &'a [String],
}

/// Each supported controller has one stable source ID and a compiler.
/// Backends can use different device models, ladder representations and files.
pub struct Backend {
    pub id: &'static str,
    pub description: &'static str,
    pub extension: &'static str,
    pub(crate) compile: fn(Source<'_>) -> Result<Box<dyn Program>>,
}

/// Backend operations used by the CLI. A listing never requires project generation.
pub trait Program {
    fn listing(&self) -> String;
    fn build(&self) -> Result<Vec<u8>>;
    fn summary(&self) -> String;

    fn simulate(&self, _run: &Simulation<'_>, _output: &mut dyn Write) -> Result<()> {
        bail!("simulation is unavailable for this controller")
    }

    fn event_viewer(&self) -> Option<String> {
        None
    }

    fn memory_map(&self) -> Result<&str> {
        bail!("memory map is unavailable for this controller")
    }

    fn notices(&self) -> Vec<&'static str> {
        Vec::new()
    }

    fn verify(&self, _root: &Path, _data: &[u8]) -> Result<String> {
        bail!("offline verification is unavailable for this controller")
    }
}

pub const DEFAULT: &Backend = &fc6a::C24;
pub const TARGETS: &[&Backend] = &[DEFAULT];

/// Compile using the controller named by the source. Only unmarked files use the default.
pub fn compile(source: &str) -> Result<(&'static Backend, Box<dyn Program>)> {
    compile_with(source, TARGETS)
}

/// Compile an entry file, resolving includes relative to each containing file.
pub fn compile_file(path: impl AsRef<Path>) -> Result<(&'static Backend, Box<dyn Program>)> {
    SourceFiles::read(path.as_ref())?.compile()
}

impl SourceFiles {
    pub fn compile(&self) -> Result<(&'static Backend, Box<dyn Program>)> {
        compile_input(Source::from_files(self)?, TARGETS)
    }
}

fn compile_with<'b>(
    source: &str,
    targets: &[&'b Backend],
) -> Result<(&'b Backend, Box<dyn Program>)> {
    compile_input(Source::parse(source)?, targets)
}

fn compile_input<'b>(
    input: Source<'_>,
    targets: &[&'b Backend],
) -> Result<(&'b Backend, Box<dyn Program>)> {
    let backend = match input.target() {
        None => DEFAULT,
        Some((id, line)) => targets
            .iter()
            .copied()
            .find(|b| b.id == id)
            .ok_or_else(|| {
                anyhow::anyhow!("{line}: unsupported target '{id}' (see rungc targets)")
            })?,
    };
    Ok((backend, (backend.compile)(input)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rungc::Expressions;

    // A second, test-only backend with its own device names and expression
    // representation. Its output needs neither FC6A addresses nor WindLDR.
    struct Postfix<'a>(Source<'a>);

    impl<'a> Expressions<'a> for Postfix<'a> {
        type Expr = String;

        fn input(&mut self) -> &mut Source<'a> {
            &mut self.0
        }

        fn atom(&mut self) -> Result<String> {
            Ok(self.0.take()?.into())
        }

        fn unary(op: &str, value: String) -> Result<String> {
            Ok(format!("{value} {op}"))
        }

        fn binary(op: &str, left: String, right: String) -> Result<String> {
            Ok(format!("{left} {right} {op}"))
        }
    }

    struct Text(String);

    impl Program for Text {
        fn listing(&self) -> String {
            self.0.clone()
        }

        fn build(&self) -> Result<Vec<u8>> {
            Ok(self.0.as_bytes().to_vec())
        }

        fn summary(&self) -> String {
            "one expression".into()
        }
    }

    #[test]
    fn controller_selected_before_device_checks() {
        let other = Backend {
            id: "test.postfix",
            description: "test expression writer",
            extension: "txt",
            compile: |input| {
                let mut parser = Postfix(input);
                parser.0.expect("scan")?;
                parser.0.expect("{")?;
                parser.0.expect("output")?;
                parser.0.expect("=")?;
                let expression = parser.expr(1)?;
                parser.0.expect(";")?;
                parser.0.expect("}")?;
                Ok(Box::new(Text(expression)))
            },
        };
        let body = "scan { output = !sensorA || sensorB && (sensorC || sensorD); }";
        let source = format!("target \"test.postfix\"; {body}");
        let (backend, program) = compile_with(&source, &[DEFAULT, &other]).unwrap();
        assert_eq!(backend.extension, "txt");
        assert_eq!(
            program.build().unwrap(),
            b"sensorA ! sensorB sensorC sensorD || && ||"
        );
        assert!(compile_with(body, &[DEFAULT, &other]).is_err());
        assert!(compile(&source).is_err());
    }
}
