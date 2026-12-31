# Compiler reference data

The reference is revision `e4d5268`, the last Python implementation. These fixtures contain data only. Cargo tests read them without Python, Wine or a network connection.

* `python.jsonl` records the 303 distinct source programs passed to the compiler during the 62 original tests and the example sweep. An `example` names a file in `examples/`. A `source` contains an inline program. Each success records SHA-256 for the UTF-8 mnemonic listing including line endings and the entire gzip-compressed project. Each rejection records the exact compiler diagnostic including the line number.
* `scans.jsonl` records 72 scenarios from the array and control-flow tests. The listing digest identifies the program. Each row contains the input memory and expected final values, excluding compiler scratch and the run contact. The Rust interpreter in `tests/scans.rs` implements just the instructions used in these scenarios.

The parity test checks that the compiler names its entry point `0 RungC Runtime`, then restores `0 Subroutine` in memory for comparison with the original hashes. Project tests check the current archive paths and embedded title.

Run `cargo test --locked` to compare the compiler against these results. An intentional behavior change should include a reviewed fixture update. Keep the baseline independent of the implementation under test.

For intentional numeric changes, `tests/parity.rs` supplies hand-written equivalent programs keyed by the original fixture row. It compares both the complete listing and the project bytes. Rows 76, 188, 224, 258 and 302 now fold constant expressions. Rows 270, 272 and 273 now accept lossless promotions and are checked against explicit casts. The original captures remain unchanged.
