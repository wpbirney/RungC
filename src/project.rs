//! WindLDR gzip member tables. Member paths are opaque and never extracted.

use crate::{
    drawing::{padded, subroutine},
    ladder::Program,
};
use anyhow::{Result, anyhow, bail, ensure};
use flate2::{Compression, GzBuilder, read::MultiGzDecoder};
use indexmap::IndexMap;
use libz_sys as _;
use regex::Regex;
use std::{
    fmt::Write as _,
    io::{BufRead, BufReader, Read, Write},
    sync::LazyLock,
};

pub type Members = IndexMap<String, Vec<u8>>;

pub const SUB: &str = "Subroutines/0 RungC Runtime.sub";

pub const TEMPLATE: &[u8] = include_bytes!("../tools/scan.pjw");

static HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([0-9]{1,6}),([^,\n]+),,([0-9]{1,10})\n$").unwrap());

pub fn members(input: impl Read) -> Result<Members> {
    let mut file = BufReader::new(MultiGzDecoder::new(input));
    let mut files = Members::new();
    let mut remaining = 64 * 1024 * 1024;
    loop {
        let mut line = String::new();
        if file
            .by_ref()
            .take(4096)
            .read_line(&mut line)
            .map_err(|e| anyhow!("invalid project: {e}"))?
            == 0
        {
            break;
        }
        let m = HEADER
            .captures(&line)
            .ok_or_else(|| anyhow!("unrecognized PJW member header"))?;
        ensure!(
            m[1].parse::<usize>()? == files.len(),
            "unrecognized PJW member header"
        );
        let name = &m[2];
        let size = m[3].parse::<usize>()?;
        ensure!(
            size <= remaining && !files.contains_key(name) && files.len() < 4096,
            "duplicate member or oversized PJW"
        );
        remaining -= size;

        let mut payload = vec![0; size + 1];
        ensure!(
            file.read_exact(&mut payload).is_ok() && payload.pop() == Some(b'\n'),
            "truncated PJW member"
        );
        files.insert(name.into(), payload);
    }

    ensure!(!files.is_empty(), "empty project");
    Ok(files)
}

pub fn code(files: &Members) -> Result<&[u8]> {
    let mut entries = files
        .iter()
        .filter(|(name, _)| name.to_ascii_lowercase().ends_with(".cod"));
    let data = entries.next().map_or(&[][..], |(_, v)| v.as_slice());
    ensure!(
        !data.is_empty() && entries.next().is_none(),
        "expected one nonempty .cod in converted project"
    );
    Ok(data)
}

fn archive(files: Members) -> Result<Vec<u8>> {
    let mut records = vec![];
    for (i, (name, data)) in files.into_iter().enumerate() {
        ensure!(
            !name.contains([',', '\n', '\r']),
            "invalid project member name"
        );
        writeln!(records, "{i},{name},,{}", data.len())?;
        records.extend(data);
        records.push(b'\n');
    }

    let mut z = GzBuilder::new()
        .mtime(0)
        .operating_system(255)
        .write(vec![], Compression::best());
    z.write_all(&records)?;
    Ok(z.finish()?)
}

pub fn section_path(title: &str) -> String {
    if let Some(m) = title.strip_prefix("macro ") {
        format!(
            "UserDefinedMacros/{}.umacro",
            m.split_whitespace().next().unwrap_or("")
        )
    } else {
        format!("Subroutines/{title}.sub")
    }
}

pub fn build(p: &Program) -> Result<Vec<u8>> {
    let mut files = members(TEMPLATE)?;

    let mut tags = std::str::from_utf8(&files["build.tag"])?.to_owned();
    let mut added = String::new();
    for (d, name) in &p.tags {
        let key = padded(d);
        let prefix = format!("<Device Name=\"{key}\" Tag=\"");
        if tags.contains(&prefix) {
            tags = tags.replacen(&format!("{prefix}\""), &format!("{prefix}{name}\""), 1)
        } else {
            writeln!(
                added,
                "{prefix}{name}\" Com=\"\">\n\
                 <Key>{key}</Key>\n\
                 <ChangedTag>\n</ChangedTag>\n</Device>"
            )?
        }
    }
    files["build.tag"] = tags
        .replace("</TagInfo>", &(added + "</TagInfo>"))
        .into_bytes();

    let profile: Option<&[u8]> = match p.links() {
        (true, true) => Some(include_bytes!("../tools/both.ldr")),
        (true, false) => Some(include_bytes!("../tools/port.ldr")),
        (false, true) => Some(include_bytes!("../tools/tcp.ldr")),
        _ => None,
    };
    if let Some(profile) = profile {
        files["build.ldr"] = profile.to_vec()
    }

    // Main calls label 0 by number. Replace both template members so the
    // editor sees exactly one entry point, with matching file and ladder names.
    let Some((entry, _)) = p
        .sections
        .first()
        .filter(|(name, _)| name.starts_with("0 "))
    else {
        bail!("missing scan entry point")
    };
    let header = files
        .shift_remove("Subroutines/0 Subroutine.sub")
        .ok_or_else(|| anyhow!("missing template subroutine"))?;
    files.shift_remove("Subroutines/0 Subroutine.bmk");
    files.insert(format!("Subroutines/{entry}.bmk"), vec![0, 0]);
    for (title, rungs) in &p.sections {
        let path = section_path(title);
        let bmk = format!("{}.bmk", path.rsplit_once('.').unwrap().0);
        files.insert(path, subroutine(&header, title, rungs)?);
        files.insert(bmk, vec![0, 0]);
    }
    archive(files)
}
