# RungC roadmap

## Memory

- [x] [Allocate addresses](docs/language.md#automatic-addresses) for global bits, numeric values and arrays when the programmer omits a device. Respect explicit bindings and report the layout with `rungc map`.

## Upcoming work

- [ ] **Constant folding** — Evaluate constant expressions at compile time using the target's numeric widths, overflow and rounding behavior. Check that constant-only arithmetic emits a single move where possible.
- [ ] **Numeric promotion** — Specify mixed integer and floating-point expressions, diagnose lossy conversions and test the generated instructions.
- [ ] **VS Code extension** — Add `.rc` syntax highlighting, controller-aware completion and compiler diagnostics.
- [ ] **Native PLC simulator** — Run repeatable scans on Linux with scripted inputs and assertions on coils, latches, edges, timers and registers.
- [ ] **Standard library** — Provide reusable scaling, hysteresis, state machines and control functions with examples and tests.
