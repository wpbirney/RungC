//! FC6A log() implementation. FIFO format 0 belongs to explicit user instructions.
use super::*;
use crate::memory::{Layout, Memory};

pub(super) const FOLDER: &str = "EVENTS";
const RECORDS: i64 = 255;

pub(super) struct Log {
    fifo: String,
    head: String,
    flags: String,
    input: String,
    previous: String,
    overflow: String,
    current: String,
    status: String,
    launch: String,
    waiting: String,
    done: String,
    retry: String,
}

pub(super) fn allocate(
    mut memory: Memory,
    first_line: Option<crate::include::Location>,
) -> Result<(Layout, Option<Log>)> {
    let Some(ref line) = first_line else {
        return Ok((memory.layout()?, None));
    };
    let fifo = memory.workspace("rcLogFIFO", line, "word", RECORDS + 2)?;
    let flags = memory.workspace("rcLogFlags", line, "bit", 3)?;
    let input = memory.workspace("rcLogInput", line, "word", 1)?;
    let previous = memory.workspace("rcLogPrevious", line, "word", 1)?;
    let overflow = memory.workspace("rcLogOverflow", line, "bit", 1)?;
    let current = memory.workspace("rcLogEvent", line, "word", 1)?;
    let status = memory.workspace("rcLogStatus", line, "word", 2)?;
    let launch = memory.workspace("rcLogLaunch", line, "bit", 1)?;
    let waiting = memory.workspace("rcLogWaiting", line, "bit", 1)?;
    let done = memory.workspace("rcLogDone", line, "bit", 1)?;
    let retry = memory.workspace("rcLogRetry", line, "bit", 1)?;
    let layout = memory.layout()?;
    let d = |i: usize| format!("D{}", layout.bases[i]);
    let m = |i: usize| format!("M{}", layout.bases[i]);
    let log = Log {
        fifo: d(fifo),
        head: format!("D{}", layout.bases[fifo] + 1),
        flags: m(flags),
        input: d(input),
        previous: d(previous),
        overflow: m(overflow),
        current: d(current),
        status: d(status),
        launch: m(launch),
        waiting: m(waiting),
        done: m(done),
        retry: m(retry),
    };
    Ok((layout, Some(log)))
}

fn compare(op: &str, left: &str, right: &str) -> Test {
    Compare(op.into(), left.into(), right.into(), "W".into())
}

fn fifo(c: &mut Lower, guard: &[Test], op: &str, args: Vec<String>) -> Result<()> {
    c.emit(guard, op, args, "W")?;
    c.networks.last_mut().unwrap().instance = 1;
    Ok(())
}

impl Log {
    pub(super) fn init(&self, c: &mut Lower) -> Result<()> {
        c.line = Default::default();
        for dest in [&self.fifo, &self.head, &self.current, &self.status] {
            c.emit(&[], "MOV", args![0, dest], "W")?;
        }
        c.networks[0].comment = "RungC log - initialize event queue".into();
        for dest in [
            &self.overflow,
            &self.waiting,
            &self.launch,
            &self.done,
            &self.retry,
        ] {
            c.emit(&[], "RST", args![dest], "W")?;
        }
        fifo(c, &[], "FIFOF", args![1, RECORDS, self.fifo, self.flags])
    }

    pub(super) fn enqueue(&self, c: &mut Lower, g: &[Test], id: &str) -> Result<()> {
        // Sample edge instructions once, including when (rising(...)).
        let saved;
        let gate = if contacts(g) && g.len() <= 4 {
            g
        } else {
            saved = [c.capture(g)?];
            &saved
        };
        c.emit(gate, "MOV", args![id, self.input], "W")?;
        c.emit(gate, "MOV", args![self.fifo, self.previous], "W")?;
        fifo(c, gate, "FIEX", args![self.input])?;
        // A rejected FIEX leaves the write pointer in place. A successful
        // write to the final free slot must not set the loss indication.
        c.emit(
            &series(gate, [compare("LC=", &self.fifo, &self.previous)]),
            "SET",
            args![self.overflow],
            "W",
        )
    }

    pub(super) fn flush(&self, c: &mut Lower) -> Result<()> {
        c.line = Default::default();
        // Keep the in-flight word until the completion output confirms success.
        let ready = [
            compare("LC=", &self.current, "0"),
            compare("LC<>", &self.fifo, &self.head),
        ];
        fifo(c, &ready, "FOEX", args![self.current])?;
        c.networks.last_mut().unwrap().comment = "RungC log - write oldest event to SD".into();
        c.emit(
            &[on("M8121"), Edge("SOTU".into())],
            "RST",
            args![self.retry],
            "W",
        )?;
        let launch = [
            compare("LC<>", &self.current, "0"),
            off(&self.waiting),
            off(&self.retry),
            off(&self.launch),
        ];
        c.emit(&launch, "OUT", args![self.launch], "W")?;
        c.emit(&[on(&self.launch)], "RST", args![self.done], "W")?;
        c.emit(&[on(&self.launch)], "SET", args![self.waiting], "W")?;
        c.emit(
            &[on(&self.launch)],
            "DLOG",
            args![FOLDER, self.current, self.done, self.status],
            "W",
        )?;

        let completed = [on(&self.waiting), on(&self.done)];
        c.emit(
            &series(&completed, [compare("LC=", &self.status, "0")]),
            "MOV",
            args![0, self.current],
            "W",
        )?;
        c.emit(
            &series(&completed, [compare("LC<>", &self.status, "0")]),
            "SET",
            args![self.retry],
            "W",
        )?;
        c.emit(&completed, "RST", args![self.waiting], "W")
    }
}
