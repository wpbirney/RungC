//! Source-level standard library. Controllers provide the implementation of each call.

use crate::include::Location;
use anyhow::{Result, ensure};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Events {
    pub messages: BTreeMap<u16, String>,
    pub first_line: Option<Location>,
}

impl Events {
    pub fn register(&mut self, code: Option<u16>, message: &str, line: Location) -> Result<u16> {
        ensure!(!message.trim().is_empty(), "log needs a nonblank message");
        // Stable wire format: FNV-1a over UTF-8, mapped to a nonzero word.
        // No probing: a new event must never silently renumber an existing one.
        let id = code.unwrap_or_else(|| {
            let hash = message.bytes().fold(2166136261u32, |h, b| {
                (h ^ u32::from(b)).wrapping_mul(16777619)
            });
            (hash % 65535 + 1) as u16
        });
        ensure!(id != 0, "log code must be 1..65535");
        let existing = self
            .messages
            .entry(id)
            .or_insert_with(|| message.to_owned());
        ensure!(
            existing == message,
            "log code {id} already means '{existing}', use log(code, \"message\") with a different code"
        );
        self.first_line.get_or_insert(line);
        Ok(id)
    }
}
