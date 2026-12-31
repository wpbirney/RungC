use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use idec_cc::{compile, coverage, project, verify};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    name = "idec-cc",
    version,
    about = "Compile RungC (.rc) source to editable FC6A-C24P1CE ladder."
)]
struct Args {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Preview the ladder mnemonics for a RungC source file
    List { source: PathBuf },

    /// Compile a RungC source file to an editable WindLDR project (.pjw)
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

        Action::List { source } | Action::Build { source, .. } | Action::Verify { source } => {
            source
        }
    };

    let src = fs::read_to_string(source)
        .with_context(|| source.display().to_string())?
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let program = compile(&src)?;
    if matches!(action, Action::List { .. }) {
        print!("{}", program.listing());
        return Ok(());
    }

    let (serial, ethernet) = program.links();
    if serial {
        println!("Project settings change port 1 to User Protocol (115200, 7E1).")
    }
    if ethernet {
        println!(
            "Project settings change connection 1 to User Communication Server \
             (TCP 2102, allowed IP 192.0.2.1)."
        )
    }
    if program.networks().any(|r| r.op == "SCRPT") {
        println!(
            "Register scripts in WindLDR Script Manager. \
             Literal IDs require registration before conversion."
        )
    }

    let data = project::build(&program)?;
    if let Action::Build { out, .. } = &action {
        let mut name = source.file_stem().unwrap().to_os_string();
        name.push(".pjw");
        let output = out.join(name);
        ensure!(
            output.canonicalize().ok() != Some(source.canonicalize()?),
            "output would overwrite the source"
        );

        fs::create_dir_all(out)?;
        fs::write(&output, data)?;
        println!(
            "{} (rungs {}, sections {})",
            output.display(),
            program.networks().count(),
            program.sections.len()
        );
    } else {
        let root =
            std::env::var_os("IDEC_CC_ROOT").map_or_else(|| PathBuf::from("."), PathBuf::from);
        verify::run(&root, &data, &program)?;
        println!("{} converted and checked in WindLDR", source.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(args.action) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("idec-cc: {e:#}");
            ExitCode::FAILURE
        }
    }
}
