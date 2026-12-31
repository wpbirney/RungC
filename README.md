# RungC

**RungC** is a C-style language for writing PLC ladder logic. The `rungc` compiler runs natively on Linux and turns `.rc` source files into editable ladder projects.

[First program](docs/getting-started.md) · [RungC language reference](docs/language.md) · [Neovim and VS Code](docs/editors.md) · [Instruction index](docs/coverage.md) · [Examples](examples/) · [Roadmap](TODO.md)

## Supported controllers

| PLC family | Supported CPU | RungC target ID | Project format | Instruction coverage |
|---|---|---|---|---|
| **IDEC FC6A** | FC6A-C24P1CE | `idec.fc6a-c24p1ce` | WindLDR 9.5 (`.pjw`) | [186/186 explicit entries](#instruction-coverage) |

Run `./rungc targets` to list the controllers available in your compiler. Each target defines the available addresses, instructions and project format. For the FC6A, build on Linux and open the project in WindLDR on Windows for final conversion.

The FC6A-C24P1CE is the default for existing files without a `target` declaration. The compiler rejects unknown IDs. See [controller selection](docs/language.md#controller-selection) for details.

## Editor support

The compiler includes a language server. [Set up Neovim or VS Code](docs/editors.md) to check unsaved code, complete instructions, inspect PLC address allocation on hover and navigate or rename symbols. Both clients start `rungc lsp` locally. Tree-sitter is optional future work.

## From RungC to ladder

Save this as `fan.rc`. The first line selects the controller. Each bit declaration gives a PLC device a name that also appears in WindLDR's tag table.

```c
target "idec.fc6a-c24p1ce";

bit run = I4;
bit permit = I1;
bit ready = Q4;
bit fan = Q1;

scan {
    if (run && permit && ready) fan = 1;
}
```

From a source checkout, install stable Rust with Cargo and a C compiler for the bundled zlib dependency. The first build downloads the locked crates unless they are already cached. The `./rungc` launcher builds the release binary if needed. To build it explicitly, run `cargo build --release --locked`.

The resulting `target/release/rungc` is a standalone Linux executable with the project templates embedded. You can copy it to another compatible Linux machine and run it directly. In the Linux ZIP, run the included `./rungc` binary. The standalone compiler works offline without Wine, IDEC software, credentials or a PLC.

```sh
./rungc list fan.rc
./rungc build fan.rc
./rungc inspect build/fan.pjw
```

The listing shows three contacts in series driving one coil.

```ladder
LOD I4
AND I1
AND Q4
OUT Q1
```

**Bit assignment drives an `OUT` coil.** The fan turns off when any contact opens. Use [`set` and `reset`](docs/language.md#coils-and-scan-order) for a latch. RungC compiles directly to native ladder. Only an explicit `SCRPT` call invokes a registered WindLDR script.

Copy `build/fan.pjw` to Windows. In WindLDR 9.5, check the module configuration, open **Programs → Subroutines → 0 RungC Runtime** and run **Convert** (Ctrl+M). The [walkthrough](docs/getting-started.md) shows how to follow a program across scans and find its tags and comments.

`build` also accepts `compile` as its command name. Use `-o DIRECTORY` to change the output directory. Each successful build replaces the same-named output. A failed build may leave an older project on disk. Keep the source file and save manual project edits separately. Some instructions change the [project's communication settings](docs/language.md#communication-settings).

## Automatic memory allocation

Declare a global without an address and RungC finds free storage for it. Pin addresses used by physical I/O or an HMI. Fixed addresses take priority even if declared last.

```c
target "idec.fc6a-c24p1ce";

float temperature;
bit above_limit;
word raw = D0;

scan {
    temperature = float(raw) * 0.1;
    above_limit = temperature > 75.0;
}
```

Here `raw` reserves D0, `temperature` uses D1–D2 and `above_limit` uses M0. Save as `temperature.rc` and run `./rungc map temperature.rc` to see the assignments. Review the map after edits because automatic addresses can move. See [automatic addresses](docs/language.md#automatic-addresses) for arrays, scan behavior and reserved ranges.

For first-scan setup, put an optional [`init { ... }` block](docs/language.md#startup-with-init) before `scan`. It runs once each time the PLC enters RUN, before any top-level `when` rungs or `scan` statements. If you use `init` or `log()`, the first rung of `0 RungC Runtime` calls `1 RungC Init` through `M8120`. The logger sets up its FIFO in Init before your startup code runs.

## Simulate on Linux

Run the compiled ladder with simulated inputs. Watch variables after each scan or check an entire sequence with a `.sim` scenario.

```sh
./rungc sim examples/count.rc --set enable=1 --scans 5 --watch count
./rungc sim examples/timer.rc examples/timer.sim
```

The [simulator guide](docs/simulator.md) covers scripted inputs, assertions, timing and supported instructions. No Wine, WindLDR or PLC is needed. An unsupported instruction or failed assertion returns a nonzero exit status.

## Event logging

The first RungC standard library function is `log()`. Each call queues one event in ladder. Use an edge for one event per transition.

```c
target "idec.fc6a-c24p1ce";

scan {
    if (rising(I0)) log("Pump started");
    if (rising(I2)) log(42, "Motor overload");
}
```

Try `./rungc build examples/logging/pump.rc`. Open `build/pump.events.html` in a browser and drop [sample.csv](examples/logging/sample.csv) onto it. Give technicians the HTML file from the same build as the deployed `.pjw`. It decodes numeric SD-card logs locally, with no installation or network connection.

The FC6A queues up to 254 events behind an active write. See [event logging](docs/language.md#standard-library) for code assignment, overflow, retries and timestamp behavior.

## Instruction coverage

**C24 ladder coverage is 186/186 explicit entries** in the [coverage table](docs/coverage.md). Each has at least one source form that converted in WindLDR. This measures mnemonic coverage. Data types, addressing modes, repeat counts, peripheral settings and combinations of operands have narrower support.

| Catalog | Explicitly exercised | How the other entries are handled |
|---|---:|---|
| 42 basic instructions | 41 | WindLDR appends `END` |
| 139 advanced instructions | 137 | WindLDR supplies `LRET`. `RAMPL` requires a different CPU. |
| 8 additional WindLDR 9.5 editor macros | 8 | All exercised |

The original 181 entries come from IDEC B-2342(2), chapter 3 and appendix A. The additional eight come from the C24 instruction picker.

The following screenshot shows the series and parallel paths at the end of [native.rc](examples/native.rc) in WindLDR.

![Two ladder rungs with series and parallel timer contacts](docs/native.png)

## Limits and verification

The current project targets onboard C24 I/O. I and Q addresses end in 0 through 7. The compiler reserves **M7900–M7997** and **D7900–D7999** for intermediate values. Internal relay numbers also end in 0 through 7. Keep indirect accesses, HMI writes, array ranges and work areas clear of those devices. Review device ownership, retention, peripheral settings, pulse behavior and scan time for the actual installation. The compiler cannot prove every dynamic address, timing condition, register overlap or instruction combination valid.

All [50 example projects](docs/verification.tsv) were converted offline in licensed English WindLDR 9.5 under Wine. The archived project hashes predate the rename of subroutine 0 to `0 RungC Runtime`. The verifier checks successful conversion, a nonempty code member, subroutine mnemonics in order and saved ladder elements including wiring and operand fields. It also checks the saved tags and rung comments. The checks account for WindLDR state IDs, axis selectors and editor macro expansion. These examples are conversion tests. Runtime behavior on native Windows and on an FC6A has not been tested. The compiler has no PLC connection or download functionality. Review and simulate before any hardware use.

```sh
cargo test --locked
./rungc catalog
./tools/coverage > docs/coverage.md
```

The optional offline verifier runs only when requested. Run it from the repository root or set `RUNGC_ROOT` to the directory containing `.local/prefix`.

```sh
./rungc verify examples/functions.rc
./tools/check-builds
```

The verifier needs the licensed local WindLDR installation in `.local/prefix`, Wine with WoW64 and Wine Mono, Xvfb, GNU coreutils and x86_64-w64-mingw32-gcc. It creates a temporary copy of the prefix, opens a generated project on a private display, converts it, reads the saved result and discards the copy. The Windows UI driver depends on English dialogs and the default layout. Set `IDEC_DEBUG=1` for a failure screenshot if ImageMagick is installed. To open an example interactively, use `tools/windldr build/timer.pjw` on a graphical desktop.

On a fresh verification machine, `tools/install-windldr` stages the suite 5.1 installer, checks the standalone package, then opens the WindLDR installer. Install the bundled prerequisites, use the default English location, register normally and skip the optional USB driver for offline work. Keep the installer, serial file, and Wine prefixes private.

## Implementation

The compiler and command-line tools are Rust. [Controller backends](docs/backends.md) describes target selection and the boundary between shared RungC syntax and controller-specific code. For the IDEC target, `src/parse.rs` produces typed statements. `src/check.rs` validates numeric operations and register spans. `src/coils.rs` and `src/lower.rs` produce ordered networks. The listing and the project writer consume the same networks. `src/drawing.rs` writes ladder geometry and operands. `src/catalog.rs` contains the instruction tables and fixed editor settings. `src/project.rs` handles project members and deterministic compression.

The baseline `tools/scan.pjw` contains module settings and the call to subroutine 0. The executable embeds this file and the three communication profiles. It constructs circuits from source and leaves the mnemonic cache empty for conversion in WindLDR. Native builds contain neither SIP scripts nor compiled COD. To extract a converted project’s code, use `./rungc inspect project.pjw --extract-cod project.cod`. The destination must be a new file.

The project format is based on observed editor saves and is version-specific. To extend coverage, create a small ladder example in a WindLDR subroutine, save before conversion, inspect the subroutine fields, add operand checks and drawing elements, then verify the result against WindLDR's converted project. Add a source fixture and regenerate the coverage table. Some advanced functions also need project configuration beyond their rung elements.

### Migration checks

The [reference fixtures](tests/fixtures/README.md) capture revision `e4d5268`. The parity test restores the historical scan title before comparing listing and project hashes. It checks intentional numeric changes against hand-written equivalent programs. The suite also checks diagnostics and 72 historical scan scenarios. The examples cover all 186 explicit entries, 126 instruction and type combinations, repeat forms and all 25 conversion pairs. These are finite regression checks. They do not establish hardware behavior.

Run `cargo test --locked --test windldr -- --ignored` to check existing converted examples in `.local/verified/`. Use `./tools/check-builds` to perform fresh conversions. Run `./tools/package` with the `zip` command installed to test and assemble both ZIP files under `build/`.

## References

* [IDEC FC6A-C24P1CE specifications](https://www.idec.com/en-us/automation/programmable-logic-controller/micro-plc/fc6a-microsmart-plc/fc6a-c24p1ce)
* [IDEC FC6A Ladder Programming Manual B2342(2)](https://www.jfknudtzen.no/content/uploads/2026/05/FC6A-Ladder-Programming-Manual.pdf), especially chapters 2 through 4, the instruction chapters and appendix A
* WindLDR 9.5 installed Help, Subroutine and keyboard shortcuts

## License

Copyright © 2026 Wilson Birney

RungC is licensed under the [GNU General Public License, version 3 only](LICENSE) (`GPL-3.0-only`), without warranty.

You can keep your PLC source private and distribute your compiled projects under your own terms. The [permission for generated output](OUTPUT-EXCEPTION.md) covers RungC material included in generated files, including project templates and the event viewer. Third-party rights still apply.
