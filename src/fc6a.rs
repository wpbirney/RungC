//! FC6A controller entry points and WindLDR output.

use crate::{
    backend::{self, Backend},
    include::SourceFiles,
    ladder::Program,
    lower::lower,
    model::{Cpu, Target},
    parse::parse,
    project,
    rungc::Source,
    verify,
};
use anyhow::{Result, ensure};
use std::path::Path;

pub const C24: Backend = Backend {
    id: "idec.fc6a-c24p1ce",
    description: "IDEC FC6A-C24P1CE / WindLDR 9.5",
    extension: "pjw",
    compile: |input| Ok(Box::new(compile_source(input, Target::default())?)),
};

/// Compile to the IDEC ladder representation for inspection by library callers.
pub fn compile(source: &str) -> Result<Program> {
    compile_for(source, Target::default())
}

pub fn compile_for(source: &str, target: Target) -> Result<Program> {
    compile_input(Source::parse(source)?, target)
}

/// Compile a file and its includes to typed IDEC ladder networks.
pub fn compile_file(path: impl AsRef<Path>) -> Result<Program> {
    let files = SourceFiles::read(path.as_ref())?;
    compile_input(Source::from_files(&files)?, Target::default())
}

fn compile_input(input: Source<'_>, target: Target) -> Result<Program> {
    if let Some((id, line)) = input.target() {
        ensure!(id == C24.id, "{line}: unsupported FC6A target '{id}'");
        ensure!(
            matches!(target.cpu, Cpu::C24),
            "{line}: target '{id}' conflicts with selected CPU"
        );
    }
    compile_source(input, target)
}

fn compile_source(source: Source<'_>, target: Target) -> Result<Program> {
    // Deep expression trees need more stack than the default Rust test or
    // application thread provides. Reserve virtual space for the parser,
    // lowering and AST drop together, independent of the caller's stack.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("rungc".into())
            .stack_size(64 * 1024 * 1024)
            .spawn_scoped(scope, || lower(parse(source, target)?))?
            .join()
            .unwrap_or_else(|err| std::panic::resume_unwind(err))
    })
}

impl backend::Program for Program {
    fn simulate(
        &self,
        run: &backend::Simulation<'_>,
        output: &mut dyn std::io::Write,
    ) -> Result<()> {
        crate::sim::run(self, run, output)
    }

    fn listing(&self) -> String {
        self.listing()
    }

    fn build(&self) -> Result<Vec<u8>> {
        project::build(self)
    }

    fn summary(&self) -> String {
        format!(
            "rungs {}, sections {}",
            self.networks().count(),
            self.sections.len()
        )
    }

    fn event_viewer(&self) -> Option<String> {
        if self.events.is_empty() {
            return None;
        }
        // HTML parses script end tags even inside JSON string literals.
        let messages = serde_json::to_string(&self.events)
            .unwrap()
            .replace('<', "\\u003c");
        Some(include_str!("log_viewer.html").replace("/*EVENTS*/", &messages))
    }

    fn memory_map(&self) -> Result<&str> {
        Ok(&self.memory_map)
    }

    fn notices(&self) -> Vec<&'static str> {
        let (serial, ethernet) = self.links();
        let mut notices = Vec::new();
        if serial {
            notices.push("Project settings change port 1 to User Protocol (115200, 7E1).");
        }
        if ethernet {
            notices.push(
                "Project settings change connection 1 to User Communication Server \
                (TCP 2102, allowed IP 192.0.2.1).",
            );
        }
        if self.networks().any(|r| r.op == "SCRPT") {
            notices.push(
                "Register scripts in WindLDR Script Manager. \
                Literal IDs require registration before conversion.",
            );
        }
        notices
    }

    fn verify(&self, root: &Path, data: &[u8]) -> Result<String> {
        verify::run(root, data, self)?;
        Ok("converted and checked in WindLDR".into())
    }
}
