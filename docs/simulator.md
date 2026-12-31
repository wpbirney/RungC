# Running PLC scenarios on Linux

[Home](../README.md) · [Language reference](language.md) · [Example timer](../examples/timer.rc) · [Timer scenario](../examples/timer.sim)

Use `rungc sim` to run the compiled FC6A ladder in memory. Each invocation starts a fresh controller with zeroed memory. It needs only the Linux binary, your RungC source and optionally a text scenario. It never connects to a PLC, runs WindLDR or creates a project.

## Try a scan

```sh
./rungc sim examples/count.rc --set enable=1,count=98 --scans 3 --scan-ms 5 --watch count,I0
```

```text
scan 1 @ 5 ms count=99 I0=1
scan 2 @ 10 ms count=100 I0=1
scan 3 @ 15 ms count=100 I0=1
OK  scans=3 elapsed_ms=15 assertions=0
```

The default is one 10 ms scan. `--scan-ms` sets a fixed positive whole number of simulated milliseconds per scan. The simulator never sleeps. Use `--set` for initial values and `--watch` for a trace of each scan. Both flags accept comma-separated lists and can be repeated. Without a scenario or watch list you get a final snapshot of written user devices in raw form.

## Test a sequence

```sh
./rungc sim examples/timer.rc examples/timer.sim
./rungc sim examples/coils.rc examples/coils.sim
```

The timer preset is 50 ticks of 100 ms. Save the following as `delay.sim` and run `./rungc sim examples/timer.rc delay.sim` to check both sides of the timeout.

```text
# Stop one scan before the five-second boundary.
set enable=1 inhibit=0
scan 499
expect ready=0 TC1=1
watch ready TC1
scan
expect ready=1 TC1=0
set inhibit=1
scan
expect ready=0 TC1=50
```

A scenario controls the scan count, so omit `--scans`. Use `-` for a scenario on standard input, for example `printf 'scan 2\nexpect count=2\n' | ./rungc sim examples/count.rc - --set enable=1`.

Use one command per line. Separate entries with spaces. Blank lines and comments beginning with `#` or `//` are ignored.

| Command | Meaning |
|---|---|
| `set I0=1 speed=120` | Change values before the next scan. Values persist until changed by the script or ladder. |
| `scan` or `scan 10` | Execute one or more complete scans. |
| `expect ready=1 D0=42` | Check the current values immediately, without advancing time. |
| `watch Q0 count` | Replace the per-scan trace list. A bare `watch` stops tracing. |
| `show count samples[2]` | Print current values once. |

A failed assertion stops at the first mismatch and returns a nonzero exit code. The error includes the scenario line, scan number, simulated time, expected value and actual value. Execution errors include the subroutine, rung and source line. A scenario must execute at least one scan.

## Names and values

* Use global variable names, zero-based array elements or raw addresses. `./rungc map program.rc` shows which variables share a device. Declared names take precedence over raw addresses. Bit selectors such as `D0.1` are unsupported. Typed access follows the declaration. For example, setting a `float` at D10 updates both D10 and D11, upper word first. Reading `D10` directly gives the unsigned high word.
* Use `0`/`1`, `off`/`on` or `false`/`true` for bits. Integers accept decimal and `0x` hexadecimal. Float values and expectations round to single precision and compare exactly. Use a ladder range check when a tolerance is required.
* You can seed user I, Q, M, R and D devices. Compiler scratch, system relays, timer and counter state and P15 are read-only to the scenario. Observe timer contacts with `T1`, remaining ticks with `TC1` and presets with `TP1`. For counters use `C1`, `CC1` and `CP1`. A double counter exposes the combined value at its base.
* A `set` is a memory write. It does not force a value through subsequent ladder operations. A later `OUT` or assignment can change it during the same scan.

## Execution model

The simulator runs the compiled networks in ladder order. Calls enter the same subroutines seen in `rungc list`. Changes are visible to later rungs. Memory, timers, counters and edge history persist across scans in the same invocation.

* `M8120` is on for scan 1 and `M8125` is on throughout RUN. `M8121`, `M8122` and `M8123` use 1 s, 100 ms and 10 ms square waves, sampled at scan start with an initial low half-cycle. The trace timestamp is the end of the scan. A slow scan can miss clock transitions.
* `rising` and `falling` remember each edge instruction separately. An input already high on the first scan does not trigger a rising pulse. Start low for a scan to test a transition to high.
* `TML`, `TIM`, `TMH` and `TMS` use 1000, 100, 10 and 1 ms ticks respectively. Add `O` for off-delay. A timing scan consumes one scan duration, including the first active scan. Fractional ticks carry forward. An on-delay resets when disabled. An off-delay starts off, arms when enabled and counts down after disable. A nonzero changed preset takes effect on reset. An unexecuted timer does not advance. Repeated calls cannot charge a timer twice per scan.
* `CNT` counts rising pulses until reset or completion. For `CDP` and `CUD` apply the preset input before counting. The double-word variants use 32 bits. The `CC_EQ` and `CC_GE` contacts cannot compare either half of a double-word counter.
* `log()` uses the generated FIFO. The simulator prints an event at writer launch and models a successful completion at the next scan. This lets you check ordering and queue overflow. There is no SD I/O, failure injection or emulation of the three FIFO hardware status flags.

## Coverage and limits

This release models ordinary coils and latches, series and parallel contacts, comparison contacts and blocks, `LCAL`, `skip_if`, timers, counters and the networks used by expressions, functions, indexing, loops and switches. Numeric support includes typed `MOV`, `MOVN`, `CVDT`, `INC`, `DEC`, `ADD`, `SUB`, `MUL`, `DIV`, word logic, whole-word shifts, `XCHG`, `NSET`, `NRS` and floating-point math. Results use FC6A word widths and paired registers. `M8003` exposes carry and borrow for integer addition and subtraction, including increment and decrement. For shifts it holds the last bit shifted out.

The compiler supports more instructions than this simulator. Unsupported instructions stop the run before scan 1, even in disabled branches. Examples include `master`, macros, user FIFO and DLOG instructions, SCRPT, motion, PID, communications and hardware peripherals. Only the clock, RUN, first-scan and carry relays above are modeled among system devices.

This is a deterministic software model. It stops on arithmetic errors such as division by zero. It does not model controller fault handling, retentive restart, physical I/O delays, hardware timing jitter or exact firmware math-library rounding. Verify machine behavior and safety interlocks independently before commissioning.
