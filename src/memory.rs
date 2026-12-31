//! FC6A global storage. Parse with symbolic bases, then place globals after
//! all fixed devices and instruction operand spans are known.

use crate::{include::Location, ladder::Variable, model::Device};
use anyhow::{Result, anyhow};
use indexmap::IndexMap;
use std::{fmt::Write, ops::Range};

// Relay addresses skip 8 and 9 in the units place. Use dense offsets internally.
fn relay_index(n: i64) -> i64 {
    n / 10 * 8 + n % 10
}

fn relay_number(i: i64) -> i64 {
    i / 8 * 10 + i % 8
}

#[derive(Clone)]
struct Pool(Vec<Range<i64>>);

impl Pool {
    // Keep sorted, half-open ranges so adjacent claims can overlap or repeat.
    fn reserve(&mut self, start: i64, width: i64) {
        let end = start + width;
        let first = self.0.partition_point(|r| r.end <= start);
        let last = self.0.partition_point(|r| r.start < end);
        if first >= last {
            return;
        }
        let left = self.0[first].start..start;
        let right = end..self.0[last - 1].end;
        self.0.splice(
            first..last,
            [left, right].into_iter().filter(|r| !r.is_empty()),
        );
    }

    fn allocate(&mut self, width: i64, align: i64) -> Option<i64> {
        let start = self.0.iter().find_map(|r| {
            let base = (r.start + align - 1) / align * align;
            (base + width <= r.end).then_some(base)
        })?;
        self.reserve(start, width);
        Some(start)
    }
}

#[derive(Clone)]
struct Global {
    name: String,
    line: Location,
    device: Device,
    length: Option<i64>,
    width: i64,
    align: i64,
}

#[derive(Clone)]
pub struct Memory {
    pub uses_carry: bool,
    words: Pool,
    bits: Pool,
    globals: Vec<Global>,
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            uses_carry: false,
            words: Pool(vec![0..7900, 10000..56000]),
            bits: Pool(vec![
                0..relay_index(7900),
                relay_index(10000)..relay_index(17500),
            ]),
            globals: Vec::new(),
        }
    }
}

pub struct Layout {
    pub variables: IndexMap<String, Variable>,
    pub bases: Vec<i64>,
    pub tags: IndexMap<String, String>,
    pub map: String,
}

impl Memory {
    /// The next declaration owns this slot. Until placement, n is a word
    /// offset relative to the slot, including for constant array subscripts.
    pub fn automatic(&self, kind: &'static str) -> Device {
        let mut d = Device::new(if kind == "bit" { "M" } else { "D" }, 0);
        d.slot = Some(self.globals.len());
        d.numeric = (kind != "bit").then_some(kind);
        d
    }

    pub fn declare(
        &mut self,
        name: &str,
        line: Location,
        d: &Device,
        length: Option<i64>,
        width: i64,
    ) {
        self.globals.push(Global {
            name: name.into(),
            line,
            device: d.clone(),
            length,
            width,
            align: 1,
        });
        self.reserve(d, width);
    }

    pub fn reserve(&mut self, d: &Device, width: i64) {
        if let Some(slot) = d.slot {
            let owner = &mut self.globals[slot];
            owner.width = owner.width.max(d.n + width);
        } else if !d.internal {
            match d.bank.as_str() {
                "D" => self.words.reserve(d.n, width),
                "M" => {
                    let start = relay_index(d.n);
                    self.uses_carry |= (start..start + width).contains(&relay_index(8003));
                    self.bits.reserve(start, width)
                }
                _ => {}
            }
        }
    }

    pub fn workspace(
        &mut self,
        name: &str,
        line: &Location,
        kind: &'static str,
        width: i64,
    ) -> Result<usize> {
        anyhow::ensure!(
            !self
                .globals
                .iter()
                .any(|g| g.name.eq_ignore_ascii_case(name)),
            "{line}: log needs the reserved tag '{name}'"
        );
        let slot = self.globals.len();
        let device = self.automatic(kind);
        self.declare(
            name,
            line.clone(),
            &device,
            (width > 1).then_some(width),
            width,
        );
        Ok(slot)
    }

    pub fn align_relay(&mut self, d: &Device) {
        if let Some(slot) = d.slot {
            self.globals[slot].align = 8;
        }
    }

    pub fn layout(mut self) -> Result<Layout> {
        let mut variables = IndexMap::new();
        let mut bases = vec![0; self.globals.len()];
        let mut tags = IndexMap::new();
        let mut map = String::from("Name\tType\tAddress\tBinding\n");
        for (id, g) in self.globals.iter_mut().enumerate() {
            let d = &mut g.device;
            let binding = if d.slot == Some(id) {
                let base = if d.bank == "M" {
                    self.bits.allocate(g.width, g.align).map(relay_number)
                } else {
                    self.words.allocate(g.width, 1)
                };
                bases[id] = base.ok_or_else(|| {
                    anyhow!(
                        "{}: cannot allocate '{}': no contiguous block of {} {} devices",
                        g.line,
                        g.name,
                        g.width,
                        d.bank
                    )
                })?;
                "auto"
            } else if d.slot.is_some() {
                "alias"
            } else {
                "fixed"
            };
            d.bind(&bases);
            let mut address = d.to_string();
            variables.insert(
                g.name.clone(),
                Variable {
                    address: address.clone(),
                    kind: d.kind(),
                    length: g.length,
                },
            );
            if d.bit.is_none() {
                tags.entry(address.clone())
                    .or_insert_with(|| g.name.clone());
            }
            if g.width > 1 {
                let last = if d.bank == "M" {
                    relay_number(relay_index(d.n) + g.width - 1)
                } else {
                    d.n + g.width - 1
                };
                write!(address, "..{}{last}", d.bank)?;
            }
            let count = g.length.map_or_else(String::new, |n| format!("[{n}]"));
            writeln!(map, "{}\t{}{count}\t{address}\t{binding}", g.name, d.kind())?;
        }
        Ok(Layout {
            bases,
            tags,
            map,
            variables,
        })
    }
}
