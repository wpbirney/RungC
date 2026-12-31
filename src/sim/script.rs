use super::{Machine, Program, Simulation, memory::Signal};
use anyhow::{Context, Result, bail, ensure};
use std::io::Write;

struct Run<'a> {
    program: &'a Program,
    plc: &'a mut Machine,
    out: &'a mut dyn Write,
    watch: Vec<Signal>,
    checks: u64,
}

pub(super) fn run(
    program: &Program,
    plc: &mut Machine,
    options: &Simulation<'_>,
    out: &mut dyn Write,
) -> Result<()> {
    let mut run = Run {
        program,
        plc,
        out,
        watch: vec![],
        checks: 0,
    };
    run.assign(options.set, false).context("--set")?;
    run.watch = run.signals(options.watch).context("--watch")?;
    if let Some(script) = options.scenario {
        let script = script.replace("\r\n", "\n").replace('\r', "\n");
        for (i, line) in script.lines().enumerate() {
            let line = line.split('#').next().unwrap().split("//").next().unwrap();
            let fields: Vec<_> = line.split_ascii_whitespace().collect();
            if let Some((cmd, args)) = fields.split_first() {
                run.command(cmd, args)
                    .with_context(|| format!("scenario line {}", i + 1))?;
            }
        }
        ensure!(run.plc.scan > 0, "scenario contains no scans");
    } else {
        run.advance(options.scans)?;
        if run.watch.is_empty() {
            write!(run.out, "scan {} @ {} ms", run.plc.scan, run.plc.elapsed)?;
            for (key, v) in &run.plc.mem.0 {
                if key.starts_with(['D', 'M', 'Q', 'T', 'C', 'R'])
                    && !matches!(key[1..].parse::<u32>(), Ok(7900..=9999))
                {
                    write!(run.out, " {key}={v}")?;
                }
            }
            writeln!(run.out)?;
        }
    }
    writeln!(
        run.out,
        "OK  scans={} elapsed_ms={} assertions={}",
        run.plc.scan, run.plc.elapsed, run.checks
    )?;
    Ok(())
}

impl Run<'_> {
    fn command(&mut self, cmd: &str, args: &[&str]) -> Result<()> {
        match cmd {
            "scan" => {
                ensure!(args.len() <= 1, "use scan or scan COUNT");
                let count = args.first().map(|s| s.parse()).transpose()?.unwrap_or(1);
                self.advance(count)
            }
            "set" | "expect" => {
                ensure!(!args.is_empty(), "use {cmd} NAME=VALUE");
                self.assign(args, cmd == "expect")
            }
            "watch" => {
                self.watch = self.signals(args)?;
                Ok(())
            }
            "show" => {
                ensure!(!args.is_empty(), "use show NAME ...");
                self.print(&self.signals(args)?)
            }
            _ => bail!("unknown command '{cmd}'"),
        }
    }

    fn signals(&self, names: &[impl AsRef<str>]) -> Result<Vec<Signal>> {
        names
            .iter()
            .map(|s| Signal::resolve(self.program, s.as_ref()))
            .collect()
    }

    fn assign(&mut self, items: &[impl AsRef<str>], check: bool) -> Result<()> {
        for item in items {
            let (name, text) = item
                .as_ref()
                .split_once('=')
                .context("expected NAME=VALUE")?;
            let signal = Signal::resolve(self.program, name)?;
            let value = signal
                .parse(text)
                .with_context(|| format!("invalid {name}={text}"))?;
            if check {
                let actual = signal.value(&self.plc.mem)?;
                ensure!(
                    actual == value,
                    "scan {} at {} ms: expected {name}={text}, got {}",
                    self.plc.scan,
                    self.plc.elapsed,
                    signal.display(actual)
                );
                self.checks += 1;
            } else {
                signal.set(&mut self.plc.mem, value)?;
            }
        }
        Ok(())
    }

    fn print(&mut self, signals: &[Signal]) -> Result<()> {
        write!(self.out, "scan {} @ {} ms", self.plc.scan, self.plc.elapsed)?;
        for s in signals {
            write!(
                self.out,
                " {}={}",
                s.name,
                s.display(s.value(&self.plc.mem)?)
            )?;
        }
        writeln!(self.out)?;
        Ok(())
    }

    fn advance(&mut self, n: u64) -> Result<()> {
        ensure!(n > 0, "scan count must be positive");
        let watch = std::mem::take(&mut self.watch);
        for _ in 0..n {
            self.plc.step(self.program)?;
            if let Some(id) = self.plc.event.take() {
                let message = self.program.events.get(&id).context("unknown event ID")?;
                writeln!(self.out, "scan {} event {id} {message}", self.plc.scan)?;
            }
            if !watch.is_empty() {
                self.print(&watch)?;
            }
        }
        self.watch = watch;
        Ok(())
    }
}
