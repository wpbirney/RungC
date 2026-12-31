# Your first RungC program

[Home](../README.md) · [Language reference](language.md) · [Instruction index](coverage.md)

Count completed pump cycles and turn on a service reminder at 100. You'll use one input, one data register and one internal relay. You can build and inspect the project on Linux without a PLC.

## 1. Read the source

Open [examples/comments.rc](../examples/comments.rc). The example is ready to build. For your own programs, use a text editor and save the file with a `.rc` extension.

```c
target "idec.fc6a-c24p1ce";

// Record a completed cycle.
bit cycle_done = I0;
word cycles = D50;
bit service_due = M10;

scan {
    /* A pulse lasts one scan.
     * Count only rising edges. */
    if (rising(cycle_done)) {
        cycles++; // Increment the cycle count.
    }
    service_due = cycles >= 100; // Check the pump's "A & B" line at >= 100 cycles.
}
```

The `target` declaration selects the IDEC FC6A-C24P1CE. The three names below it refer to actual PLC addresses. `word cycles = D50;` gives D50 a name. It leaves the existing value in D50 alone.

The PLC executes `scan` repeatedly. On a transition from off to on, `rising(cycle_done)` enables the increment for one scan. Using `if (cycle_done)` would count every scan while the input stayed high.

## 2. Follow the value across scans

Assume D50 already contains 98 and the input was low. The comparison sees the count **after** the increment in the same scan.

| Scan | I0 | Rising edge? | D50 after increment check | M10 |
|---:|---:|:---:|---:|:---:|
| 1 | 0 | No | 98 | Off |
| 2 | 1 | Yes | 99 | Off |
| 3 | 1 | No | 99 | Off |
| 4 | 0 | No | 99 | Off |
| 5 | 1 | Yes | 100 | On |
| 6 | 0 | No | 100 | On |

M10 stays on because the comparison remains true. If D50 drops below 100, the coil turns off the next time the rung runs. To keep a reminder on until a separate acknowledgement, see [latching with `set` and `reset`](language.md#coils-and-scan-order).

## 3. Preview the ladder

From the repository root or the extracted Linux package, run the following command. For build prerequisites see the [README](../README.md#from-rungc-to-ladder).

```sh
./idec-cc list examples/comments.rc
```

```ladder
// Record a completed cycle.
// A pulse lasts one scan.
// Count only rising edges.
// Increment the cycle count.
LOD I0
SOTU
INC(W) D50

// Check the pump's "A & B" line at >= 100 cycles.
LC>=(W) D50 100
OUT M10
```

The first rung loads I0, detects the rising edge (`SOTU`) and increments the word in D50. The second rung compares D50 to 100 and drives M10. The lines beginning with `//` show which notes will appear on each rung.

## 4. Build an editable project

```sh
./idec-cc build examples/comments.rc
./idec-cc inspect build/comments.pjw
```

`build` writes the project. `inspect` lists its members and sizes. The Linux build ends here. Check that the build succeeded before copying the file, since a failed build can leave an older file in place.

## 5. Open it in WindLDR

1. Copy `build/comments.pjw` to Windows and open it in WindLDR 9.5.
2. Check the CPU and module configuration. In Main Program, the run contact `M8125` enables `LCAL 0`.
3. Open **Programs → Subroutines → 0 Subroutine** to find the two generated rungs.
4. Select **View → Tag Name** to see `cycle_done`, `cycles` and `service_due`. Switch back with **View → Device Address**. Select a rung and open **Home → Rung Comment** to see its notes.
5. Run **Convert** (Ctrl+M) and review the result. Save any manual edits separately to keep them across rebuilds.

![WindLDR displaying the generated device names and rung comment](comments.png)

## What to try next

* **A delayed output** — [timer.rc](../examples/timer.rc) shows how to enable an instruction with `when`.
* **A selector and a latch** — [coils.rc](../examples/coils.rc) drives outputs from alternative paths and handles an alarm acknowledgement.
* **Reusable code** — [functions.rc](../examples/functions.rc) compiles functions to named ladder subroutines.
* **A specific instruction** — find its name in the [instruction index](coverage.md) and follow the example link for operand order.
