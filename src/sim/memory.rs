//! PLC words are stored separately, including the halves of a paired value.
//! f64 is an exact carrier for every 32-bit integer and f32, never a PLC mode.
use crate::{
    catalog::mode,
    check::limits,
    ladder::Program,
    model::{Device, Target, words},
};
use anyhow::{Result, anyhow, bail, ensure};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Memory(pub BTreeMap<String, u32>);

pub(super) fn kind(m: &str) -> &'static str {
    match m {
        "W" => "word",
        "I" => "int",
        "D" => "dword",
        "L" => "long",
        "F" => "float",
        _ => unreachable!("invalid numeric mode {m}"),
    }
}

pub(super) fn offset(d: &str, by: i64) -> Result<String> {
    let n: i64 = d
        .strip_prefix('D')
        .ok_or_else(|| anyhow!("expected D register, got {d}"))?
        .parse()?;
    Ok(format!("D{}", n + by))
}

pub(super) fn supported_device(key: &str) -> Result<()> {
    if let Some((bank, n)) = key.split_at_checked(1)
        && matches!(bank, "M" | "D")
        && let Ok(n) = n.parse::<u32>()
        && (8000..10000).contains(&n)
    {
        ensure!(
            bank == "M" && matches!(n, 8003 | 8120..=8123 | 8125),
            "unsupported system device {key}"
        );
    }
    Ok(())
}

pub(super) fn normal(n: f32) -> Result<f32> {
    ensure!(n == 0.0 || n.is_normal(), "invalid or out-of-range float");
    Ok(n)
}

impl Memory {
    pub fn get(&self, key: &str) -> u32 {
        self.0.get(key).copied().unwrap_or_default()
    }

    pub fn put(&mut self, key: &str, v: u32) {
        if let Some(old) = self.0.get_mut(key) {
            *old = v;
        } else {
            self.0.insert(key.into(), v);
        }
    }

    pub fn bit(&self, key: &str) -> bool {
        self.get(key) != 0
    }

    fn address(&self, key: &str) -> Result<String> {
        match key.strip_suffix(":P15") {
            Some(d) => offset(d, self.get("P15") as i64),
            None => Ok(key.into()),
        }
    }

    pub fn read(&self, key: &str, m: &str) -> Result<f64> {
        if !key.starts_with('D') && key != "P15" {
            return if m == "F" {
                Ok(normal(key.parse()?)? as f64)
            } else {
                Ok(key.parse::<i64>()? as f64)
            };
        }
        let key = self.address(key)?;
        let mut raw = self.get(&key);
        if words(m) == 2 && key != "P15" {
            raw = (raw << 16) | self.get(&offset(&key, 1)?);
        }
        Ok(match m {
            "W" => raw as u16 as f64,
            "I" => raw as i16 as f64,
            "D" => raw as f64,
            "L" => raw as i32 as f64,
            "F" => normal(f32::from_bits(raw))? as f64,
            _ => bail!("unknown operand mode {m}"),
        })
    }

    pub fn write(&mut self, key: &str, m: &str, n: f64) -> Result<()> {
        let key = self.address(key)?;
        let raw = if m == "F" {
            normal(n as f32)?.to_bits()
        } else {
            n as i64 as u32
        };
        if key == "P15" {
            self.put(&key, raw);
        } else if words(m) == 2 {
            self.put(&key, raw >> 16);
            self.put(&offset(&key, 1)?, raw & 65535);
        } else {
            self.put(&key, raw & 65535);
        }
        Ok(())
    }
}

pub(super) struct Signal {
    pub name: String,
    address: String,
    mode: &'static str,
}

impl Signal {
    pub fn resolve(p: &Program, name: &str) -> Result<Self> {
        let (base, index) = if let Some((base, tail)) = name.split_once('[') {
            (
                base,
                Some(
                    tail.strip_suffix(']')
                        .ok_or_else(|| anyhow!("expected ] in {name}"))?
                        .parse::<i64>()?,
                ),
            )
        } else {
            (name, None)
        };
        let (address, m) = if let Some(var) = p.variables.get(base) {
            ensure!(
                var.length.is_none() || var.kind != "bit",
                "simulation of internal FIFO flags is unavailable"
            );
            let m = mode(var.kind);
            let key = match (var.length, index) {
                (None, None) => var.address.clone(),
                (Some(n), Some(i)) if (0..n).contains(&i) => offset(&var.address, i * words(m))?,
                (Some(n), _) => bail!("{name} requires an index in 0..{n}"),
                _ => bail!("{name} is not an array"),
            };
            (key, m)
        } else if name == "P15" {
            (name.into(), "current")
        } else {
            let d = Device::parse(name, Target::default())?;
            (d.to_string(), mode(d.kind()))
        };
        ensure!(
            !address.contains('.'),
            "bit selectors are unavailable in simulation"
        );
        supported_device(&address)?;
        let m = match address.get(..2) {
            Some("TC" | "TP" | "CC" | "CP") => "current",
            _ => m,
        };
        Ok(Self {
            name: name.into(),
            address,
            mode: m,
        })
    }

    pub fn parse(&self, s: &str) -> Result<f64> {
        match self.mode {
            "" => match s {
                "1" | "true" | "on" => Ok(1.0),
                "0" | "false" | "off" => Ok(0.0),
                _ => bail!("{} needs 0 or 1", self.name),
            },
            "F" => {
                let value = normal(s.parse()?)?;
                ensure!(
                    value != 0.0
                        || !s
                            .split(['e', 'E'])
                            .next()
                            .unwrap()
                            .bytes()
                            .any(|b| matches!(b, b'1'..=b'9')),
                    "float underflow"
                );
                Ok(value as f64)
            }
            m => {
                let n = if let Some(x) = s.strip_prefix("0x") {
                    i64::from_str_radix(x, 16)?
                } else {
                    s.parse::<i64>()?
                };
                let (lo, hi) = if m == "current" {
                    (0, u32::MAX as i64)
                } else {
                    limits(kind(m))?
                };
                ensure!((lo..=hi).contains(&n), "{} outside {lo}..{hi}", self.name);
                Ok(n as f64)
            }
        }
    }

    pub fn set(&self, mem: &mut Memory, v: f64) -> Result<()> {
        let a = &self.address;
        ensure!(
            a.starts_with(['I', 'Q', 'M', 'D', 'R'])
                && !matches!(
                    a.as_str(),
                    "M8003" | "M8120" | "M8121" | "M8122" | "M8123" | "M8125"
                ),
            "{} is simulator-controlled",
            self.name
        );
        if matches!(a.as_bytes()[0], b'D' | b'M') {
            ensure!(
                !(7900..8000).contains(&a[1..].parse::<u32>()?),
                "{a} is compiler scratch"
            );
        }
        if self.mode.is_empty() {
            mem.put(a, v as u32);
            Ok(())
        } else {
            mem.write(a, self.mode, v)
        }
    }

    pub fn value(&self, mem: &Memory) -> Result<f64> {
        match self.mode {
            "" | "current" => Ok(mem.get(&self.address) as f64),
            m => mem.read(&self.address, m),
        }
    }

    pub fn display(&self, v: f64) -> String {
        if self.mode == "F" {
            (v as f32).to_string()
        } else {
            v.to_string()
        }
    }
}
