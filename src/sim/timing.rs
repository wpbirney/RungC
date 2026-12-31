use super::{Machine, Network, Test, contact};
use anyhow::Result;

#[derive(Default)]
pub(super) struct Timer {
    remaining: u64,
    active: bool,
    last_scan: u64,
}

#[derive(Default)]
pub(super) struct Counter {
    pulse: bool,
    down: bool,
    current: u32,
}

impl Machine {
    pub(super) fn timer(&mut self, r: &Network, enabled: bool) -> Result<()> {
        let key = &r.args[0];
        let preset = self.mem.read(&r.args[1], "W")? as u64;
        let tick = match r.op.trim_end_matches('O') {
            "TML" => 1000,
            "TIM" => 100,
            "TMH" => 10,
            "TMS" => 1,
            _ => unreachable!(),
        };
        let off_delay = r.op.ends_with('O');
        let t = self.timers.entry(key.clone()).or_default();
        // On-delay starts timing at enable. Off-delay is armed by an
        // enabled scan and counts down only after the input switches off.
        if enabled == off_delay {
            t.remaining = preset * tick;
            t.active = false;
        } else {
            if !t.active && !off_delay {
                t.remaining = preset * tick;
            }
            t.active = true;
            if preset == 0 {
                t.remaining = 0;
            }
            if t.remaining > 0 && t.last_scan != self.scan {
                t.remaining = t.remaining.saturating_sub(self.ms);
                t.last_scan = self.scan;
            }
        }
        let done = if off_delay {
            enabled || t.remaining > 0
        } else {
            enabled && t.remaining == 0
        };
        self.mem.put(key, done as u32);
        self.mem.put(
            &format!("TC{}", &key[1..]),
            t.remaining.div_ceil(tick) as u32,
        );
        self.mem.put(&format!("TP{}", &key[1..]), preset as u32);
        Ok(())
    }

    pub(super) fn counter(&mut self, r: &Network, pins: &[Test]) -> Result<()> {
        let key = &r.args[0];
        let preset: u32 = r.args[1].parse()?;
        let reset = contact(&self.mem, &pins[0])?;
        let pulse = contact(&self.mem, &pins[1])?;
        let third = pins
            .get(2)
            .map(|t| contact(&self.mem, t))
            .transpose()?
            .unwrap_or(false);
        let c = self.counters.entry(key.clone()).or_default();
        let up = pulse && !c.pulse;
        let down = third && !c.down;
        c.pulse = pulse;
        c.down = third;
        let done = if r.op.starts_with("CNT") {
            if reset {
                c.current = 0;
            } else if up && c.current < preset {
                c.current += 1;
            }
            !reset && c.current >= preset
        } else {
            let (inc, dec) = if r.op.starts_with("CDP") {
                (up && !third, down && !pulse)
            } else {
                (up && third, up && !third)
            };
            if reset {
                c.current = preset;
            } else if inc {
                c.current = c.current.wrapping_add(1);
            } else if dec {
                c.current = c.current.wrapping_sub(1);
            }
            if r.op.len() == 3 {
                c.current &= 65535;
            }
            c.current == 0
        };
        self.mem.put(key, done as u32);
        self.mem.put(&format!("CC{}", &key[1..]), c.current);
        self.mem.put(&format!("CP{}", &key[1..]), preset);
        Ok(())
    }
}
