//! Compile controller-specific RungC programs to editable ladder.

pub mod backend;
pub mod catalog;
mod check;
mod coils;
pub mod coverage;
mod drawing;
mod fc6a;
mod fold;
mod include;
pub mod ladder;
mod lower;
mod memory;
mod model;
mod parse;
pub mod project;
mod rungc;
mod sim;
mod stdlib;
pub mod verify;

pub use fc6a::{compile, compile_file, compile_for};
pub use model::{Cpu, Target};
