use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use rungc::{backend, coverage, project};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    name = "rungc",
    version,
    about = "Compile controller-specific RungC (.rc) source to editable ladder."
)]
struct Args {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Serve editor requests over standard input and output
    Lsp {
        /// Explicit stdio transport for language clients
        #[arg(long)]
        stdio: bool,
    },
    /// Show supported RungC controller IDs and project formats
    Targets,

    /// Show the global variables and their assigned PLC addresses
    Map { source: PathBuf },

    /// Execute ladder scans locally and check an optional scenario
    #[command(visible_alias = "simulate")]
    Sim {
        source: PathBuf,
        /// Scenario file, or - to read a scenario from stdin
        scenario: Option<PathBuf>,
        /// Simulated milliseconds per scan
        #[arg(long, default_value_t = 10)]
        scan_ms: u32,
        /// Scans to run without a scenario
        #[arg(long, conflicts_with = "scenario")]
        scans: Option<u64>,
        /// Initial values, e.g. --set I0=1,speed=45
        #[arg(long, value_delimiter = ',')]
        set: Vec<String>,
        /// Print these variables or devices after every scan
        #[arg(long, value_delimiter = ',')]
        watch: Vec<String>,
    },

    /// Preview the ladder mnemonics for a RungC source file
    List { source: PathBuf },

    /// Compile a RungC source file to the selected project format
    #[command(visible_alias = "compile")]
    Build {
        source: PathBuf,
        #[arg(short, long, default_value = "build")]
        out: PathBuf,
    },

    /// Convert an isolated copy with local WindLDR under Wine
    Verify { source: PathBuf },

    /// List project members and optionally extract the compiled code
    Inspect {
        project: PathBuf,
        #[arg(long)]
        extract_cod: Option<PathBuf>,
    },

    /// List C24 ladder coverage and model exclusions
    Catalog,

    /// Check the examples and generate the instruction coverage report
    Coverage,
}

fn run(action: Action) -> Result<()> {
    let source = match &action {
        Action::Lsp { .. } => return rungc::lsp::serve(io::stdin().lock(), io::stdout().lock()),
        Action::Targets => {
            for target in backend::TARGETS {
                let default = if target.id == backend::DEFAULT.id {
                    " (default)"
                } else {
                    ""
                };
                println!(
                    "{}  {}  .{}{}",
                    target.id, target.description, target.extension, default
                );
            }
            return Ok(());
        }

        Action::Catalog => {
            print!("{}", coverage::catalog());
            return Ok(());
        }

        Action::Coverage => {
            print!("{}", coverage::report(Path::new("examples"))?);
            return Ok(());
        }

        Action::Inspect {
            project: path,
            extract_cod,
        } => {
            let files = project::members(
                fs::File::open(path).with_context(|| path.display().to_string())?,
            )?;
            for (name, data) in &files {
                println!("{:9}  {name}", data.len())
            }
            if let Some(out) = extract_cod {
                let binary = project::code(&files)?;
                fs::File::create_new(out)?.write_all(binary)?
            }
            return Ok(());
        }

        Action::Map { source }
        | Action::Sim { source, .. }
        | Action::List { source }
        | Action::Build { source, .. }
        | Action::Verify { source } => source,
    };

    let src = fs::read_to_string(source)
        .with_context(|| source.display().to_string())?
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let (backend, program) = backend::compile(&src)?;
    if let Action::Sim {
        scenario,
        scan_ms,
        scans,
        set,
        watch,
        ..
    } = &action
    {
        let script = match scenario {
            Some(path) if path == Path::new("-") => {
                let mut text = String::new();
                io::stdin().read_to_string(&mut text)?;
                Some(text)
            }
            Some(path) => {
                Some(fs::read_to_string(path).with_context(|| path.display().to_string())?)
            }
            None => None,
        };
        let run = backend::Simulation {
            scan_ms: *scan_ms,
            scans: scans.unwrap_or(1),
            scenario: script.as_deref(),
            set,
            watch,
        };
        return program
            .simulate(&run, &mut io::stdout().lock())
            .with_context(|| scenario.as_ref().unwrap_or(source).display().to_string());
    }
    if matches!(action, Action::Map { .. }) {
        print!("{}", program.memory_map()?);
        return Ok(());
    }
    if matches!(action, Action::List { .. }) {
        print!("{}", program.listing());
        return Ok(());
    }

    for message in program.notices() {
        println!("{message}");
    }
    let data = program.build()?;
    if let Action::Build { out, .. } = &action {
        let mut name = source.file_stem().unwrap().to_os_string();
        name.push(".");
        name.push(backend.extension);
        let output = out.join(name);
        ensure!(
            output.canonicalize().ok() != Some(source.canonicalize()?),
            "output would overwrite the source"
        );

        fs::create_dir_all(out)?;
        if let Some(html) = program.event_viewer() {
            let viewer = output.with_extension("events.html");
            if viewer.try_exists()? {
                ensure!(
                    viewer.canonicalize()? != source.canonicalize()?
                        && fs::read(&viewer)?
                            .starts_with(b"<!doctype html>\n<!-- RungC event viewer -->"),
                    "refusing to replace unrelated file {}",
                    viewer.display()
                );
            }
            fs::write(&viewer, html)?;
            println!("{} (offline event viewer)", viewer.display());
        }
        fs::write(&output, data)?;
        println!("{} ({})", output.display(), program.summary());
    } else {
        let root = std::env::var_os("RUNGC_ROOT").map_or_else(|| PathBuf::from("."), PathBuf::from);
        let result = program.verify(&root, &data)?;
        println!("{} {result}", source.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(args.action) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rungc: {e:#}");
            ExitCode::FAILURE
        }
    }
}
