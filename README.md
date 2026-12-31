# idec-cc

Compile C-style source on Linux to an editable **WindLDR 9.5 ladder project** for the **IDEC FC6A-C24P1CE**. The standalone Rust compiler runs offline without Python, Wine, IDEC software, credentials or a PLC. WindLDR on Windows performs the final conversion.

**C24 ladder coverage is 186/186 explicit entries** in the [coverage table](docs/coverage.md). Each has at least one source form that converted in WindLDR. This measures mnemonic coverage. Data types, addressing modes, repeat counts, peripheral settings and combinations of operands have narrower support.

| Catalog | Explicitly exercised | How the other entries are handled |
|---|---:|---|
| 42 basic instructions | 41 | WindLDR appends `END` |
| 139 advanced instructions | 137 | WindLDR supplies `LRET`. `RAMPL` requires a different CPU. |
| 8 additional WindLDR 9.5 editor macros | 8 | All exercised |

The original 181 entries come from IDEC B-2342(2), chapter 3 and appendix A. The additional eight come from the C24 instruction picker. A C-style program compiles directly to ladder. Only an explicit `SCRPT` call can invoke an existing WindLDR script.

## Try it

From a source checkout, install stable Rust with Cargo and a C compiler for the bundled zlib dependency. The first build downloads the locked crates unless they are already cached. The `./idec-cc` launcher builds the release binary if needed. To build it explicitly, run `cargo build --release --locked`.

The resulting `target/release/idec-cc` is a standalone Linux executable with the project templates embedded. You can copy it to another compatible Linux machine and run it directly. In the Linux ZIP, run the included `./idec-cc` binary.

```sh
./idec-cc list examples/timer.fc
./idec-cc build examples/timer.fc
./idec-cc inspect build/timer.pjw
```

Copy **build/timer.pjw** to Windows, open it in WindLDR 9.5 and check the module configuration. Open **Programs → Subroutines → 0 Subroutine** to see the editable rungs. Main Program contains a run-status contact `M8125` and `LCAL 0`. Use **Convert** (Ctrl+M) in WindLDR. There is no script to import.

```c
bit enable = I0;
bit inhibit = I1;
bit ready = M3;
bit done = T1;

when (enable && !inhibit) TIM(done, 50);
when (done) OUT(ready);

scan {
    M4 = ready;
}
```

The first rung uses a normally open input in series with a normally closed input and a 100 ms timer with a preset of 50. The second rung drives M3 from the timer contact. The third copies M3 to M4. All three are native ladder.

The following screenshot shows the series and parallel paths at the end of [native.fc](examples/native.fc) in WindLDR.

![Two ladder rungs with series and parallel timer contacts](docs/native.png)

`build` also accepts `compile` as its command name. Use `-o DIRECTORY` to change the output directory. Each successful build replaces the same-named output. A failed build may leave an older project on disk. Keep the source file and save manual project edits separately. Builds use a fixed C24 configuration with specific port settings selected for communication blocks, as described below.

## Language

* Declare `bit` and numeric aliases and unsigned 16-bit `const` values before the program. Addresses are explicit. Global aliases and array base names populate the WindLDR tag table.
* Use `scan { ... }` for sequential code. A top-level `when (condition) INSTRUCTION(...);` emits a rung before the scan block. A program can consist entirely of these rungs. Within `scan` the same syntax emits a rung in place.
* Use `!`, `&&` and `||` for NC contacts, series paths and parallel paths. Conditions can include comparisons. `rising(x)` and `falling(x)` use SOTU and SOTD with the PLC's native startup behavior. Logical operands represent ladder inputs and may all be evaluated.
* Bit assignment drives an `OUT` coil. In `if (I0) Q1 = I1;`, Q1 is on only while both inputs are on. A false condition turns it off. Numeric assignments still leave their register unchanged when the condition is false.
* Use `set(Q1)` to latch Q1 on and `reset(Q1)` to clear it. The explicit `toggle` helper changes state on every enabled scan. Use an edge condition for one change per transition. See [coils.fc](examples/coils.fc).
* Numeric expressions support `+ - * /`, comparisons and compound assignments. Integer types also support `%`, `++` and `--`. Use `& | ^ ~` with `word` or `dword` and `<< >>` with a `word` and a constant distance from 0 through 15. Guard variable divisors and review arithmetic flags.
* Define functions before the scan, with callees first. Each function gets its own named ladder subroutine. Calls emit LCAL. Call depth is limited to four levels including the scan. See [functions.fc](examples/functions.fc) and [typed calls](examples/parameters_values.fc).
* [branches.fc](examples/branches.fc) shows multiple outputs sharing an input path. [flow.fc](examples/flow.fc) demonstrates `master` and `skip_if`. These map to native master-control and jump regions with their own hold/reset semantics.
* [counters.fc](examples/counters.fc) shows the six counter types. Supply the address, preset, and input conditions in the manual's pin order. Double-word counters own two counter numbers. [shift.fc](examples/shift.fc) shows SFR and SFRN.
* [compare.fc](examples/compare.fc), [blocks.fc](examples/blocks.fc), [time.fc](examples/time.fc), [float.fc](examples/float.fc) and [buffers.fc](examples/buffers.fc) show direct instructions and argument order. Float instructions operate on paired D registers. CVDT supports all 25 numeric type pairs. TADD and TSUB use time mode 0, and FIFO calls use format 0. DI and EI accept only the limited group selections in the compiler.

### Coils and scan order

```c
scan {
    if (I4 && I1 && Q4) Q1 = 1;  // Three contacts in series, then OUT Q1
    if (I0) Q2 = I2;            // Select one source for Q2
    else Q2 = I3;
    if (I5) set(M10);           // Stay on until I6 clears the latch
    if (I6) reset(M10);
}
```

`if (enabled) Q1 = 1;`, `Q1 = enabled;` and `when (enabled) OUT(Q1);` have the same effect. Assigning zero drives the coil off. To clear it only when a condition is true, use `if (condition) reset(Q1);`.

Alternative arms of an `if` or `switch` can feed one output. Separate assignments execute in ladder order, so the last `OUT` wins even when its contacts are open. Use `Q1 = I0 || I1;` to combine independent requests. Keep a single owner for each output. A subroutine that is never called during a scan does not execute its coils.

The compiler uses contacts directly where possible. It can save a condition in an internal relay when the body changes a contact, an edge must be sampled once, or a network exceeds the ladder grid.

### Comments and tag names

```c
bit cycle_done = I0;
word cycles = D50;
bit service_due = M10;

scan {
    // Count one cycle on each rising edge.
    if (rising(cycle_done)) cycles++;
    service_due = cycles >= 100; /* Schedule maintenance. */
}
```

Open **View → Tag Name** to display aliases on the ladder. **View → Device Address** shows physical addresses. The first global name declared at an address becomes its tag, including the base of an array. Constants, loop indexes, function parameters, block locals and temporary registers have no global tags.

Both `//` and `/* ... */` comments become editable rung comments. A leading comment or a trailing comment on the same line as the semicolon goes on the first rung of the statement. When several statements share a rung, their notes are combined. File headers and comments on global declarations go on the first emitted rung. See [comments.fc](examples/comments.fc).

![WindLDR showing generated tag names and the Rung Comment editor](docs/comments.png)

In Wine the inline comment area can appear blank. Select the rung and use **Home → Rung Comment** to read and edit the note. The project stores UTF-8, but the Wine editor displayed `≥` as `=` in a test. Use ASCII comparisons such as `>=` in comments.

### Branches and loops

```c
word mode = D0;
word setpoint = D1;
scan {
    switch (mode) {
        case 1:
        case 2:
            if (I0) setpoint = 80;
            else if (I1) setpoint = 40;
            else setpoint = 0;
            break;
        default:
            setpoint = 0;
    }
}
```

An `if` or `else` accepts a single statement or a braced block. An `else` binds to the nearest unmatched `if`. A `switch` evaluates an integer selector once. Use unique literal or named constant labels and at most one `default`. Cases fall through until `break` or the end of the switch. Each case has its own local scope. See [decisions.fc](examples/decisions.fc).

```c
const size = 8;
word readings[size] = D100;
word total = D0;
scan {
    word sum = 0;
    for (word i = 0; i < size; i++) {
        if (readings[i] == 65535) break;
        if (readings[i] == 0) continue;
        sum += readings[i];
    }
    total = sum;
}
```

The compiler expands a bounded `for` into editable rungs. Declare an `int` or `word` index in the header. Use nonnegative constant bounds, `<`, `<=`, `>`, `>=` or `!=`, and a step of `++`, `--`, `+=` or `-=` with a positive constant magnitude. The index is a read-only constant in each copy of the body. `break` exits the innermost loop or switch. `continue` advances the innermost loop, including from a nested switch. Review rung count and scan time for large loops. Every copy of an instruction that owns a device, such as a timer, needs a distinct address. See [loops.fc](examples/loops.fc) and [nested.fc](examples/nested.fc).

### Numeric registers and expressions

| Alias type | WindLDR mode | Value | Registers |
|---|---|---|---:|
| `word` | W | unsigned 16-bit | 1 |
| `int` | I | signed 16-bit | 1 |
| `dword` | D | unsigned 32-bit | 2 |
| `long` | L | signed 32-bit | 2 |
| `float` | F | single precision | 2 |

```c
word raw = D0;
float volts = D10;
float magnitude = D12;
scan {
    volts = float(raw) * 10.0 / 4095.0;
    magnitude = sqrt(pow(volts, 2.0) + 1.0);
    M0 = volts >= 4.5;
}
```

A bare D address has type `word`. Declare each wider or signed register with its type. In the example, `volts` occupies D10 and D11. The project stores the upper word first. Avoid overlapping aliases. Numeric operands must agree in type. Literals inherit the expression type, with plain decimal fractions such as `-1.25` available for floats. Use an explicit cast such as `float(raw)` or `int(volts * 100.0)` to convert between register types.

The functions `sqrt`, `pow`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `rad`, `deg`, `log10`, `loge` and `exp` take float expressions and return a float. Each call emits a ladder block. See [expressions.fc](examples/expressions.fc), [typed.fc](examples/typed.fc) and [relations.fc](examples/relations.fc).

Expressions use the low 16 bits of a `word` or `int` product. Integer division selects the quotient for `/` and the remainder for `%`. Direct instruction calls expose the full result at the supplied base. Allow two registers for `MUL` and `SUM`, two for `DIV` in W, I or F mode, and four for `DIV` in D or L mode. The latter stores the quotient first and the remainder two registers later. See [modes.fc](examples/modes.fc) and the [numeric coverage table](docs/coverage.md#numeric-operands).

### Register arrays and indexing

```c
const size = 8;
word cursor = D0;
word raw = D1;
float samples[size] = D100;

scan {
    if (rising(I0)) {
        samples[cursor] = float(raw) * 0.01;
        cursor = (cursor + 1) % size;
    }
    M0 = samples[size - 1] > 5.0;
}
```

Arrays map existing D registers. A declaration allocates no initialization rungs. The example occupies D100 through D115. Subscripts count elements from zero, so `samples[7]` starts at D114. Use a positive literal or a previously declared `const` for the length. The compiler checks the full span of the declaration and rejects constant indexes outside the array. Constant integer expressions are evaluated without wrapping.

A runtime subscript must be a `word` expression. The compiler snapshots each distinct subscript once per statement, checks it against the array length, and uses **P15** for the word offset. Reserve P15 for the compiler when using runtime indexing. An out-of-bounds read returns zero. An out-of-bounds write leaves the array unchanged. The right-hand expression still runs. Word arithmetic can wrap before the bounds check, and an invalid read can supply a zero divisor. Guard the index first when these cases matter.

Use runtime subscripts in assignments, expressions and conditions. For direct instruction operands, select a constant element or use repeat syntax. For example, `samples[]` starts at element zero and `samples[2][]` starts at element two. The compiler checks static spans against the remaining array capacity. Raw register addresses can still overlap declared arrays. See [arrays.fc](examples/arrays.fc) and [indexed.fc](examples/indexed.fc).

### Conversions and typed blocks

* `word(x)`, `int(x)`, `dword(x)`, `long(x)` and `float(x)` emit native CVDT. All [25 conversion pairs](docs/coverage.md#cvdt-conversions) have fixtures. Conversion to an integer discards the fractional part and clips values to the destination range. These are PLC conversion semantics (B-2342(2), pp. 10-19–10-20).
* `CVDT(source, destination)` takes its modes from the declared operands. For compatibility, an untyped D destination in a direct CVDT call selects float and writes two registers. Use a declared `word` destination for a one-word unsigned result. `CVDT(rawValues[], volts[], 4)` converts four elements with independent source and destination strides.
* `NSET(1.0, 2.0, 3.0, samples[0])` writes consecutive elements. The compiler accepts one to six sources to fit one rung. `NRS(8, 0.0, samples[0])` fills eight elements. Both blocks use the destination type. See [transfers.fc](examples/transfers.fc).
* `CMP_EQ`, `CMP_NE`, `CMP_LT`, `CMP_LE`, `CMP_GT` and `CMP_GE` accept each numeric mode with a matching register or literal. A disabled comparison block retains its output. See [compare_modes.fc](examples/compare_modes.fc).

### Native repeat operands

```c
long sample = D100;
long adjusted = D120;
scan {
    when (I0) ADD(sample[], -5, adjusted[], 4);
}
```

Each `[]` enables Repeat on that operand. The final count is a literal or named constant from 1 to 99. The example emits one ADD(L) block that reads four pairs starting at D100, D102, D104 and D106, subtracts five from each and writes four pairs starting at D120. Unmarked operands stay fixed. The compiler checks the entire register span, including extra result words. Use this syntax with `MOV`, `MOVN`, `ADD`, `SUB`, `MUL`, `DIV`, `ANDW`, `ORW`, `XORW` and `CVDT`. See [repeat.fc](examples/repeat.fc).

### Functions and local variables

```c
word inputValue = D0;
word limited = D1;

word clamp(word sample, word maximum) {
    word result = sample;
    if (result > maximum) result = maximum;
    return result;
}

scan {
    limited = clamp(inputValue, 500);
}
```

Use `void`, `bit` or a numeric result type. Parameters are typed scalars passed by value. The compiler writes arguments directly to parameter slots when safe and saves intermediate values across nested calls. A value-returning function must end with one `return expression;`. Nested calls and calls inside expressions are supported. Recursion and early returns are unavailable.

Inside a block, a declaration such as `word n = D0;` copies the current value. A top-level declaration with the same spelling aliases the device. A local without an initializer starts at zero each time execution reaches the declaration. Use distinct names within enclosing scopes. For state that must persist across scans, use a global PLC address. See [locals.fc](examples/locals.fc).

The compiler allocates locals, parameters and results from the bottom of the reserved banks. Expression temporaries and saved conditions grow from the top. Storage is reused across sibling scopes and statements, with separate space for live parent expressions and subroutines. Exceeding the available space produces a compile error.

### Macros and labels

```c
macro advance(word value) {
    value++;
}

scan {
    when (rising(I0)) advance(D20);
    when (rising(I1)) advance(D30);
}
```

A `macro` definition before the functions declares an editable WindLDR user-defined macro with a single writable D argument. Its parameter becomes A1. Each call becomes a `UMACRO` block. WindLDR expands these calls during conversion. Macro bodies support word expressions and cannot contain other macro calls, branches to labels or master-control regions. [macros.fc](examples/macros.fc) shows two definitions. Uppercase `MACRO` is a separate editor instruction for packing character data into registers.

[labels.fc](examples/labels.fc) uses explicit `LABEL`, `LJMP` and `DJNZ`. Labels are global numbers from 0 to 255. The scan reserves 0 and functions reserve successive numbers starting at 1. Jumps must target a label in the same section. Keep `LABEL` at top level and bound any backward branch to avoid excessive scan times. WindLDR supplies the function boundaries and the final program end (B-2342(2), chapters 4 and 13).

### Advanced blocks

| Examples | Forms and configuration |
|---|---|
| [refresh](examples/refresh.fc), [display](examples/display.fc) | `COMRF()` connects directly to the rail. `DISP` and `DGRD` use four BCD digits. `NSET` writes one to six numeric elements per block. `MSG` draws one line of up to 24 ASCII characters at priority zero. |
| [records](examples/records.fc) | `MOVC` accepts 1–1023 printable ASCII bytes, with a terminator added. Quoted strings have no escape syntax. `DLOG` and `TRACE` take an alphanumeric folder name, one decimal word, completion relay and status base. Configure storage in WindLDR. |
| [analog](examples/analog.fc) | `XYFS` uses two constant points. `SCALE`, `FLWA` and `FLWP` use the default settings of the example blocks. Review control registers and allow space for the logged data. |
| [calendar](examples/calendar.fc) | `WKTIM` and `WKTBL` use register operands. `WEEK` and `YEAR` use one register-controlled parameter tab with sample initial values. Set the schedule and clock for your installation. |
| [pulse](examples/pulse.fc), [motion](examples/motion.fc) | The numbered suffix selects the channel. `ABS` and `JOG` select channel 1. These disabled rungs exercise alternative output modes that can share physical terminals. Inspect initialization inputs even when execution is disabled. |
| [process](examples/process.fc), [parameters](examples/parameters.fc) | `PID` uses the 0–4095 range. `PIDA` and `PIDD` use register I/O with example settings. PIDD instances are numbered in project order. Review tuning, limits and control direction. The setup macros use fixed initialization data. |
| [external](examples/external.fc) | `SCRPT(D0, D10)` selects a script ID from D0 and reserves D10–D11 for results. Register the script in WindLDR Script Manager. Literal IDs 1–255 require a registered script before conversion. The compiler emits no script body. Configure e-mail and network resources separately. |

The [C24P1CE hardware specifications](https://ca.idec.com/idec-ca/en/USD/medias/B-1722-0-FC6A-Users-MAN-E-23.pdf?context=bWFzdGVyfHJvb3R8MjcyOTM0NjZ8YXBwbGljYXRpb24vcGRmfGhlZC9oNTIvOTY3NDA2NDU5MjkyNi9CLTE3MjItMC1GQzZBLVVzZXJzLU1BTi1FLTIzLnBkZnxkYWJlZWEzNjEzNjliYjQ0M2RlOGU5NzhiNzk2NGFlYjU2ZDdkNTgxOWVmOTlmOTFjNTA5ZWRiYjgzY2Y2YzVl#page=52) list four pulse outputs with different frequency limits. Ordinary `RAMP1` and `RAMP2` are available. The two-axis interpolation instruction [RAMPL](https://www.jfknudtzen.no/content/uploads/2026/05/FC6A-Ladder-Programming-Manual.pdf#page=353) requires a Plus or CAN J1939 transistor-output CPU.

### Communication settings

Compilation and verification are offline. No device is contacted. These instructions change the **generated project's settings**, which would take effect if you download it. The CLI reports profile changes during build. Check each setting in WindLDR before use.

* `TXD`, `RXD`, `CWRD` and `CWWT` select User Protocol on serial port 1 with 115200 baud, 7E1. The [protocol](examples/protocol.fc) macros take a trigger relay, local register, remote register number, completion relay base and status register base. They use a rising edge and a repeat count of one. Keep their completion and status areas separate.
* `ETXD` and `ERXD` select User Communication Server for connection 1 on TCP port 2102, with access restricted to the placeholder IP `192.0.2.1`. Review the network configuration and access restrictions for the installation. [transfer.fc](examples/transfer.fc) uses both profiles. Its transfers use one register with no conversion.
* Other projects keep the baseline settings. The three alternative main ladder files under `tools/` were saved by the editor for serial, TCP and combined operation.

## Limits and verification

The current project targets onboard C24 I/O. I and Q addresses end in 0 through 7. The compiler reserves **M7900–M7997** and **D7900–D7999** for intermediate values. Internal relay numbers also end in 0 through 7. Keep indirect accesses, HMI writes, array ranges and work areas clear of those devices. Review device ownership, retention, peripheral settings, pulse behavior and scan time for the actual installation. The compiler cannot prove every dynamic address, timing condition, register overlap or instruction combination valid.

All [50 example projects](docs/verification.tsv) were converted offline in licensed English WindLDR 9.5 under Wine. The verifier checks successful conversion, a nonempty code member, subroutine mnemonics in order and saved ladder elements including wiring and operand fields. It also checks the saved tags and rung comments. The checks account for WindLDR state IDs, axis selectors and editor macro expansion. These examples are conversion tests. Runtime behavior on native Windows and on an FC6A has not been tested. The compiler has no PLC connection or download functionality. Review and simulate before any hardware use.

```sh
cargo test --locked
./idec-cc catalog
./tools/coverage > docs/coverage.md
```

The optional offline verifier runs only when requested. Run it from the repository root or set `IDEC_CC_ROOT` to the directory containing `.local/prefix`.

```sh
./idec-cc verify examples/functions.fc
./tools/check-builds
```

The verifier needs the licensed local WindLDR installation in `.local/prefix`, Wine with WoW64 and Wine Mono, Xvfb, GNU coreutils and x86_64-w64-mingw32-gcc. It creates a temporary copy of the prefix, opens a generated project on a private display, converts it, reads the saved result and discards the copy. The Windows UI driver depends on English dialogs and the default layout. Set `IDEC_DEBUG=1` for a failure screenshot if ImageMagick is installed. To open an example interactively, use `tools/windldr build/timer.pjw` on a graphical desktop.

This workspace already has WindLDR installed. On a fresh verification machine, `tools/install-windldr` stages the suite 5.1 installer, checks the standalone package, then opens the WindLDR installer. Install the bundled prerequisites, use the default English location, register normally and skip the optional USB driver for offline work. Keep the installer, serial file, and Wine prefixes private.

## Implementation

The compiler and command-line tools are Rust. `src/parse.rs` produces typed statements. `src/check.rs` validates numeric operations and register spans. `src/coils.rs` and `src/lower.rs` produce ordered networks. The listing and the project writer consume the same networks. `src/drawing.rs` writes ladder geometry and operands. `src/catalog.rs` contains the instruction tables and fixed editor settings. `src/project.rs` handles project members and deterministic compression.

The baseline `tools/scan.pjw` contains module settings and the call to subroutine 0. The executable embeds this file and the three communication profiles. It constructs circuits from source and leaves the mnemonic cache empty for conversion in WindLDR. Native builds contain neither SIP scripts nor compiled COD. To extract a converted project’s code, use `./idec-cc inspect project.pjw --extract-cod project.cod`. The destination must be a new file.

The project format is based on observed editor saves and is version-specific. To extend coverage, create a small ladder example in a WindLDR subroutine, save before conversion, inspect the subroutine fields, add operand checks and drawing elements, then verify the result against WindLDR's converted project. Add a source fixture and regenerate the coverage table. Some advanced functions also need project configuration beyond their rung elements.

### Migration checks

The [reference fixtures](tests/fixtures/README.md) capture revision `e4d5268`. The Rust suite checks 127 successful compilations for identical listings and project bytes, 176 exact diagnostics, and 72 simulated scan results. The examples also check all 186 explicit entries, 126 instruction and type combinations, repeat forms, and all 25 conversion pairs. These are finite regression checks. They do not establish hardware behavior.

Run `cargo test --locked --test windldr -- --ignored` to check existing converted examples in `.local/verified/`. Use `./tools/check-builds` to perform fresh conversions. Run `./tools/package` with the `zip` command installed to test and assemble both ZIP files under `build/`.

## References

* [IDEC FC6A-C24P1CE specifications](https://www.idec.com/en-us/automation/programmable-logic-controller/micro-plc/fc6a-microsmart-plc/fc6a-c24p1ce)
* [IDEC FC6A Ladder Programming Manual B2342(2)](https://www.jfknudtzen.no/content/uploads/2026/05/FC6A-Ladder-Programming-Manual.pdf), especially chapters 2 through 4, the instruction chapters and appendix A
* WindLDR 9.5 installed Help, Subroutine and keyboard shortcuts
