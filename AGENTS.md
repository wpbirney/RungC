# Working on RungC

**RungC** is the language. Use `.rc` for its source files and `idec-cc` for the compiler. Start with [the walkthrough](docs/getting-started.md), [the reference](docs/language.md) and [the instruction index](docs/coverage.md).

## Project boundaries

* A RungC file targets one controller. Start new IDEC examples with `target "idec.fc6a-c24p1ce";`. Keep device addresses inline. An explicit unsupported controller must fail before any project is written. See [controller backends](docs/backends.md) for extending the compiler.
* Keep the compiler native to Linux and written in Rust. The release executable embeds the templates and builds offline. It generates an editable WindLDR 9.5 `.pjw` for the FC6A-C24P1CE. WindLDR performs final conversion on Windows.
* Emit ladder directly. `SCRPT` is available only as an explicit call to a user-registered script. Keep Wine and licensed IDEC software optional for verification. The project has no PLC communications or download step.
* Keep `serial.txt`, installers, Wine prefixes and everything in `.local/` private. Leave user programs such as `test.rc` out of commits unless requested. Generated projects and ZIPs belong in `build/`. Review `git status --short` before staging.

## Quick checks

Run commands from the repository root. The launcher builds the release binary as needed. Building from source requires stable Rust, Cargo and a C compiler for the pinned zlib dependency.

```sh
./idec-cc targets
./idec-cc list examples/coils.rc
./idec-cc build examples/coils.rc
./idec-cc inspect build/coils.pjw
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Use `-o DIRECTORY` for a separate build destination. Successful builds replace the existing project with the same stem. Keep manual WindLDR edits separate. Use `./tools/package` to test and assemble both ZIPs when changing distribution contents.

## Compiler map

| Files under `src/` | Responsibility |
|---|---|
| `rungc.rs` | Shared tokens, comments, controller declaration, scalar type names and expression grammar |
| `backend.rs`, `fc6a.rs` | Controller registry, output interface and IDEC adapter |
| `main.rs`, `lib.rs` | CLI, public compiler entry points |
| `parse.rs`, `model.rs`, `check.rs` | Source syntax, scoped names, devices, types, operand and register span checks |
| `catalog.rs`, `coverage.rs` | Instruction definitions, editor settings and coverage report |
| `coils.rs`, `lower.rs` | Coil paths, control flow, scratch allocation and instruction order |
| `ladder.rs` | Common network representation and mnemonic listing |
| `drawing.rs`, `project.rs` | Ladder geometry, binary operands, tags, comments, project members and deterministic compression |
| `verify.rs` | Offline conversion and comparison with saved WindLDR projects |

`tools/scan.pjw` supplies the main program and baseline configuration. The three `tools/*.ldr` files supply alternate communication settings. Treat changes to these files as project configuration changes. `tools/windldr.c` drives the optional offline editor check.

## Preserve scan behavior

* Bit `=` drives `OUT`. A false guard turns the coil off. Only explicit `set` and `reset` latch and clear. A disabled numeric write leaves its destination alone. Preserve scan order and merge alternative paths to the same coil where appropriate.
* Prefer direct contacts. The first rung of `examples/coils.rc` should be `LOD I4`, `AND I1`, `AND Q4`, `OUT Q1`. Save a condition when needed to preserve edge sampling, earlier values or grid fit.
* Reserve M7900–M7997 and D7900–D7999 for compiler storage. Runtime indexing uses P15. Check full register spans, including paired values, repeat counts and extra result words.
* Preserve global alias tags, editable rung comments and readable spacing between functions. Keep source listings and serialized ladder consistent.

## Changing the language or instruction set

1. Add a focused `examples/*.rc` program or a regression test. Check the listing, generated project and relevant diagnostics. For scan semantics, see `tests/scans.rs` and its limited instruction interpreter.
2. Update [the language reference](docs/language.md). In the README, tutorial and reference, use `c` fences for complete programs and `ladder` fences for the preceding program's exact listing. `tests/documentation.rs` builds these programs and compares their listings.
3. Regenerate `docs/coverage.md` with `./tools/coverage > docs/coverage.md` when examples or coverage change. `tests/projects.rs` checks the generated report, project structure and other invariants. The 186 entries count explicit C24 mnemonics with at least one exercised form. Operand and mode coverage are separate.
4. Keep the reference data in `tests/fixtures/` independent. The historical compiler is gone. `tests/parity.rs` compares listings, project hashes and diagnostics against its recorded outputs. Review intentional behavioral changes against [the fixture notes](tests/fixtures/README.md) before updating expected values.

## Optional WindLDR checks

* `cargo test --locked --test windldr -- --ignored` compares existing converted projects in `.local/verified/` with the current sources. This requires those saved files.
* `./idec-cc verify examples/comments.rc` runs a fresh offline conversion with licensed WindLDR under Wine. `./tools/check-builds` runs the full sweep. See [verification prerequisites](README.md#limits-and-verification).
* Keep `docs/verification.tsv` tied to actual conversion results. Distinguish native tests, saved-project comparisons, fresh conversions and hardware testing when reporting results.
