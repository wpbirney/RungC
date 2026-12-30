# idec-cc

Compile C-style source on Linux to an editable **WindLDR 9.5 ladder project** for the **IDEC FC6A-C24P1CE**. A build uses Python 3.10+ and the files in this directory. It runs offline without Wine, IDEC software, credentials or a PLC. WindLDR on Windows performs the final conversion.

**Coverage is partial.** The examples exercise 127 of 181 catalog mnemonics, comprising 41 of 42 basic and 86 of 139 advanced entries. The [coverage table](docs/coverage.md) links each supported instruction to source and flags the gaps. Each entry counts once if at least one form works. Many operand types, modes, repeat counts and indirect addressing combinations remain outside the language. The catalog includes `SCRPT` for accounting. The compiler never generates it.

## Try it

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

`build` also accepts `compile` as its command name. Use `-o DIRECTORY` to change the output directory. Each successful build replaces the same-named output. A failed build may leave an older project on disk. Keep the source file and save manual project edits separately. Builds start with the same C24 project settings every time.

## Language

* Declare `bit` and `word` aliases and unsigned `const` values before the program. Addresses are explicit. Aliases apply in the source. The editor displays PLC addresses.
* Use `scan { ... }` for sequential code. A top-level `when (condition) INSTRUCTION(...);` emits a rung before the scan block. A program can consist entirely of these rungs. Within `scan` the same syntax emits a rung in place.
* Use `!`, `&&` and `||` for NC contacts, series paths and parallel paths. Conditions can include comparisons. `rising(x)` and `falling(x)` use SOTU and SOTD with the PLC's native startup behavior. Logical operands represent ladder inputs and may all be evaluated.
* Assigning a bit at scan level drives a coil each scan. Inside a conditional, assignment retains the old value when that path is skipped. Explicit `when (x) OUT(M0);` drives M0 off whenever x is false. Use `set`, `reset` and `toggle` for state changes. `toggle` operates on every enabled scan. Use an edge condition for one change per transition.
* Integer expressions use 16-bit words. Operators include `+ - * / % & | ^ ~ << >>`, comparisons, compound arithmetic and bitwise assignments, and postfix increments and decrements. Shift amounts are constants from 0 through 15. Multiplication uses the low word, division the quotient, and remainder the next word. Native `MUL`, `DIV` and `SUM` calls write a register pair. Guard variable divisors and review arithmetic flags.
* Use parameterless `void` functions before the scan. Define callees first. Calls compile to LCAL and each function gets its own named ladder subroutine. State lives in PLC devices. Call depth is limited to four levels including the scan. See [functions.fc](examples/functions.fc).
* [branches.fc](examples/branches.fc) shows multiple outputs sharing an input path. [flow.fc](examples/flow.fc) demonstrates `master` and `skip_if`. These map to native master-control and jump regions with their own hold/reset semantics.
* [counters.fc](examples/counters.fc) shows the six counter types. Supply the address, preset, and input conditions in the manual's pin order. Double-word counters own two counter numbers. [shift.fc](examples/shift.fc) shows SFR and SFRN.
* [compare.fc](examples/compare.fc), [blocks.fc](examples/blocks.fc), [time.fc](examples/time.fc), [float.fc](examples/float.fc) and [buffers.fc](examples/buffers.fc) show direct instructions and argument order. Float instructions operate on paired D registers. CVDT supports word-to-float, TADD and TSUB use time mode 0, and FIFO calls use format 0. DI and EI accept only the limited group selections in the compiler.

## Limits and verification

The current project targets onboard C24 I/O. I and Q addresses end in 0 through 7. The compiler reserves **M7900–M7997** and **D7900–D7999** for intermediate values. Internal relay numbers also end in 0 through 7. Keep indirect accesses, HMI writes, array ranges and work areas clear of those devices. Review device ownership, retention, peripheral settings, pulse behavior and scan time for the actual installation. The compiler cannot prove every dynamic address, timing condition, register overlap or instruction combination valid.

The 19 example projects were converted offline in licensed English WindLDR 9.5 under Wine. The verifier checks successful conversion, a nonempty code member, subroutine mnemonics in order and saved ladder elements including wiring and operand fields. Conversion allocates internal state IDs for one-shots. This check accounts for those IDs. These examples are conversion tests. Runtime behavior on native Windows and on an FC6A has not been tested. No PLC communication is implemented. Review and simulate before any hardware use.

```sh
python3 -m unittest discover -s tests
./idec-cc catalog
./tools/coverage > docs/coverage.md
```

The optional offline verifier is separate from the Linux compiler.

```sh
./idec-cc verify examples/functions.fc
./tools/check-builds
```

The verifier needs the licensed local WindLDR installation in `.local/prefix`, Wine with WoW64 and Wine Mono, Xvfb, GNU coreutils and x86_64-w64-mingw32-gcc. It creates a temporary copy of the prefix, opens a generated project on a private display, converts it, reads the saved result and discards the copy. The Windows UI driver depends on English dialogs and the default layout. Set `IDEC_DEBUG=1` for a failure screenshot if ImageMagick is installed. To open an example interactively, use `tools/windldr build/timer.pjw` on a graphical desktop.

This workspace already has WindLDR installed. On a fresh verification machine, `tools/install-windldr` stages the suite 5.1 installer, checks the standalone package, then opens the WindLDR installer. Install the bundled prerequisites, use the default English location, register normally and skip the optional USB driver for offline work. Keep the installer, serial file, and Wine prefixes private.

## Implementation

The parser in `idec_cc/compiler.py` produces typed statements. `lower.py` builds ordered ladder networks. `native.py` writes WindLDR 9.5 subroutine elements, coordinates, wires and operands. The fixed `tools/scan.pjw` contains the module settings and call to subroutine 0. New circuits are assembled directly from the source. There is no layout cache. The project contains no SIP script, compiled COD, or stale mnemonic cache. `project.py` reads the project member table without extracting files to the filesystem.

The project format is based on observed editor saves and is version-specific. To extend coverage, create a small ladder example in a WindLDR subroutine, save before conversion, inspect the subroutine fields, add operand checks and drawing elements, then verify the result against WindLDR's converted project. Add a source fixture and regenerate the coverage table. Some advanced functions also need project configuration beyond their rung elements.

## References

* [IDEC FC6A-C24P1CE specifications](https://www.idec.com/en-us/automation/programmable-logic-controller/micro-plc/fc6a-microsmart-plc/fc6a-c24p1ce)
* [IDEC FC6A Ladder Programming Manual B2342(2)](https://www.jfknudtzen.no/content/uploads/2026/05/FC6A-Ladder-Programming-Manual.pdf), especially chapters 2 through 4, the instruction chapters and appendix A
* WindLDR 9.5 installed Help, Subroutine and keyboard shortcuts
