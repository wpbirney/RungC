# RungC language reference

[Home](../README.md) · [First program](getting-started.md) · [Instruction index](coverage.md) · [Example sources](../examples/)

RungC uses C-style statements to describe a PLC scan. The entry `.rc` file specifies the controller it runs on. This reference covers RungC on the IDEC FC6A-C24P1CE. Run `./rungc list path/to/program.rc` to see the instructions in execution order.

| Task | Read |
|---|---|
| Choose the controller | [Controller selection](#controller-selection) · [Program structure](#program-structure) |
| Initialize on the first scan | [Startup with init](#startup-with-init) |
| Name PLC devices | [Declarations and addresses](#declarations-and-addresses) · [Automatic addresses](#automatic-addresses) · [Comments and tag names](#comments-and-tag-names) |
| Control an output | [Coils and scan order](#coils-and-scan-order) · [Contacts and edges](#contacts-and-edges) |
| Use an instruction | [Rungs and instruction calls](#rungs-and-instruction-calls) · [Advanced blocks](#advanced-blocks) · [Communication settings](#communication-settings) |
| Choose a path or repeat code | [Branches and loops](#branches-and-loops) · [Native repeat operands](#native-repeat-operands) |
| Work with data | [Operators](#operators) · [Numeric registers](#numeric-registers-and-expressions) · [Arrays](#register-arrays-and-indexing) · [Conversions](#conversions-and-typed-blocks) |
| Reuse logic | [Multiple source files](#multiple-source-files) · [Functions and local variables](#functions-and-local-variables) · [Macros and labels](#macros-and-labels) |
| Resolve a compiler error | [Common diagnostics](#common-diagnostics) |

## Controller selection

For new programs, start with `target "idec.fc6a-c24p1ce";`. Run `./rungc targets` for the exact, case-sensitive IDs available in your compiler. An explicit controller declaration comes before all other declarations. Comments may precede it. A second declaration, a misplaced declaration or an unsupported ID stops the build.

Files without a target retain the original FC6A-C24P1CE default. Most short examples below use that default. `list`, `build` and `verify` all select the same controller from the source.

RungC gives programs a common syntax for variables, expressions and scan logic. Each controller defines its available operations, device names, operand types, limits and output format. Keep the addresses in the source file. Porting a program involves reviewing those bindings and the instructions used, including their scan behavior. Selecting a target never translates vendor-specific calls to approximate equivalents.

## Program structure

After the optional controller declaration, write these parts in order. Include at least one executable statement in `init`, a top-level `when` or `scan`.

1. Declare global constants, variables and register arrays.
2. Define any `macro` blocks.
3. Define functions, placing each function before its callers.
4. Write an optional `init { ... }` block.
5. Write any top-level `when` rungs.
6. Write up to one `scan { ... }` block.

Main Program calls **Programs → Subroutines → 0 RungC Runtime** with `LCAL 0`. Runtime calls **1 RungC Init** on the first scan if the program uses `init` or `log()`. On **every scan**, including the first, top-level `when` rungs run in source order followed by the statements inside `scan`. Functions have separate subroutines that run when called. End simple statements with `;` and group statements with braces.

### Startup with init

Use one top-level `init` block to set defaults each time the PLC enters RUN, including after STOP → RUN. Declare shared variables at file scope. Locals declared inside `init` go out of scope at its closing brace.

The example resets a per-run count. Assigning a value in `init` overwrites even a retained register, so leave lifetime totals and operator settings alone if they should survive a restart.

```c
target "idec.fc6a-c24p1ce";

word cycles;

init {
    cycles = 0;
    log("Controller started");
}

scan {
    if (rising(I0)) cycles++;
}
```

On FC6A the first rung of Runtime uses `M8120` to enable `LCAL 1`. Later scans skip that subroutine entirely. A bit assignment there executes its `OUT` once. An assignment to the same device later in the scan can overwrite it. Use `scan` for outputs that must track a condition continuously.

When a program uses `log()`, RungC puts the event queue setup at the beginning of **1 RungC Init**, before any statements in your `init` block. You can log a message there immediately. A program with only `init` is valid. The generated scan still services pending log writes on subsequent scans.

## Multiple source files

Compile the entry file to build the whole program. In [the fan example](../examples/multifile/fan.rc), [devices.rc](../examples/multifile/devices.rc) declares the I/O aliases and [control.rc](../examples/multifile/control.rc) defines `updateFan`.

```rungc
target "idec.fc6a-c24p1ce";

#include "devices.rc"
import "control.rc";

scan {
    updateFan();
}
```

```sh
./rungc list examples/multifile/fan.rc
./rungc sim examples/multifile/fan.rc examples/multifile/fan.sim
./rungc build examples/multifile/fan.rc
```

Both forms insert the named file at the directive. Put each directive on its own line. Use double quotes around the path. The semicolon is required for `import` and optional for `#include`. A trailing comment can share the line.

- Resolve relative paths from the directory of the file containing the directive. For example, if `lib/control.rc` includes `"limits.rc"`, RungC reads `lib/limits.rc`. Nested files can use `../` to refer to a parent directory.
- Keep `target` in the entry file before the first include. The combined source follows the usual [program order](#program-structure). All files share one memory layout, and functions must appear before their callers.
- A file can also contain statements for insertion inside a block. They run in place and can use names in scope there. **Each occurrence expands again**, so including the same declarations twice causes a duplicate name error.
- Circular includes fail with the chain of files and directives. A chain can contain up to 64 files including the entry file. The compiler allows up to 4,096 includes and 16 MiB of included source in total, counting repeated files.

`map`, `list`, `sim`, `build` and `verify` all take the entry file. The example produces `build/fan.pjw`. Keep the source files together when moving the program.

## Declarations and addresses

```c
target "idec.fc6a-c24p1ce";

const limit = 100;
bit enabled = I0;
word count = D10;
bit full = M0;

scan {
    word previous = count;
    if (rising(enabled) && previous < limit) count++;
    full = count >= limit;
}
```

| Declaration | Meaning |
|---|---|
| `const limit = 100;` | A checked unsigned expression such as `4 * 25` or `0x64`. Each intermediate value must fit in 0 to 65535. |
| `word count;` at file scope | A global with a compiler-assigned D address. Its value carries over between scans. |
| `word count = D10;` at file scope | An alias. Reading or writing `count` accesses D10. This declaration never initializes D10. |
| `word previous = count;` inside a block | A local copy taken when the statement runs. Later changes to `count` leave the copy alone. |
| `word samples[8] = D100;` at file scope | Eight consecutive words, beginning at D100. |

Names are case-sensitive. Use ASCII letters, digits and underscores, starting with a letter or underscore. Avoid keywords, instruction names, device addresses and names already in scope. Device addresses accept either case. Use uppercase as in the examples.

### Automatic addresses

Omit the device from a global declaration to let RungC choose the address. Pin physical I/O and externally referenced devices by naming their addresses explicitly. Save this example as `automatic.rc`.

```c
target "idec.fc6a-c24p1ce";

bit cycle_done = I0;
word cycles;
float temperature;
bit service_due;
word history[4];
word raw = D1;

scan {
    if (rising(cycle_done)) cycles++;
    temperature = float(raw) * 0.1;
    service_due = cycles >= 100;
    history[cycles % 4] = raw;
}
```

Run `./rungc map automatic.rc` to see the global allocation without writing a project. The output is tab-separated. WindLDR also gets a tag at each variable's base address.

| Name | Type | Address | Binding |
|---|---|---|---|
| cycle_done | bit | I0 | fixed |
| cycles | word | D0 | auto |
| temperature | float | D2..D3 | auto |
| service_due | bit | M0 | auto |
| history | word[4] | D4..D7 | auto |
| raw | word | D1 | fixed |

**Explicit addresses take priority, regardless of declaration order.** Here `raw` reserves D1 even though it comes last. A declaration such as `word abx = d10;` reserves D10 even if the program never reads it. A `float` cannot straddle that address. RungC also accounts for raw device references in statements, paired registers, declared arrays and known instruction operand spans.

The FC6A allocator places globals in declaration order, choosing the lowest contiguous free range that fits. Smaller variables can fill gaps left by larger ones.

* `bit` uses M0–M7897, then M10000–M17497, skipping final digits 8 and 9. Use explicit addresses for physical I/O, timers and counters.
* Numeric values use D0–D7899, then D10000–D55999. `word` and `int` take one word. `dword`, `long` and `float` take two. Numeric arrays occupy a contiguous range. An instruction that needs additional words or relays at an automatic scalar's base can expand its allocation. Array bounds still apply.
* A global declaration emits no initialization rung. Global values persist between scans. Power-cycle retention depends on the PLC configuration. Inside a block, `word count;` is a local initialized to zero each time the declaration executes.

**Review the map after edits.** Changes to declarations or device use can move automatic globals. Pin addresses shared with an HMI, another program or an external system. Reserve external work areas explicitly, for example `word hmi[20] = D100;`. The compiler cannot infer all indirect accesses or external writes. Explicit aliases may intentionally overlap one another.

### C24 address ranges

| Device | Addresses accepted by the default target | Common use |
|---|---|---|
| `I` | I0–I7, I10–I15 | Onboard inputs |
| `Q` | Q0–Q7, Q10–Q11 | Onboard outputs |
| `M` | M0–M8317, M10000–M17497 | Internal relays |
| `D` | D0–D8499, D10000–D55999 | Numeric registers |
| `T` | T0–T1023 | Timer contacts |
| `C` | C0–C511 | Counter contacts |
| `R` | R0–R255 | Shift register bits |

The last digit of I, Q and M must be 0 through 7. For example, I10 follows I7. The compiler treats M8000–M8317 and D8000–D8499 as read-only. Individual D bit selectors such as `D0.1` are unavailable in generated ladder. Use a word mask, for example `(D0 & 2) != 0`.

**Reserve M7900–M7997 and D7900–D7999 for the compiler.** Keep array spans, indirect writes, instruction work areas and HMI writes clear of both ranges. Runtime array indexing also uses P15. A valid address can still overlap another device's data or have a special role in the project.

Use a global bit for an instruction that writes several consecutive status relays, such as `SCALE` or `PULS1`. Each local bit and bit parameter owns only one relay. The compiler rejects a local bit as the base of a group.

## Coils and scan order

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

A conditional numeric write behaves differently. For example, `if (I0) D0 = 1;` leaves D0 unchanged when I0 is off. A conditional `set` or `reset` also leaves its destination unchanged when disabled. If both latch operations above run, the later reset wins.

Alternative arms of an `if` or `switch` can feed one output. Separate assignments execute in ladder order, so the last `OUT` wins even when its contacts are open. Use `Q1 = I0 || I1;` to combine independent requests. Keep a single owner for each output. A subroutine that is never called during a scan does not execute its coils.

The compiler uses contacts directly where possible. It can save a condition in an internal relay when the body changes a contact, an edge must be sampled once, or a network exceeds the ladder grid.

## Contacts and edges

* `!I0` tests for an open input using a normally closed contact. `I0 && I1` puts contacts in series. `I0 || I1` puts them in parallel.
* `rising(I0)` and `falling(I0)` detect transitions with `SOTU` and `SOTD`. Startup behavior follows the PLC instructions.
* `toggle(M0);` changes state every enabled scan. Use `if (rising(I0)) toggle(M0);` to change it once per press.
* Use a comparison such as `D0 != 0` as a bit condition. Logical operands may all be evaluated. Do not rely on C short-circuit evaluation to protect a division. Put the division inside an `if` body that checks the divisor.

## Rungs and instruction calls

Use `if` for a statement or block. Use `when (condition) INSTRUCTION(...);` to supply the input path to a ladder instruction. A `when` inside `scan` emits the rung at that position. Some instructions, such as counters, take their input conditions as arguments.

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

See [timer.rc](../examples/timer.rc) and [native.rc](../examples/native.rc) for the timer forms. In `CNT(C0, 20, I0, I1);` the counter number and preset precede the input pins. Double-word counters occupy two counter numbers. See [counters.rc](../examples/counters.rc) for all six forms and [shift.rc](../examples/shift.rc) for `SFR` and `SFRN`.

To share one input path among several output branches, use two to eight nested `when` clauses ending in `OUT`, `OUTN`, `SET` or `RST`.

```c
when (I0) {
    when (I1) OUT(M1);
    when (!I2) OUT(M2);
}
```

For a specific instruction, find its mnemonic in the [instruction index](coverage.md). The linked source shows the supported operand order and any required configuration. [compare.rc](../examples/compare.rc) shows comparison contacts and blocks. [blocks.rc](../examples/blocks.rc), [float.rc](../examples/float.rc), [time.rc](../examples/time.rc) and [buffers.rc](../examples/buffers.rc) show direct calls. TADD and TSUB use time mode 0. FIFO calls use format 0. DI and EI accept limited group selections.

## Comments and tag names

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

Both `//` and `/* ... */` comments become editable rung comments. A leading comment or a trailing comment on the same line as the semicolon goes on the first rung of the statement. When several statements share a rung, their notes are combined. File headers and comments on global declarations go on the first emitted rung. See [comments.rc](../examples/comments.rc).

![WindLDR showing generated tag names and the Rung Comment editor](comments.png)

In Wine the inline comment area can appear blank. Select the rung and use **Home → Rung Comment** to read and edit the note. The project stores UTF-8, but the Wine editor displayed `≥` as `=` in a test. Use ASCII comparisons such as `>=` in comments.

## Branches and loops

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

An `if` or `else` accepts a single statement or a braced block. An `else` binds to the nearest unmatched `if`. A `switch` evaluates an integer selector once. Use unique literal or named constant labels and at most one `default`. Cases fall through until `break` or the end of the switch. Each case has its own local scope. See [decisions.rc](../examples/decisions.rc).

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

The compiler expands a bounded `for` into editable rungs. Declare an `int` or `word` index in the header. Use nonnegative constant bounds, `<`, `<=`, `>`, `>=` or `!=`, and a step of `++`, `--`, `+=` or `-=` with a positive constant magnitude. The index is a read-only constant in each copy of the body. `break` exits the innermost loop or switch. `continue` advances the innermost loop, including from a nested switch. Review rung count and scan time for large loops. Every copy of an instruction that owns a device, such as a timer, needs a distinct address. See [loops.rc](../examples/loops.rc) and [nested.rc](../examples/nested.rc).

[flow.rc](../examples/flow.rc) shows `master (condition) { ... }` and `skip_if (condition) { ... }`. These emit native master-control and jump regions. Check the instruction-specific hold and reset behavior when a region is disabled or skipped.

## Operators

The following groups run from highest to lowest precedence. Binary operators within a group associate from left to right. Use parentheses to make mixed expressions clear.

```text
!  ~  -           logical negation, bitwise complement, unary minus
*  /  %           product, quotient, remainder
+  -              addition, subtraction
<<  >>            shifts
<  <=  >  >=      ordering
==  !=            equality
&                 bitwise AND
^                 bitwise XOR
|                 bitwise OR
&&                logical AND
||                logical OR
```

Use `=` for assignment and `==` for equality. Numeric assignments also support `+=`, `-=`, `*=` and `/=`. Integer types allow `%`, `%=` and the standalone statements `count++;` and `count--;`. Bitwise operations and their compound assignments (`&=`, `|=`, `^=`) require `word` or `dword`. Shift a `word` by a constant distance from 0 to 15.

## Numeric registers and expressions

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

A bare D address has type `word`. Declare each wider or signed register with its type. In the example, `volts` occupies D10 and D11. The project stores the upper word first. Avoid overlapping aliases.

The functions `sqrt`, `pow`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `rad`, `deg`, `log10`, `loge` and `exp` take float expressions and return a float. Each call emits a ladder block. See [expressions.rc](../examples/expressions.rc), [typed.rc](../examples/typed.rc) and [relations.rc](../examples/relations.rc).

Expressions use the low 16 bits of a `word` or `int` product. Integer division selects the quotient for `/` and the remainder for `%`. Direct instruction calls expose the full result at the supplied base. Allow two registers for `MUL` and `SUM`, two for `DIV` in W, I or F mode, and four for `DIV` in D or L mode. The latter stores the quotient first and the remainder two registers later. See [modes.rc](../examples/modes.rc) and the [numeric coverage table](coverage.md#numeric-operands).

### Numeric promotion

Mixing a 16-bit reading with a decimal fraction selects floating-point arithmetic. The compiler inserts the conversion into editable ladder.

```c
word sensor;
float temperature;
scan {
    temperature = sensor * 0.125 + 32.0;
}
```

```ladder
LOD M8125
CVDT WTOF D0 D7998

LOD M8125
MUL(F) D7998 0.125 D7996

LOD M8125
ADD(F) D7996 32.0 D1
```

RungC widens a typed value automatically when every value of its type fits exactly. This applies to arithmetic, comparisons, assignments, local initializers, function arguments and return values. Direct ladder calls such as `MOV` and `ADD` still require matching operand types.

| Source type | Allowed implicit conversions |
|---|---|
| `word` | `dword`, `long`, `float` |
| `int` | `long`, `float` |
| `dword`, `long`, `float` | None |

The two operands of each operation determine its type. Combining `word` and `int` selects `long`. A larger destination converts the result **after** the operation. With a `word` sensor, `temperature = sensor / 8;` performs integer division. Use `sensor / 8.0` to keep the fraction.

Integer literals normally inherit the operand type. An expression made entirely of literals inherits the destination type. In a numeric comparison with only literals, a decimal selects `float`, a negative integer selects `long`, and nonnegative integers use `word` or `dword` according to size.

For potentially lossy conversions, make the choice explicit. Use `word(temperature)` to drop the fraction and clamp the result, or `float(total)` to accept possible rounding of a 32-bit integer. An integer literal used as a float must be exactly representable or explicitly converted, for example `float(16777217)`. For a signed value and a `dword`, choose a common type explicitly. The compiler never automatically widens a bare D destination to two registers.

### Constant folding

RungC evaluates constant arithmetic, shifts, bitwise operations, numeric comparisons and casts at compile time. It also simplifies constant parts of longer expressions. For example, `raw + (3 * 4)` adds 12 to the register. Calls, native math functions such as `sqrt` and explicit ladder instructions still run on the PLC.

```c
float result = D420;
scan {
    result = 42.7 * 64 + (-420 * 45) + 420 - (5 + 98);
}
```

```ladder
LOD M8125
MOV(F) -15850.2 D420
```

Each operation uses its ladder mode. Floats round to single precision at each step. Integer division truncates toward zero. Constant casts use FC6A `CVDT` rules, dropping fractional digits for integer destinations and clamping out-of-range values. Computed zero divisors, overflowing 32-bit products, signed division overflow and nonzero float results outside the normal range are compile errors.

For addition and subtraction, unsigned results wrap at the register width. Signed carry or borrow subtracts or adds 32768 for `int` and 2147483648 for `long`, following the FC6A Ladder Programming Manual, chapter 7. For example, `32767 + 1` in `int` mode gives zero. If the program references carry relay `M8003`, RungC retains runtime arithmetic so the relay remains observable. Bounds, shift counts and `const` declarations use checked values.

## Register arrays and indexing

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

Use runtime subscripts in assignments, expressions and conditions. For direct instruction operands, select a constant element or use repeat syntax. For example, `samples[]` starts at element zero and `samples[2][]` starts at element two. The compiler checks static spans against the remaining array capacity. Raw register addresses can still overlap declared arrays. See [arrays.rc](../examples/arrays.rc) and [indexed.rc](../examples/indexed.rc).

## Conversions and typed blocks

* `word(x)`, `int(x)`, `dword(x)`, `long(x)` and `float(x)` emit native CVDT for runtime values. Constant casts can fold at compile time. All [25 conversion pairs](coverage.md#cvdt-conversions) have fixtures. Conversion to an integer discards the fractional part and clips values to the destination range. These are PLC conversion semantics (B-2342(2), pp. 10-19–10-20).
* `CVDT(source, destination)` takes its modes from the declared operands. For compatibility, an untyped D destination in a direct CVDT call selects float and writes two registers. Use a declared `word` destination for a one-word unsigned result. `CVDT(rawValues[], volts[], 4)` converts four elements with independent source and destination strides.
* `NSET(1.0, 2.0, 3.0, samples[0])` writes consecutive elements. The compiler accepts one to six sources to fit one rung. `NRS(8, 0.0, samples[0])` fills eight elements. Both blocks use the destination type. See [transfers.rc](../examples/transfers.rc).
* `CMP_EQ`, `CMP_NE`, `CMP_LT`, `CMP_LE`, `CMP_GT` and `CMP_GE` accept each numeric mode with a matching register or literal. A disabled comparison block retains its output. See [compare_modes.rc](../examples/compare_modes.rc).

## Native repeat operands

```c
long sample = D100;
long adjusted = D120;
scan {
    when (I0) ADD(sample[], -5, adjusted[], 4);
}
```

Each `[]` enables Repeat on that operand. The final count is a literal or named constant from 1 to 99. The example emits one ADD(L) block that reads four pairs starting at D100, D102, D104 and D106, subtracts five from each and writes four pairs starting at D120. Unmarked operands stay fixed. The compiler checks the entire register span, including extra result words. Use this syntax with `MOV`, `MOVN`, `ADD`, `SUB`, `MUL`, `DIV`, `ANDW`, `ORW`, `XORW` and `CVDT`. See [repeat.rc](../examples/repeat.rc).

## Functions and local variables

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

Each function becomes a named WindLDR subroutine. A call emits `LCAL`. Define at most 255 functions (254 with `init` or `log()`), with names up to 20 characters. Call depth is limited to four levels including the scan. A call from `init` starts at level three. See [functions.rc](../examples/functions.rc) and [typed calls](../examples/parameters_values.rc).

Use `void`, `bit` or a numeric result type. Parameters are typed scalars passed by value. The compiler writes arguments directly to parameter slots when safe and saves intermediate values across nested calls. A value-returning function must end with one `return expression;`. Nested calls and calls inside expressions are supported. Recursion and early returns are unavailable.

Inside a block, a declaration such as `word n = D0;` copies the current value. A top-level declaration with the same spelling aliases the device. A local without an initializer starts at zero each time execution reaches the declaration. Use distinct names within enclosing scopes. For state that must persist across scans, use a global PLC address. See [locals.rc](../examples/locals.rc).

The compiler allocates locals, parameters and results from the bottom of the reserved banks. Expression temporaries and saved conditions grow from the top. Storage is reused across sibling scopes and statements, with separate space for live parent expressions and subroutines. Exceeding the available space produces a compile error.

## Macros and labels

```c
macro advance(word value) {
    value++;
}

scan {
    when (rising(I0)) advance(D20);
    when (rising(I1)) advance(D30);
}
```

A `macro` definition before the functions declares an editable WindLDR user-defined macro with a single writable D argument. Its parameter becomes A1. Each call becomes a `UMACRO` block. WindLDR expands these calls during conversion. Macro bodies support word expressions and cannot contain other macro calls, branches to labels or master-control regions. [macros.rc](../examples/macros.rc) shows two definitions. Uppercase `MACRO` is a separate editor instruction for packing character data into registers.

[labels.rc](../examples/labels.rc) uses explicit `LABEL`, `LJMP` and `DJNZ`. Labels are global numbers from 0 to 255. Runtime reserves 0. Programs using `init` or `log()` reserve 1 for Init and assign user functions successive labels starting at 2. Otherwise user functions start at 1. Jumps must target a label in the same section. Keep `LABEL` at top level and bound any backward branch to avoid excessive scan times. WindLDR supplies the function boundaries and the final program end (B-2342(2), chapters 4 and 13).

## Standard library

### Event logging on FC6A

`log("message");` queues one event **every time the statement executes**. You can use it in a function, an `if` body or a `when` rung. A condition held true for 20 scans queues 20 events. For one entry per transition use `rising` or `falling`.

```c
target "idec.fc6a-c24p1ce";

const overload_code = 42;
bit running = I0;
bit overload = I2;

scan {
    if (rising(running)) log("Pump started");
    if (falling(running)) log("Pump stopped");
    when (rising(overload)) log(overload_code, "Motor overload");
}
```

The message must be a nonblank quoted literal. Strings have no escape syntax. RungC puts printable ASCII messages in editable ladder comments and includes the full UTF-8 messages in the viewer. A pre-existing user function or macro named `log` takes precedence.

* `log("Pump started")` always assigns 38966. Automatic codes use 32-bit FNV-1a on the exact UTF-8 bytes, modulo 65535, plus one. Reordering calls, adding other events or moving devices preserves the code. Changing the text can change it.
* `log(42, "Motor overload")` pins a code from 1 to 65535. Use a literal or unsigned constant to preserve an existing code or keep a code through a wording change.
* Repeated uses of a code must have identical text in a build. A collision stops compilation. Give the new message an unused explicit code. RungC keeps no history of removed messages. Avoid reusing a retired code and archive the viewer with each release.

#### Reading a card

Build [pump.rc](../examples/logging/pump.rc) with `./rungc build examples/logging/pump.rc`. The output directory contains `pump.pjw` for WindLDR and `pump.events.html` for technicians. Open the HTML in a browser and select or drop one or more daily CSVs from `FCDATA01/DATALOG/EVENTS/`. [sample.csv](../examples/logging/sample.csv) works without a PLC. The viewer shows the code dictionary before loading files. Search by message, code or timestamp. No files leave the browser.

The viewer expects two columns in order, log time and unsigned decimal code. It accepts comma, semicolon or tab separators, ignores repeated `Time` headers and reports skipped rows and unknown codes. It reads files by filename and preserves row order, including duplicate timestamps. Use the matching viewer because the CSV has no build identifier. Builds without `log` produce no new viewer. A previous viewer may remain in a reused output directory.

#### Queue behavior and diagnostics

RungC emits native ladder and allocates persistent work devices after user declarations. Run `./rungc map examples/logging/pump.rc` for the assigned addresses. The logger needs 262 words (including a contiguous 257-word FIFO) and eight internal relays, plus any scratch for conditions. Keep HMI writes and indirect accesses clear of them.

* On the initialization pulse `M8120`, **1 RungC Init** clears the FIFO pointers and pending write, then initializes `FIFOF` format 1. Restarting discards unwritten events. Explicit user FIFO instructions keep format 0.
* Each executed call uses `FIEX` immediately, preserving execution order even for consecutive calls in the same scan. The queue has 254 usable slots. If the write pointer fails to advance, the new event is lost and `rcLogOverflow` latches until initialization. A sustained producer faster than the SD card will exhaust the queue.
* At the end of **0 RungC Runtime**, `FOEX` takes the oldest record when the writer is free. One `DLOG` writes `rcLogEvent` into `EVENTS/YYYYMMDD.csv`. A further 254 events can wait during this write. The timestamp is the PLC time at logging, which can lag the event during a backlog.
* `rcLogDone` signals completion, including errors. `rcLogStatus` holds the DLOG result (32 while busy, 0 for success). An error keeps the current event and blocks later writes until a retry succeeds. The next rising edge of the one-second clock `M8121` releases the retry. Disabling this clock prevents retries. A failed write that reached the card before reporting an error could produce a duplicate.
* Configure SD storage in WindLDR. The logger uses one of the 48 DLOG instructions and reserves the `EVENTS` folder for its data. Other DLOG or TRACE instructions can contend for the card. Inspect the status and overflow tags in WindLDR when commissioning.

See [IDEC B2342(2)](https://www.jfknudtzen.no/content/uploads/2026/05/FC6A-Ladder-Programming-Manual.pdf), chapters 23 and 25, for FIFO operations and DLOG status codes.

## Advanced blocks

| Examples | Forms and configuration |
|---|---|
| [refresh](../examples/refresh.rc), [display](../examples/display.rc) | `COMRF()` connects directly to the rail. `DISP` and `DGRD` use four BCD digits. `NSET` writes one to six numeric elements per block. `MSG` draws one line of up to 24 ASCII characters at priority zero. |
| [records](../examples/records.rc) | `MOVC` accepts 1–1023 printable ASCII bytes, with a terminator added. Quoted strings have no escape syntax. `DLOG` and `TRACE` take an alphanumeric folder name, one decimal word, completion relay and status base. Configure storage in WindLDR. |
| [analog](../examples/analog.rc) | `XYFS` uses two constant points. `SCALE`, `FLWA` and `FLWP` use the default settings of the example blocks. Review control registers and allow space for the logged data. |
| [calendar](../examples/calendar.rc) | `WKTIM` and `WKTBL` use register operands. `WEEK` and `YEAR` use one register-controlled parameter tab with sample initial values. Set the schedule and clock for your installation. |
| [pulse](../examples/pulse.rc), [motion](../examples/motion.rc) | The numbered suffix selects the channel. `ABS` and `JOG` select channel 1. These disabled rungs exercise alternative output modes that can share physical terminals. Inspect initialization inputs even when execution is disabled. |
| [process](../examples/process.rc), [parameters](../examples/parameters.rc) | `PID` uses the 0–4095 range. `PIDA` and `PIDD` use register I/O with example settings. PIDD instances are numbered in project order. Review tuning, limits and control direction. The setup macros use fixed initialization data. |
| [external](../examples/external.rc) | `SCRPT(D0, D10)` selects a script ID from D0 and reserves D10–D11 for results. Register the script in WindLDR Script Manager. Literal IDs 1–255 require a registered script before conversion. The compiler emits no script body. Configure e-mail and network resources separately. |

The [C24P1CE hardware specifications](https://ca.idec.com/idec-ca/en/USD/medias/B-1722-0-FC6A-Users-MAN-E-23.pdf?context=bWFzdGVyfHJvb3R8MjcyOTM0NjZ8YXBwbGljYXRpb24vcGRmfGhlZC9oNTIvOTY3NDA2NDU5MjkyNi9CLTE3MjItMC1GQzZBLVVzZXJzLU1BTi1FLTIzLnBkZnxkYWJlZWEzNjEzNjliYjQ0M2RlOGU5NzhiNzk2NGFlYjU2ZDdkNTgxOWVmOTlmOTFjNTA5ZWRiYjgzY2Y2YzVl#page=52) list four pulse outputs with different frequency limits. Ordinary `RAMP1` and `RAMP2` are available. The two-axis interpolation instruction [RAMPL](https://www.jfknudtzen.no/content/uploads/2026/05/FC6A-Ladder-Programming-Manual.pdf#page=353) requires a Plus or CAN J1939 transistor-output CPU.

## Communication settings

Compilation and verification are offline. No device is contacted. These instructions change the **generated project's settings**, which would take effect if you download it. The CLI reports profile changes during build. Check each setting in WindLDR before use.

* `TXD`, `RXD`, `CWRD` and `CWWT` select User Protocol on serial port 1 with 115200 baud, 7E1. The [protocol](../examples/protocol.rc) macros take a trigger relay, local register, remote register number, completion relay base and status register base. They use a rising edge and a repeat count of one. Keep their completion and status areas separate.
* `ETXD` and `ERXD` select User Communication Server for connection 1 on TCP port 2102, with access restricted to the placeholder IP `192.0.2.1`. Review the network configuration and access restrictions for the installation. [transfer.rc](../examples/transfer.rc) uses both profiles. Its transfers use one register with no conversion.
* Other projects keep the baseline settings. The three alternative main ladder files under `tools/` were saved by the editor for serial, TCP and combined operation.

## Common diagnostics

| Message fragment | What to check |
|---|---|
| `unsupported target` | Check the quoted ID against `./rungc targets`. |
| `expected when or scan` | Check declaration order and put executable statements in `init`, `scan` or top-level `when` rungs. |
| `cannot allocate` | Check the named variable's required contiguous span, fixed devices and instruction work areas. |
| `unknown name or device` | Check spelling, case, scope and whether the name was declared before use. |
| `must end in 0..7` | Skip the last digits 8 and 9 in I, Q and M addresses. |
| `outside FC6A-C24 range` | Check the [onboard address ranges](#c24-address-ranges). Expansion I/O is disabled by default. |
| `reserved for compiler temporaries` | Move the device and its entire work area out of the compiler's reserved banks. |
| `cannot write to` | Use a writable destination. Read inputs and special registers as sources. |
| `LCAL depth exceeds four levels` | Count the scan as level one and shorten the deepest chain of calls. |
