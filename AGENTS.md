# Working on RungC

[RungC](https://github.com/wpbirney/RungC) is a C-style language for PLC ladder logic. Use **RungC** for the language and project, `.rc` for source files, and `rungc` for the Rust crate, Linux executable and CLI. The checkout directory may still have an older name.

Start with the [walkthrough](docs/getting-started.md), [language reference](docs/language.md), [controller backends](docs/backends.md) or [FC6A instruction index](docs/coverage.md).

## Controller selection

* Each program targets one controller. Keep fixed addresses and controller-specific instructions in the `.rc` file. Omit the address for an automatically allocated global. For new IDEC programs, put `target "idec.fc6a-c24p1ce";` before declarations.
* The IDEC FC6A-C24P1CE is the only registered production target and the default for older files without a declaration. An unknown explicit ID must fail before device checks, project writes or verification. Run `./rungc targets` to see what the installed compiler supports.
* Keep compilation native to Linux and offline. The FC6A backend emits editable WindLDR 9.5 `.pjw` projects. WindLDR on Windows performs final conversion. Generate ladder directly. Emit `SCRPT` only for explicit calls to user-registered scripts. There is no PLC communication or download step.
* AutomationDirect CLICK is a future candidate. Keep support claims tied to specific models, implemented operations and tested project formats.

## Run and test

Work from the repository root. The `./rungc` launcher builds `target/release/rungc` as needed. Source builds require stable Rust with Cargo, a C compiler for the pinned zlib dependency and the locked crates. The standalone executable embeds its templates.

```sh
./rungc targets
./rungc map examples/coils.rc
./rungc list examples/coils.rc
./rungc sim examples/timer.rc examples/timer.sim
./rungc build examples/coils.rc
./rungc inspect build/coils.pjw
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Review [TODO.md](TODO.md) for planned work. Use `-o DIRECTORY` to isolate builds. A successful build replaces the project with the same stem. A failed build can leave a stale file. Save manual WindLDR edits separately.

## Where to make changes

| Area | Files under `src/` | Responsibility |
|---|---|---|
| Shared language | `rungc.rs` | Tokenization, comments, line numbers, target declaration, scalar names and expression grammar |
| Dispatch | `backend.rs`, `main.rs`, `lib.rs` | Controller registry, output interface, CLI and public API |
| Language server | `lsp.rs`, `lsp/` | Editor buffer analysis, protocol and language features. The parser optionally records bindings for navigation. See [editor setup](docs/editors.md) and `tests/lsp.rs`. |
| IDEC entry point | `fc6a.rs` | FC6A compiler, project notices, output and verification adapter |
| IDEC frontend | `parse.rs`, `model.rs`, `check.rs`, `fold.rs` | Statements, scopes, device addresses, types, numeric promotion, constant folding, operands and register spans |
| IDEC memory | `memory.rs` | Reserve explicit devices and instruction spans, then fit automatic globals into the lowest available M and D ranges. Check `tests/memory.rs`. |
| IDEC instructions | `catalog.rs`, `coverage.rs` | Instruction definitions, editor settings and coverage report |
| IDEC ladder | `coils.rs`, `lower.rs`, `ladder.rs` | Coil paths, scan order, scratch allocation, networks and listings |
| Native simulator | `sim.rs`, `sim/` | FC6A network execution, typed memory, timing and [.sim scenarios](docs/simulator.md) |
| Standard library | `stdlib.rs`, `lower/events.rs`, `log_viewer.html` | Stable event codes, FC6A FIFO and DLOG networks, offline CSV viewer. Check `tests/logging.rs` and `tests/scans.rs`. |
| WindLDR | `drawing.rs`, `project.rs`, `verify.rs` | Geometry, operands, tags, comments, deterministic project bytes and editor checks |

Use `rungc::backend::compile` to honor the controller named in a source file. Use `rungc::compile` or `rungc::compile_for` when working specifically with typed IDEC networks. The CLI routes `map`, `list`, `build` and `verify` through the selected backend. `inspect`, `catalog` and `coverage` are currently IDEC-specific.

For another controller, implement a `Backend` descriptor and the `Program` interface, then register the descriptor in `TARGETS`. Keep `DEFAULT` stable. Reuse the shared expression parser. Extract common statement parsing as needed and keep device rules, instruction capabilities, storage and file formats in the controller implementation. Report unsupported operations at the source line. See the test-only backend in `src/backend.rs`.

## Preserve scan behavior

* Bit `=` drives an `OUT` coil. A false guard turns it off. Use explicit `set` and `reset` for latching. A disabled numeric write leaves its destination unchanged. Preserve scan order and merge alternative paths to one coil where appropriate.
* Check numeric changes with `tests/numeric.rs`. Insert lossless promotions as casts in the typed expression tree. Keep direct PLC instruction operands strict. Preserve carry observations through M8003 and select subscript snapshots before folding their expressions.
* Prefer direct contacts. The first rung of `examples/coils.rc` should read `LOD I4`, `AND I1`, `AND Q4`, `OUT Q1`. Save a condition when needed for edge sampling, earlier values or ladder grid limits.
* On FC6A, reserve M7900–M7997 and D7900–D7999 for compiler storage. Runtime indexing uses P15. Check full spans, including paired values, repeat counts and extra result words.
* Every executed `log()` queues an event. Keep the generated FIFO separate from user FIFO format 0. Preserve message IDs, ordering and the in-flight word across busy scans and write failures. Run `./rungc verify examples/logging/pump.rc` for an offline WindLDR check. Open `build/pump.events.html` after building the example and load `examples/logging/sample.csv` to exercise the viewer.
* Preserve global alias tags, editable rung comments and readable spacing between functions. Keep listings and serialized ladder consistent.

## Verification by change

* **Targets and CLI** — `tests/targets.rs` checks selection, errors and byte parity with unmarked sources. `tests/projects.rs` covers standalone use, project structure and coverage. The top-level `examples/*.rc` sweep assumes FC6A. Keep future controller examples separate from that sweep.
* **Language and scan semantics** — Add a focused regression test. `tests/scans.rs` interprets a subset of instructions. `tests/parity.rs` checks listings, project hashes and diagnostics against historical data. Keep the [reference fixtures](tests/fixtures/README.md) independent of the implementation under test.
* **Simulation** — Run `cargo test --locked --test simulation`. Keep the original test interpreter independent. Reject unsupported networks before the first scan and update the simulator guide when adding instructions.
* **Editors** — Keep `rungc lsp` stdout reserved for protocol traffic. Run `cargo test --locked --test lsp` and `tools/check-editors nvim`. For VS Code, install client dependencies in `editors/vscode` with `npm ci` and run `tools/check-editors vscode` on a graphical display. Keep local editor settings and unrelated `.rc` file associations intact.
* **Documentation and coverage** — Update the language reference with syntax changes. `tests/documentation.rs` builds complete `c` fences in the README, walkthrough and reference and checks `ladder` fences against the preceding program. Regenerate `docs/coverage.md` with `./tools/coverage > docs/coverage.md` when examples or coverage change. The 186 explicit FC6A entries each have at least one exercised form. Operand and mode coverage are separate.
* **WindLDR projects** — `tools/scan.pjw` contains the main program and baseline configuration. Main calls `0 RungC Runtime` with `LCAL 0`. Programs using `init` or `log()` begin Runtime with `M8120` enabling `LCAL 1`. Keep logger setup before user statements in `1 RungC Init` and the SD writer at the end of Runtime. User functions start at 2 with Init and 1 otherwise. The three `tools/*.ldr` files supply alternate communication settings. Treat template edits as project configuration changes. `tools/windldr.c` drives the optional offline editor check.
* **Packaging** — `./tools/package` runs release tests and produces `build/rungc-linux.zip` and `build/FC6A-C24P1CE-ladder.zip`. The Linux archive includes this guide.

## Optional WindLDR checks

* `cargo test --locked --test windldr -- --ignored` compares the current programs with previously converted projects in `.local/verified/`.
* `./rungc verify examples/comments.rc` performs a fresh offline conversion using licensed WindLDR under Wine. `./tools/check-builds` runs the full sweep. Set `RUNGC_ROOT` to the directory containing `.local/prefix` when using the standalone binary elsewhere. See [verification prerequisites](README.md#limits-and-verification).
* Keep `docs/verification.tsv` tied to actual conversion results. Report native tests, saved-project comparisons, fresh conversions and hardware testing separately.

## Repository hygiene

Review `git status --short` before staging. Keep `serial.txt`, installers, Wine prefixes and everything under `.local/` private. Leave personal programs such as `test.rc` untracked unless requested. Generated projects and ZIPs belong in `build/`. The upstream repository is `git@github.com:wpbirney/RungC.git` on `main`.
