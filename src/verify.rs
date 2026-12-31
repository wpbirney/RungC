//! Optional, offline conversion of a disposable project using licensed WindLDR.

use crate::{
    drawing::{Drawing, comment, padded},
    ladder::{Network, Program},
    project::{self, Members, SUB, code, section_path},
};
use anyhow::{Result, anyhow, bail, ensure};
use regex::bytes::Regex;
use std::{
    collections::HashMap,
    env, fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    sync::LazyLock,
};

static CACHE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u)[\x02-\x10]\x00\x00\x00([A-Z0-9<>=()]+)\x01\x00\x00\x001\x0a\x00\x00\x00EmptyField",
    )
    .unwrap()
});

fn expand(rs: &[Network], macros: &HashMap<&str, &[Network]>, out: &mut Vec<String>) -> Result<()> {
    for r in rs {
        let op = r.op.as_str();
        if matches!(op, "CWRD" | "CWWT") {
            out.extend(
                "CMACRO LOD SOTU TXD RXD"
                    .split_whitespace()
                    .map(str::to_owned),
            );
            continue;
        }

        for line in r.listing() {
            let mut name = line.split_whitespace().next().unwrap();
            if let Some(base) = name.strip_suffix(['1', '2', '3', '4'])
                && matches!(base, "PULS" | "PWM" | "RAMP" | "ZRN" | "ARAMP")
            {
                name = base
            }
            out.push(name.into());
        }

        if op == "UMACRO" {
            out.pop();
            out.push("UMSTART".into());
            let body = macros
                .get(r.args[0].as_str())
                .ok_or_else(|| anyhow!("unknown macro"))?;
            expand(body, macros, out)?;
            out.push("UMEND".into());
            continue;
        }

        let n = match op {
            "MACRO" => r.args[0].len().div_ceil(2),
            "PULSST" | "PWMST" => 3,
            "RAMPST" => 8,
            "ZRNST" => 4,
            "PIDST" => 10,
            _ => 0,
        };
        out.extend(std::iter::repeat_n("MOV(W)".to_owned(), n));
        if op == "PIDST" {
            out.extend(
                "MOV(I) MOV(I) MOV(W) MOV(I) SET RST RST RST"
                    .split_whitespace()
                    .map(str::to_owned),
            )
        }
    }
    Ok(())
}

pub fn check(files: &Members, p: &Program) -> Result<()> {
    code(files)?;
    ensure!(
        files.contains_key(SUB)
            && !files
                .keys()
                .any(|n| n.to_ascii_lowercase().ends_with(".sip")),
        "missing subroutine or unexpected script in project"
    );

    if !p.tags.is_empty() {
        let data = files
            .get("build.tag")
            .ok_or_else(|| anyhow!("missing tag table"))?;
        let doc = roxmltree::Document::parse(std::str::from_utf8(data)?)?;
        let saved: HashMap<_, _> = doc
            .root_element()
            .children()
            .filter_map(|el| Some((el.attribute("Name")?, el.attribute("Tag")?)))
            .collect();
        for (addr, name) in &p.tags {
            let key = padded(addr);
            ensure!(
                saved.get(key.as_str()).copied() == Some(name.as_str()),
                "WindLDR changed tag {name} at {key}"
            )
        }
    }

    let mut drawing = Drawing::converted();
    let macros = p
        .sections
        .iter()
        .filter_map(|(title, rs)| {
            Some((
                title.strip_prefix("macro ")?.split_whitespace().next()?,
                rs.as_slice(),
            ))
        })
        .collect();

    for (title, rs) in &p.sections {
        let section = files
            .get(&section_path(title))
            .map_or(&[][..], Vec::as_slice);
        let actual: Vec<_> = CACHE
            .captures_iter(section)
            .map(|c| String::from_utf8_lossy(&c[1]).into_owned())
            .collect();
        let mut expected = vec![];
        expand(rs, &macros, &mut expected)?;
        ensure!(
            actual == expected,
            "WindLDR mnemonic mismatch in {title}\nexpected {expected:?}\nfound {actual:?}"
        );

        let mut offset = 0;
        for (i, r) in rs.iter().enumerate() {
            let (cells, _, _) = drawing.cells(r)?;
            let Some(delta) = section[offset..]
                .windows(cells.len())
                .position(|v| v == cells)
            else {
                bail!(
                    "WindLDR changed elements in {title}, rung {}, {}",
                    i + 1,
                    r.location()
                )
            };
            let note = comment(&r.comment);
            ensure!(
                r.comment.is_empty()
                    || section[offset..offset + delta]
                        .windows(note.len())
                        .any(|x| x == note),
                "WindLDR changed comment in {title}, rung {}",
                i + 1
            );
            offset += delta + cells.len();
        }
    }
    Ok(())
}

fn checked(cmd: &mut Command) -> Result<()> {
    let status = cmd.status()?;
    ensure!(
        status.success(),
        "{:?} exited with {status}",
        cmd.get_program()
    );
    Ok(())
}

pub fn run(root: &Path, bytes: &[u8], program: &Program) -> Result<()> {
    let local = root.canonicalize()?.join(".local");
    let prefix = local.join("prefix");
    let wind = "drive_c/Program Files (x86)/IDEC/IDEC Automation Organizer/WindLDR";
    ensure!(
        prefix.join(wind).join("WINDLDR.exe").is_file(),
        "WindLDR missing in .local/prefix (see README)"
    );

    let tmp = tempfile::tempdir_in(&local)?;
    let clone = tmp.path().join("wine");
    let helper = tmp.path().join("driver.exe");
    let driver = tmp.path().join("windldr.c");
    fs::write(&driver, include_bytes!("../tools/windldr.c"))?;
    checked(
        Command::new("x86_64-w64-mingw32-gcc")
            .args(["-O2", "-Wall", "-o"])
            .arg(&helper)
            .arg(driver),
    )?;
    checked(
        Command::new("cp")
            .args(["-a", "--reflink=auto"])
            .arg(prefix)
            .arg(&clone),
    )?;
    let project = clone.join("drive_c/build.pjw");
    fs::write(&project, bytes)?;

    let mut display = Command::new("Xvfb")
        .args([
            "-displayfd",
            "1",
            "-screen",
            "0",
            "1280x900x24",
            "-nolisten",
            "tcp",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;

    // Always shut down this copy's Wine server and display, including on failure.
    let result = (|| -> Result<()> {
        let mut number = String::new();
        BufReader::new(display.stdout.take().unwrap()).read_line(&mut number)?;
        ensure!(number.trim().parse::<u32>().is_ok(), "Xvfb did not start");
        let id = format!(":{}", number.trim());
        let log = tmp.path().join("driver.log");
        let status = Command::new("timeout")
            .args(["120", "wine"])
            .arg(helper)
            .current_dir(clone.join(wind))
            .env("WINEPREFIX", &clone)
            .env("WINEDEBUG", "-all")
            .env("DISPLAY", &id)
            .stderr(fs::File::create(&log)?)
            .status()?;
        if !status.success() {
            if env::var_os("IDEC_DEBUG").is_some() {
                let _ = Command::new("import")
                    .args(["-window", "root"])
                    .arg(local.join("failure.png"))
                    .env("DISPLAY", id)
                    .status();
            }
            let msg = fs::read_to_string(log)?;
            bail!("WindLDR failed ({status}) {}", msg.trim())
        }
        Ok(())
    })();
    let _ = Command::new("timeout")
        .args(["10", "wineserver", "-k"])
        .env("WINEPREFIX", &clone)
        .status();
    let _ = display.kill();
    let _ = display.wait();
    result?;

    let files = project::members(fs::File::open(project)?)?;
    ensure!(
        files.get("build.ldr").is_some_and(|b| !b.is_empty()),
        "missing ladder in project"
    );
    check(&files, program)
}
