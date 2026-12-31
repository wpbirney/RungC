# RungC roadmap

## Memory

- [x] [Allocate addresses](docs/language.md#automatic-addresses) for global bits, numeric values and arrays when the programmer omits a device. Respect explicit bindings and report the layout with `rungc map`.

## Numeric expressions

- [x] [Constant folding](docs/language.md#constant-folding) — Evaluate constant arithmetic using FC6A widths, overflow rules and float rounding.
- [ ] **Numeric promotion** — Specify mixed integer and floating-point expressions, diagnose lossy conversions and test the generated instructions.

## Upcoming work

- [ ] **VS Code extension** — Add `.rc` syntax highlighting, controller-aware completion and compiler diagnostics.
- [ ] **Native PLC simulator** — Run repeatable scans on Linux with scripted inputs and assertions on coils, latches, edges, timers and registers.
- [ ] **Standard library** — Provide reusable scaling, hysteresis, state machines and control functions with examples and tests.
